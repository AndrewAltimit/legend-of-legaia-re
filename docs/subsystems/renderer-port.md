# The port's wgpu renderer

How [`legaia-engine-render`](../../crates/engine-render/README.md) draws a frame: the PSX-mode rasterisation switch, the enhancement passes, the screen-space overlay, the VRAM capture path, the battle HUD and menu pipelines, the frame profiler and the retail draw-decision kernels kept as reference ports. Retail's own renderer is [`renderer.md`](renderer.md); how a pixel gets its colour is [`shading.md`](shading.md).

## PSX-style rendering

The 3D mesh pipelines carry the PSX rasterisation traits below. Only three
of them - the GTE's register limits, vertex snap and dithering - are gated, by
`Renderer::set_psx_mode(true)` (off by default); the rest are unconditional,
and semi-transparency has its own switch. PSX mode also sets the
field's [draw order](#the-field-sorts-by-each-primitives-link). The hosts run PSX mode on the
[native target](#the-native-target), the frame drawn at the display's own
`320 x 240`.

- **Affine UV interpolation.** UVs interpolate linearly in screen space
  (no perspective-correct division) - this reproduces the warping you
  see on retail PSX surfaces with steep depth gradients. UV is
  `@interpolate(linear)` in WGSL, on every path regardless of PSX mode.
- **The GTE's registers.** Ahead of the snap, a corner goes
  where `RTPS` wrote it: whole eye-space units, the table-driven `H / SZ`
  quotient, the screen point floored, and the `IR` / `SZ` / `SX` / `SY` limits
  (`gte_place_prim`, from `camera_frame::gte_saturation`'s `H` and `sz_per_w`,
  on the field, the overworld and in battle)
  ([renderer](renderer/limits.md#whole-units-inside-the-limits)).
- **Sub-pixel vertex snap ("vertex jitter").** Clip-space `x`/`y` are
  truncated onto the 320 x 240 stage's pixel grid (rows top-down), whatever
  scale the host draws the stage at - the GTE's `SX` / `SY` are an
  arithmetic-shift floor ([renderer](renderer.md)). That gives the
  characteristic per-vertex shimmer on slow-moving geometry and puts each
  edge on retail's pixel boundary. The floor reads `PSX_SNAP_TIE_BIAS`, a
  1024th of a pixel, past the exact position on both hosts: a corner the
  engine places on a whole pixel (a sprite-arm quad's, retail's integer
  screen offset) keeps that pixel whichever side each host's float error
  lands ([host drift](../tooling/host-drift.md#open-differences)).
- **The scanline's texel row.** In PSX mode the texel lookup moves up half
  a stage row (`psx_sample_uv`, the page's `uv_dy` term): the GPU takes a
  scanline's texels at the row itself, while the host rasteriser samples
  the pixel centre. Along the scanline the two already agree. The move
  stops `1/64` stage row inside the fragment's own triangle (each vertex
  carries a one-hot weight for its corner of the primitive record, so the
  fragment has its barycentric weights and their row step): retail's row
  point is a point the primitive covers, so its texel is always one the
  primitive maps. The host also covers pixels whose row point lies outside
  - the top sub-rows of every primitive, and all of a sliver thinner than a
  stage row, which the snap makes of an edge-on leaf card. A sliver's UV
  row step is huge, so an unbounded half row reads far outside its texels;
  on `ending_vignette_fullscreen` that drew lines of a neighbouring card's
  leaves across the sky. The margin keeps an edge sample off the row above:
  float interpolation lands a hair either side of the edge's exact `V`, and
  truncating the outside value takes the next card's last row.
- **15-bit ordered dithering.** The shaded colour is dithered with the
  PSX GPU's 4x4 offset matrix and quantized to 5 bits per channel (BGR555
  framebuffer depth) - the cross-hatch gradients of retail output. The
  WGSL helper (`PSX_DITHER_WGSL`) mirrors the unit-tested CPU `psx_dither`
  module, and the composed shaders are naga-validated in the test suite. A
  dithered textured draw blends at the GPU's precision first,
  `(t5 * colour) >> 4` (`psx_modulate_gpu`; [shading](shading.md#step-4-the-colour-word---why-raw-textures-look-darker-or-brighter)).
  Under the PCSX-Redux texel rule the dither and the Gouraud blend foreground
  take that emulator's table instead, an instrument for its captures
  ([retail-compare](../tooling/retail-compare/divergence.md#a-pcsx-redux-frame-keeps-what-the-console-floors)).
- **TSB / CBA flat shading per primitive.** Texture page and CLUT base
  remain `@interpolate(flat)` so each triangle samples from the same
  page and palette, matching `GP0(0x24)` semantics.
- **PSX texture blending - the lighting.** Retail runs *no light source* on
  the field path: its two TMD renderers issue exactly one GTE colour op
  between them (`DPCS`, the depth cue) and never an `NC*` op, so the
  shading is baked into each prim's colour word and applied by the GPU as
  `texel * colour / 128` (`0x80` neutral, below darkens, above brightens
  up to ~2x). The mesh shaders do the same: each vertex carries the baked
  colour, `psx_modulate` applies the blend, `psx_depth_cue` applies `DPCS`
  (identity at the field's `IR0 = 0`; set with `Renderer::set_depth_cue`).
  The `psx_light` module mirrors both on the CPU and pins them. There is
  no synthetic Lambert on any path that has real colour data to draw.

- **Semi-transparency blend modes.** Per-prim PSX blending on the
  VRAM-mesh and colour-mesh paths, gated by `Renderer::set_semi_blend`
  (**on by default**, independent of PSX mode) - see
  [Semi-transparency](#semi-transparency) below.

### Semi-transparency

Lives in the `psx_blend` module. The TMD mode byte's ABE bit travels in
bit 15 of the per-vertex TSB attribute (packed by the `legaia_tmd::mesh`
builders); the blend equation is the texpage ABR field (TSB bits 5..=6):
mode 0 `0.5*B + 0.5*F`, 1 `B + F`, 2 `B - F`, 3 `B + 0.25*F`.

**Why two passes.** The STP decision is *per texel* - a texel's BGR555
bit 15 picks blend-vs-opaque inside a single semi-transparent prim. So
the opaque pass draws everything but discards the STP texels of
semi-transparent prims, then a blend pass re-draws only the
semi-transparent triangles keeping only STP texels - a per-ABR-mode index
tail appended at upload time by `psx_blend::append_semi_tail`. The blend pass uses
one fixed-function pipeline per mode, each with its own fragment entry
(`psx_blend::blend_entry`) that writes the mode's foreground term: off PSX
mode `F` times the mode's factor (`0.5` over a `0.5` background constant for
mode 0, `0.25` for mode 3; mode 2 is reverse-subtract), in PSX mode the term
that lands the GPU's truncating 5-bit result
([renderer](renderer/knobs-faithful.md#psx-mode-blends-at-the-gpus-5-bit-precision)). Blend draws depth-test (`LessEqual`) but don't write
depth, and run after all opaque scene draws. `blend_apply` is the CPU
mirror the blend-state mapping is unit-tested against.

**Untextured prims are the exception.** Untextured (`F*`/`G*`) ABE prims
have no per-texel STP gate - they blend *all* their pixels.
`upload_color_mesh_blended` carries that state in a per-vertex blend
word (same ABE/ABR bit positions, `psx_blend::pack_blend_word`); with
semi-blend on, the opaque colour pass discards ABE prims and the colour-mesh blend
pipelines re-draw their per-ABR-mode index tail
(`psx_blend::append_semi_tail_words`) with the prim colour as
`F`. Untextured TMD prims carry no texpage: the GPU blends them in the ABR its
texpage register holds when it reaches them ([below](#the-gpu-carries-its-draw-mode)),
which is mode 0 for every untextured semi prim the port draws, so the caller
packs `0`; plain `upload_color_mesh` keeps every prim opaque.

#### The GPU carries its draw mode

The GPU keeps one draw mode across the packet stream, and a packet that does not
set a field draws with what the stream left in it. The texpage register (page,
ABR, colour depth, dither bit) starts at the DRAWENV's `E1` word, which
`PutDrawEnv` sends ahead of the table, and two packets rewrite it: an `E1`
(DR_MODE), all of it, and a textured polygon, bits `0..8` and `11` through its
page halfword (PCSX-Redux `SoftRenderer::texturePage`, called from every
textured polygon; the dither bit stays). An untextured polygon or line takes its
ABR from the register, a textured sprite (`0x60..0x7F`) its page as well, and
every polygon its dither bit. So an untextured semi prim drawn after a textured
one blends in that prim's ABR, not the last `E1`'s.

[`ot_draw_state.py`](../../scripts/pcsx-redux/ot_draw_state.py) walks each drawn
table of the retail save-state library carrying that state. Across `1215`
tables, of the `1385` untextured semi prims `65` carry an ABR the last `E1` does
not name, and all of them sit among a battle body's own packets while its colour
word forces semi-transparency (the near-camera pass `0x83000000`, the capture
fade): the body's textured prims carry the monster's TMD ABR `1` ORed with the
word's, and the body's untextured groups follow in that mode. Every other
untextured semi prim follows an `E1` or a textured prim at ABR `0`: the
overworld pointer (`world_map_display_map01_retail`), the screen washes and
fades.

**A battle body's untextured half.** The body draw `FUN_80048A08` hands every
group of the body's TMD to the prim dispatcher, the `F*` / `G*` ones to its
untextured leaves, while the textured builders (`tmd_to_vram_mesh_posed_rot`,
the rest mesh) skip a prim with no UVs. So both hosts draw the untextured groups
as a second mesh of the same body, under the same word, cue, NCLIP word and
floor clip (`battle_draws::battle_body_color_mesh` and its posed twin; natively
`build_battle_body_color_meshes`, on the page a companion scene mesh posed by
its own object ids from the `play_battle_actor_color_*` streams). Each blend
word carries the ABR the body's textured packets leave in the register
(`legaia_tmd::mesh::textured_abr`, `1` on every monster that has such groups),
and the colour word's ABE and ABR OR over it
(`BattleActorDrawPlan::apply_body_blend_color`); the opaque body keeps the
groups opaque. Songi, Tetsu, the Ogres, Spoon, Jette and Cort carry untextured
groups (`4` to `20` triangles each), and so does a party form: the grey `G4`s
retail draws under the near-camera pass beside a faded Scale Lizard, Kabuki Rat or
Acid Slime are the party body's own, linked among the monster's buckets. The
halves are small - on the battle stills the image channel moves nowhere, and
the largest change is `152` pixels of `battle_map03_scale_lizard_earthquake_mid_cast`,
which close on retail's. A header walk skips a body with no untextured group,
and a body with one costs a `20`-triangle build a frame (about `35` µs for
Songi). Not modelled: the after-image ghosts' and a shattering body's
untextured halves. The dispatcher never writes ABR into an untextured packet
(`apply_render_state_color` in `summon/part_draw.rs`), so the port's mode `0`
is the carried mode for each of them.

`E2` (texture window) and `E6` (mask bits) occur in no table. An `E1` that lowers
the dither bit comes ahead of the 2D chrome (the HUD's buckets `0..1`, the menu and
shop windows) and, on the overworld, in the farthest bucket of all: the sky band
[`FUN_801F73E4`](world-map/terrain-placing.md#sky-band-fun_801f73e4) links its draw-mode packet
there with `dtd` clear, so every overworld frame draws undithered from its first
primitive. `World::frame_dither` answers no while the overworld shows. A field
table's `E3` / `E4` pair narrows the drawing area and puts it back before any
packet draws.

A field or overworld ordering table is `2048` buckets long, a battle one `4096`
(the length word at scratchpad `0x1F8003A6`). The two buffers' tables lie back to
back, so a walk that assumes `4096` on a field starts in the other buffer's table
and never reaches this one's far buckets.

The Call Wave film's (`garmel_zeto_pre_call_wave__55`) dark disc behind Zeto is
not a draw-mode case: retail draws it as a textured `GT4` (`0x3E`, page `0x3F`,
the default arm's patch at ABR `1`), the port draws the same packets the same way,
and on the pairs where both hold the same ring radii the frames agree. The
drop is pacing: every ring (`0x801F7928`, `0x801F79C0`, `0x801F7A08`) closes in
from `2048` at its record's channel rates, `-512` a pass at the step's `8`ths,
and the caller `0x801F78CC` seats a set every eleven vsyncs, so a ring's radius
is the frame step's sum. Retail's step falls from `4` to `3` at vsync `531`, the
pass after its frame cost leaves the XA stream's clamp (`700` from vsync `37`,
`494` vsyncs for clip `10`'s `479`). Held at its arm table's `4` to the
capture-3 opening, `519` ticks, the rings would run a step long for about forty
vsyncs; the arm prices its own work once the line's read ends, and the step
falls within four vsyncs of retail's (the film `.970`, `.941` held at the table,
[where a line's clamp ends](battle-stage-camera/frame-cost-cd.md#where-a-lines-clamp-ends)).

**A draw can force semi-transparency on every prim.** Retail's prim
dispatcher `FUN_80043390` reads the actor's colour word (`+0x74`) top byte as
primitive flags and ORs them into every packet it builds: bit 31 into the
command's semi-transparency bit (`0x80043510..0x8004351C`), bits 24..=25 into
each textured packet's texpage ABR (`0x80043504..0x8004350C`, OR'd at e.g.
`0x80044D44`). Field-VM `4C D6` writes that byte
([`script-vm-menuctrl.md`](script-vm-menuctrl.md)). The port carries it as
`DrawCue::blend` (`Some(abr)`): the draw's uniform raises `flags.y` to `2.0`,
which every opaque entry (and the SSAO pre-pass) reads as each prim's ABE set,
and the blend pass draws the mesh's whole opaque index range as one run in that
mode (`psx_blend::push_forced_draw`) in place of its own semi tail; the
textured blend entry's STP-only rule then blends exactly the texels retail
does. Two approximations, neither with a shipped carrier: the run is keyed at
the mesh's bounds centre, not per prim, and a prim whose own texpage carries a
non-zero ABR blends in the forced mode rather than the OR of the two (the one
forced mode on the disc, `3`, absorbs any OR). The browser page does the same
with `u_force_semi` and a placement's `forceSemi`.

**Ordering mirrors the retail ordering table, at per-primitive
granularity.** Every semi prim of every semi-carrying draw (textured and
untextured in one shared sequence) is keyed by its model-space
centroid's clip-space `w` under the draw's MVP
(`psx_blend::prim_depth_key`). By linearity of the MVP that equals the
average of the prim's vertices' clip `w` - the GTE avg-Z the OT bins on.
The whole list blends far-to-near *regardless of draw boundaries*, so
prims that interleave in depth across overlapping draws still blend in
correct global order (`psx_blend::sort_blend_list`).

Equal keys form one OT bucket and draw later-submitted-first - the
retail LIFO bucket order (`AddPrim` prepends to a bucket's list,
`DrawOTag` walks it head-first). A key is snapped to a whole `SZ` first
(`psx_blend::snap_depth_key`): retail's `OTZ` is an integer, while one depth
reached through two model matrices can come out a thousandth apart in `f32`.
`opdeene`'s caption is the case - two camera-locked sprite-arm quads at view
depth `792`, the subtractive shadow keyed `791.999`, which drew it over the
additive face until the keys were snapped. The per-prim metadata
(`psx_blend::SemiPrim`: the primitive's corners + ABR mode + tail location) is recorded
once at upload time by the tail builders; the per-frame list lives in a
reused buffer, and contiguous same-draw, same-mode runs coalesce into
single indexed draws (`psx_blend::coalesce_sorted`).

**Dither parity** follows the GPU's rule: a Gouraud fill and every
texture-blended polygon, flat or Gouraud, goes to 5 bits through the dither, and
so does the foreground of a semi-transparent one ahead of the blend. A flat
untextured polygon and a sprite are cut without it. With the dither bit down the
same values are truncated (`psx_write5`, both hosts). The clean frame's textured
blend pass truncates its foreground too (`psx_blend_foreground`)
([shading](shading.md#step-6-semi-transparency)). In PSX mode the blend
itself is the GPU's 5-bit arithmetic too, on the console's rule or the
PCSX-Redux instrument's, and the native target presents and captures the
frame as the 15-bit framebuffer it models (`fs_scanout15`). The play page's PSX
target copies its frame to the canvas through the same readout, on the same gate:
no SSAO, no bloom, no spatial post-processing, no fog drawn over the frame. Read raw, a blended pixel keeps the
background's low bits and stands up to seven levels off the window's; on the host
pair's `cast` scene at a 4-level threshold the share of pixels apart is under 3%
through the readout against about 17% read raw. The instrument stays the window's alone: the page scores
no PCSX-Redux capture.

The page's readout samples the frame through a `highp` sampler and takes each
channel back to its whole byte before the cut. A fragment shader's `sampler2D`
defaults to `lowp`, and a driver that answers that at half precision hands
`136 / 255` back as `0.5332`, which a cut by eight took for 5-bit `16`: every
fade on the page ran one level dark at 5-bit `17`, `21`, `25` and `29`, where the
window's `f32` read is exact. Made exact, the host pair under `--mode retail` at
a zero threshold went from `4.34%` of pixels apart to `0.07%` on `cast` (its worst
frame from `50.49%` to `0.66%`), `0.92%` to `0.01%` on `cave_walk` and `0.82%` to
`0.05%` on `lamp_walk`.

**The screen-space pass dithers its polygons too.** The GPU dithers a
`POLY_G4` and a `POLY_GT4` as it writes them, opaque or not. The console dithers a
`POLY_FT4` as well, so a flat textured quad linked behind the 2D chrome (a fog
sheet) carries `screen_prim::FLAG_BLENDED_POLY`, which only the console's table
reads. PCSX-Redux writes every flat quad undithered (PCSX-Redux: `drawPoly3Gi` through `getShadeTransColDither`,
`drawPoly3TGEx4i` through `getTextureTransColShadeXDither`, both under the draw
mode's dither bit). In PSX mode the overlay's opaque entries (`opaque_out` in
the screen-overlay shader) do the same for a quad carrying
`screen_prim::FLAG_GOURAUD`, on the console's table or the PCSX-Redux
instrument's. The case is PROT 0898's band wash, two opaque `POLY_G4` a band
behind every band-mode cast: undithered, its dim colours fell to the bin
below (`(10, 5, 10)` drew `(8, 0, 8)`), and Big Wave's whole upper frame read
`3..4` luma under retail. The rule bits are one decision both hosts read
(`screen_prim::psx_rule_flags`, with `dithers_opaque_write` naming the quads that
take it): the native staging stamps them on its geometry, and the play page's
stream leaves the engine with them (`OverlayGeometry::vertex_bytes_with_flags`)
for `FS_SCREEN_PRIM`'s `opaqueOut`, the console's table under the game's dither
word. A test evaluates both shaders over every cell of the matrix
(`both_hosts_dither_a_gouraud_screen_quads_opaque_write_alike`).

A Gouraud quad linked with the 2D chrome sits behind the packet that lowers the
dither bit, so it carries `screen_prim::FLAG_CHROME` and neither table reaches it.
The slot machine's rules page is the case: its window is `POLY_GT4` marble tiles in
bucket `1` behind `0xE100001E`.

**The dialogue window's fill raises the bit again.** `FUN_8002C69C` links its own
draw mode with dither on (`SetDrawMode(p, 0, 1, 0x1E)`, the `jal` at `0x8002FEE4`)
ahead of two identical mode-0 `POLY_G4`s, then lowers it for the border
(`0x8002FF44`). Two dithered halvings on 5-bit channels come to `(B + 3F) >> 2`.
In PSX mode both hosts draw the fill a row at a time (`ui_tint::set_fill_rows`) and
do that sum in a shader: the window in the text shader's `dialog_fill`, the page in
`ScreenPrimPass.drawDialogFill`. The page's dialogue is on a 2D canvas over the GL one,
which cannot read the frame it covers, so `play_dialog_draws_json` hands the rows over
apart (`fill`) and they go into the GL frame under the canvas, which keeps the border
and the text. The clean picture draws one sprite at alpha `191` on both, the same blend
at 8 bits. The PCSX-Redux box stills read about `.88` of
their pixels identical on the sprite and `.97` to `.99` on the rows.

In the `legaia-engine play-window` binary PSX mode is opt-in
(`--psx-render`, the launcher's PSX rendering row, or `LEGAIA_PSX_RENDER=1`),
and turns on the native target with it; the play page's "PSX rasterisation"
box is the same switch.

### The native target

`Renderer::set_native_resolution(Some((320, 240)))` draws every pass of a
frame - the 3D scene, the composited screen primitives, the text and sprite
overlays, the fades - into an offscreen texture the size of the PSX display
([`native_target`](../../crates/engine-render/src/renderer/native_target.rs)),
and presents it with a nearest-neighbour blit at the largest whole scale the
window holds, black around it. While it is on, `Renderer::surface_size` is
the native size, so every host lays its 2D out at stage scale 1 without
knowing the window is larger (`Renderer::presented_size` is the window's), and
`capture_rgba` reads back the native frame itself. The browser page does the
same with its canvases: PSX rasterisation gives the GL canvas and the overlay
canvas a `320 x 240` backing store and lets the browser magnify them with
`image-rendering: pixelated`. The page also takes the window's whole step: its
stage takes the largest whole multiple of `320` device pixels (`devicePixelRatio`
times the CSS width) that the layout offers, and the rest of the column, or of
the screen in fullscreen, stays letterbox (`fitPixelExact` in
[`play.html`](../../site/_content/play.html)). Stretched to the layout's width,
a stage pixel would come out two or three device pixels wide by turns.

In widescreen the target keeps the display's `240` lines and widens to the
view's ratio (`widescreen::psx_target`: `320 x 240` at 4:3, `426 x 240` at
16:9), so the vertex snap, fill rule and dither stay retail's at stage scale 1
while the horizontal-plus view shows more of the scene. The vertex stages read
the stage's real width, not the console's `320`. A 4:3 view is the retail frame
the image channel scores.

The target follows the display retail runs. The slot machine runs a 640-wide
display ([`minigame-slot-machine.md`](minigame-slot-machine.md#the-display-is-640-wide)),
so while it is up the window's PSX frame is `640 x 240`
(`minigame_hud::display_width`, `Renderer::set_screen_display_width`): the screen
primitives are authored in its pixels, the stage and scene rects stand down, and
the blit lays the frame out as the 4:3 picture the display shows, each pixel half
as wide as it is tall. The play page sizes its canvas the same way
(`play_screen_display_width`). Off PSX mode the stage stays 320 wide.

A display filter replaces the nearest-neighbour blit and fills the window at
the frame's aspect ([display filter](#display-filter-enhancement-not-retail));
the capture still reads the native frame itself.

Off PSX mode the same target serves one presentation case
(`fill_target_for`): a window just short of a whole step of the stage - at
least `FILL_MIN_RATIO` (0.95) of the next one, as a 960x720 window that a
768-pixel-tall screen clamps to 960x699 - draws the whole frame at that step
(960x720) and the blit's fit branch shrinks it onto the window. Text and
sprites keep their whole-step grid and stay lined up with the 3D, where the
window-sized frame would fall a whole step (640x480) with black around it.
The *Pixel-exact scaling* option (`OptionsState::integer_scale`) skips this
case, so the stage stays on the whole step below and every stage pixel covers
the same number of window pixels.
Retail's persisting battle frames (`set_frame_persist`) stay a PSX-mode
behaviour: the clean mode's fill target clears every frame as its window
frame does.

The page's context has MSAA, which cannot change after creation and which WebGL
cannot turn off on the canvas's framebuffer. So a PSX frame on the page draws into
a single-sample framebuffer of its own
([`webgl-psx-target.js`](../../site/js/webgl-psx-target.js)) and is copied to the
canvas once: "the screen" is that framebuffer until the frame ends, reads inside
the frame included. On the canvas itself the fill rule below would not hold, since
a polygon edge resolves to a blend of partly covered samples. The native renderer
is single-sample throughout, and the page's enhanced mode keeps its MSAA.
The scene program samples its UV, Gouraud colour and corner weights at the
centroid (`centroid` on `v_uv_pw`, `v_affine_w`, `v_flat_rgba_pw`,
`v_prim_bary_pw` in [`webgl-shaders.js`](../../site/js/webgl-shaders.js)): an
edge pixel the primitive only partly covers is otherwise shaded at the pixel
centre outside it, and the UV extrapolated there reads past the primitive's
texels. On the battle ground grid that is the VRAM round the tile's
`(192..=255)²` window, palette entry `0`, so every grid seam would draw as a dashed
bright line, green on `map01` (`map01` battle frames: hundreds of such pixels
per frame shaded at the centre, none at the centroid). A single-sample target shades at the centre
either way, so the PSX frame is unchanged.
That framebuffer runs bottom-up, so where a snapped edge lies exactly on a row
of pixel centres its rasteriser hands the tie to the other side from the window's
top-left rule: every flat 3D edge would draw a row low, and a slanted edge through pixel
centres, or the seam of a rotated quad's two triangles, would give its pixels to the
other triangle (a cast's shards in hairlines). So both PSX passes on the native
target draw upside down into a copy of the frame and flip the copy back, which
gives every edge the window's rule: the screen primitives
(`ScreenPrimPass.drawRuns` in [`play-app.js`](../../site/js/play-app.js)) and the
scene pass (`TmdRenderer.sceneFlip` in
[`webgl-tmd-assembled-scene.js`](../../site/js/webgl-tmd-assembled-scene.js), a
`FrameFlip` from [`webgl-psx-target.js`](../../site/js/webgl-psx-target.js)). The
scene pass's vertex stage mirrors y after every rule that places a corner
(`u_flip_y` in [`webgl-shaders.js`](../../site/js/webgl-shaders.js)), and its
fragment stage reads the window position, the facing and the dither row the right
way up (`fragCoord`, `frontFacing`); the copy carries depth both ways, so the
passes after it test against the scene's depth. Ambient occlusion resolves onto
the frame between two flipped halves. A frame drawn the right way up (a copy the
driver refuses, or `window.__psxFlipScene=false` for a comparison) falls back to
lifting the primitive a sixteenth of a row (`PSX_NATIVE_TIE_ROWS`), the smallest
step its sub-pixel grid keeps, with the UV and the Gouraud colour read that much
lower again; that settles flat edges only
([host drift](../tooling/host-drift.md#the-host-pair-run)).

At stage scale 1 PSX mode rasterises the GPU's way, which no fragment trick
at a window-sized target could. The snapped vertices move half a stage pixel
down and right (`psx_native_centre`, PSX mode's `psx_params.z = 2`), so the
host's pixel centre is the integer point the GPU tests a pixel at, and the
host's top-left rule there is the GPU's fill rule: coverage is whole stage
pixels, each owned by one primitive, and a sliver thinner than a pixel lands
on the pixels the GPU gives it. The UV interpolated at that point is the GPU's,
and the texel is that UV plus half a texel on both axes (`psx_texel_uv`) - the
GPU's interpolators start from the vertex value plus one half, so the texel is
the UV rounded. The half-row texel move of the window-sized mode is not used
there: the sample point is already the row's.

On a texture drawn at one texel per pixel the rounding and the
window-sized mode's reading (the texel at the pixel centre along the row and
at the row itself) pick the same texel; they part on scaled texturing, and
there the rounding is what Mednafen captures show: drawn the other way,
`ending_vignette_fullscreen`'s mean pixel error is three times what the
rounding leaves. PCSX-Redux captures are drawn by its software GPU, which
takes the texel with no bias - at the pixel centre along the row and at the
row itself - so scored against the console's rule a scaled texture on a
PCSX-Redux state reads as a miss that is the capture's rasteriser, not the
engine. `Renderer::set_psx_texel_rule(PsxTexelRule::PcsxRedux)` samples that
rule instead; it is an instrument, not a player mode
([retail-compare](../tooling/retail-compare.md#the-image-channel)).

That GPU's rows also cover other pixels than the console's. It walks each
edge in 16.16 from the corner's whole `x` and fills `[left >> 16, (right >>
16) - 1]` on every row (`src/gpu/soft/soft.cc`, the `drawPoly*` row loops:
`xmin = m_leftX >> 16`, `xmax = (m_rightX >> 16) - 1`), so pixel `j` is drawn
when `left < j + 1 <= right` - the console's test at the integer point
`j + 1`, with the tie on the other side. An edge on a whole pixel (a snapped
corner's own column) covers the same pixels either way; a slanted edge's row
starts and ends one pixel further left. Its rows are the console's
(`m_yMin = y1`, `m_yMax = y3 - 1`). Under the rule the snapped vertex moves a
hair under half a stage pixel left instead of half a pixel right
(`psx_native_centre_rule`), which puts the host's pixel centre on that point.
The span also starts from the left edge's own `U` / `V` and steps a whole
pixel per pixel (`posX = m_leftU`, `posX += difX`), so pixel `j` takes the
value at `j + fract(left)`: the fragment finds its row's left edge back along
the row from its barycentric weights (`PCSX_SPAN_PROBE`) and samples there,
stopping `PSX_ROW_EDGE_MARGIN` inside the triangle, so a left-edge pixel
reads the edge's own texel. `koin3_disco_king_points_box` shows it: a dance-hall
beam's left edge maps the bright first row of its strip texture
(`V = 0x40`), which the capture draws as a solid one-pixel line one column
left of where the console's rule puts the beam's first pixel.

One row loop keeps a pixel the rule drops: an opaque flat-shaded textured
triangle on a 4- or 8-bit page (`drawPoly3TEx4` / `drawPoly3TEx8`, the path
without semi-transparency or the mask test) fills `xmax = right >> 16`, less
one only where that leaves a pixel, so a row whose edges meet in one pixel
paints it. A body's edge-on triangles show as hairlines. Every other polygon
path - flat, Gouraud, textured or not, semi-transparent or not, the 15-bit
pages, the outline-walked `POLY_FT4` - fills `(right >> 16) - 1`; sprites and
fills are whole rectangles.

No sample point draws that row, nor the pixel a truncated edge quotient adds where
the exact edge meets a whole pixel. A battle or field frame under the instrument
therefore draws each primitive a hair wide (`pcsx_edge_margin`, an opaque `FT3` over its
whole box) and the fragment keeps the pixels the integer walk fills
(`pcsx_tri_span`, `quad_walk_span`). A field frame links each primitive at its own
entry as a battle frame does, and the host's sample point drew a slanted wall
seam a pixel off its walk every few rows: `rayman2_field_door_hop` reads `.9945`
without the walk's spans and `.9998` with them.

The walk also decides which half of a split quad paints a pixel. PCSX-Redux draws
a Gouraud or untextured quad's second half `(v1, v3, v2)` first and its first half
`(v0, v1, v2)` over it (`drawPoly4TGEx4`, `drawPolyShade4`), and each half's
truncated walk puts the shared edge a hair off the exact one. A pixel the first
half's walk fills takes that half's texel and colour, whichever side of the exact
edge its sample point lies (`prim_tri_walked`): on a battle ground cell or a body's
quad the other half's plane read a texel or a colour step apart, an isolated pixel
on the diagonal.

The same loops blend a flat packet in pixel pairs and, where a span is odd, its last
pixel alone (`getTextureTransColShade`). That routine leaves green and blue in place
in the 15-bit word, so mode 3's shift and mode 2's subtraction keep fractions the pair
routine drops, and its mode 0 halves the texel ahead of the modulate
(`pcsx_odd_pixel_foreground`). The composited screen quads a field frame links
into the same table take the rule too (`blend_out` in the screen overlay): an
actor's drop shadow is four mode-0 `POLY_FT4` cells, and the last pixel of each
odd row read a step brighter than the capture where the pair's average stood in
for `(B >> 1) + ((t5 >> 1) * c8 >> 7)`.

The same emulator draws a `POLY_FT4` whole. The console splits every quad into
two triangles, and so does PCSX-Redux for a Gouraud one (`drawPoly4TGEx8`), but
its `drawPoly4TEx8` walks the flat-shaded quad's left and right outline chains
(`setupSectionsFlatTextured4`) and steps `U` and `V` linearly along each row
between them. Where the four corners lie on no one UV plane the two laws map the
texture differently, by many texels on a large quad. Under the rule, the upload
hands the vertex stage the quad's four UVs on the normal lane, and
`quad_walk_uv` repeats the walk per fragment. Only the TMD builders know a
primitive's kind (`TSB_FLAT_QUAD_BIT`): a Gouraud quad of four equal colours is
common, and it splits. `noaru_field_card_walk`'s ice floor shows it largest: a
raster of the state's own table reads `.921` against its frame by triangles and
`.996` by the walk, and the port's frame reads `.998` by the walk (`.913` by triangles).

The walk also decides which pixels the quad covers. Its chains bound the
polygon from the top corner down the right chain to the bottom corner and back
up the left; the console's triangles cover the outline `0 -> 1 -> 3 -> 2`. The
two agree until the GTE's `SX` / `SY` clamp folds a quad: two corners pinned at
the screen limits can twist the outline into a bow-tie, whose triangles overlap
where the walk fills the corners' hull. `balden_devil_pump_pre_multi_cutter`'s
far shot (state `0x2E`, the camera's `TR.z` `13715`) holds the stage's grass
panel as a `POLY_FT4` with corners `(-1024, -146)`, `(1023, 147)`, `(291, 66)`
and `(636, 46)` in both buffers' tables. Raster by triangles, the table draws
the panel's top edge from the first corner to the second with sky above it,
which is the port's frame to the pixel; the capture's walk fills `0 -> 3 -> 1 ->
2` and the grass covers the top tenth of the screen. Under the rule each corner
of a flat quad stands in for the one whose slot it takes in the walk's outline,
wound as the packet's first triangle is (`quad_walk_outline_corner`), so the
two triangles cover the walk's polygon and the fragment reads the walk's UV.
The film's state `0x2E` reads `.895` by triangles and `1.000` by the walk on the
film's block score (`within`). Pixel for pixel it reads `.826`: the panel's top
band, where the capture draws one dark texel a row (green `1` of `31`) and the
port the panel's textured grass two to three steps brighter, the walk's UV or
cue across the folded corners not carried yet. The
console draws neither: its first triangle spans `2047` columns and the
polygon-size limit skips it. The stand-in runs in battle frames only. On the
field it lifts `map03_field_door_hop` (`.997` to `1.000`) but opens black holes
in `concend_field_door_hop` and `vozz_field_card_boot` that the captures do not
show, on passes that test the per-face winding; how the walk meets the field's
winding test is not read yet.

Taking the row itself puts a fragment on its triangle's top edge exactly on
that edge, whose `V` is the corner's own value. The host's interpolation lands
a hair either side of it, and truncated, the outside value reads the texel row
above the primitive's UVs. On the battle ground grid that row lies outside the
tile's `(192..=255)²` window: VRAM zeros, CLUT index `0` (`0x0220`), which the
stage colour brightens to a pure-green line along every grid row whose top
edge is on screen. Under this rule a fragment on a top edge moves down to
`PSX_ROW_EDGE_MARGIN` inside its triangle (`psx_row_inset`), the same margin
the window-sized mode's row move stops at; a fragment inside its triangle
keeps its row. The console's rule needs no move: its half-texel bias already
rounds the edge value onto the corner's row.

Under the console's rule the snapped corners and the byte UVs put a texel
boundary exactly on many pixel centres: on a battle ground grid tile, whole
rows of them. The float interpolation lands a hair either side, differently
on each host, and the window and the play page sampled those rows a texel
apart (`0.4%` of a battle frame, the largest share of the hosts' remaining
difference). Both read `PSX_TEXEL_TIE_BIAS` (a 256th of a texel) past the half
texel, so such a tie takes the texel the exact UV rounds to on both. Against
the mednafen states' frames the bias moves as many states up as down; the
same bias taken below the boundary reads sixteen of eighteen moved states
worse.

The clean frame truncates its UV past the same bias. There a primitive whose
corners share one `V` (an effect beam sampling a two-texel strip) puts every
fragment on the tie, and the page's `uv * w / w` landed a hair under it where
the window's `linear` varying holds the corners' value: the page read the row
above on part of the primitive ([host drift](../tooling/host-drift/open-differences.md#a-texel-tie-in-the-clean-frame)).

The composited screen primitives take the same pixel centre and texel bias
on the native target: a sprite drawn one texel per pixel samples the same
texels either way, and a scaled quad - an ending vignette's photo shrunk to
a corner - samples the GPU's.
Under the PCSX-Redux rule they take no half-texel bias. That emulator walks a
flat `POLY_FT4` whole from the left edge's `U` / `V` at the first column and
the row's own `V` (`SoftRenderer::drawPoly4TEx4`, `posX = m_leftU`), and splits
a `POLY_GT4` into triangles that read the texel at the pixel centre along the
row (the 3D pass's rule); `screen_prim::FLAG_GOURAUD` tells the two apart. A
quad drawn one texel per pixel reads the same texel under every rule; a scaled
one - a fog sheet - reads its emulator's. Taking the console's bias there had
put every fog sheet on a PCSX-Redux state half a texel off its capture.

The Gouraud colour is rounded as the UV is: the console's interpolators start
half a unit up for both. Drawn from its own packets, `keikoku_chest_pre`'s frame
matches on `.945` of its pixels with a truncated colour and `.995` with a rounded
one.

Where along the row it is interpolated is the PCSX-Redux rule's, as the
texel's is. That GPU's row loops start the Gouraud `R` / `G` / `B` from the
left edge's own values beside `U` / `V` (`cR1 = m_leftR`, `cR1 += difR`), so
pixel `j` takes the colour at `j + fract(left)` too, and under the rule the
fragment's packet colour moves back along its row by the texel's distance
(`pcsx_span_colour`, `pcsx_span_back`). On a steep ramp the host's own
centre is a whole step of colour further right. Rogue Flame's rays are the
case: each is two `GT4`s bright on their shared edge and black on the outer
ones, under an additive blend, and at the host's centre every ray drew one
to two pixels off along both sides
(`battle_rugi_rogue_rogue_flame_mid_cast` `.988` against `.996`).

### The GPU's line walk

The GPU draws a line packet (GP0 `0x40..=0x5F`) between two whole-pixel
endpoints, one pixel a step along the longer axis, both ends lit. The screen
primitives are quads, so PSX mode stands a line in as the runs of a row it
lights, each a one-row flat quad (`render-kernels::gpu_line`): a
semi-transparent line blends each of its pixels once. Two rules step the
minor axis, and they part only where the ideal line crosses a pixel boundary
exactly half way:

- the console's fixed-point walk orders the ends left to right, steps the
  delta over the longer extent in 32.32 with the division rounded away from
  zero, and starts half a pixel in, so a tie rounds toward the far end and a
  zero-length line lights its pixel. This is the rule the accuracy emulators
  document from hardware tests; no console capture in the corpus pins it;
- PCSX-Redux's software GPU (`drawSoftwareLineFlat` in its `soft.cc`) runs a
  midpoint Bresenham per octant that keeps the row on a tie and draws nothing
  for a zero-length line. It is that emulator's capture rule, read where its
  span rules are (`ui_tint::truncated_rows`).

The slot machine's paylines take it on the 640-wide display
([paylines](minigame-slot-machine.md#the-paylines-are-3d-lines---fun_801d3380));
their diagonals cross a row boundary half way at step 177 of 354, the one
pixel each where the two rules part.

A Gouraud line (`0x50..=0x5F`) steps its colour one step a pixel along the
same walk (`gpu_line::shaded_line_pixels`), and the two rules part again:

- the console carries each channel in 20.12 fixed point from the first
  point's value plus one half, the step the colour delta over the longer
  extent truncated toward zero, and dithers the pixel when the draw mode's
  dither is up;
- PCSX-Redux (`drawSoftwareLineShade` and its four octant loops) carries
  8.16 from the first value, truncated, and writes the pixel undithered. A
  sloped line it walks right to left is turned round with both colours set
  to the second point's (`rgb0 = rgb1; ...; rgb1 = rgb0;`), so it draws flat
  in that colour; an axis line keeps its gradient.

PSX mode stands each run of a row and colour in as one quad
(`gpu_line::shaded_line_run_quads`), a Gouraud one under the console's
rule so the renderer dithers it. Deadly Rain's streaks
(`cast_rain::rain_line_prims`) and both fishing lines
(`engine-ui::fishing::line::fishing_line_prims`) draw through it; the hosts
hand the walk to the composer (`screen_layers::line_walk`), and the clean
stage keeps a one-pixel quad along each line.

The other line packets retail builds, by the code byte stored at a packet's
`+7` or the word at `+4` (a sweep over `SCUS_942.54` and every overlay; a
packet whose code is copied from a table would not show):

| Builder | Where | Code | Draws |
|---|---|---|---|
| `FUN_801D3380` | slot machine (PROT 0975) | `0x43` | the five paylines |
| `FUN_801F7B88` | Slippery summon (PROT 0920) | `0x53` | Deadly Rain's streaks (`render-kernels::cast_rain`) |
| `FUN_801D7EA0` | field (PROT 0897) | `0x40` | the field ripple's row clear ([the field ripple](#the-field-ripple)) |
| `FUN_801E7448` | field (PROT 0897) | `0x40` | a grey cross under the debug top view |
| `FUN_801D26CC` | fishing (PROT 0972) | `0x50` | the fishing line, fish to rod tip |
| `FUN_801D5298` | fishing (PROT 0972) | `0x50` | the line a landed fish hangs from |
| `FUN_8001CE34` / `FUN_8001CCFC` | `SCUS_942.54` | `0x40` | dev 3D and 2D lines; no live caller |

The PsyQ `SetLineF2` .. `SetLineG4` helpers in `SCUS_942.54` have no caller,
and no builder makes a polyline. The paylines, the rain and the fishing lines
draw through the walk. The world map's scanline is a full-width horizontal
line, where the two rules agree, and no host draws its emitter's batch: the
scripts that arm it run in field scenes, where the port does not keep their
words
([`world-map.md`](world-map/render-dispatch.md#fun_801d7ea0---world-map-poly_ft4-batch-emitter-832-bytes)).
The debug cross and the dev helpers have no live caller.

### The GPU's own interpolation

On the native target a fragment does not take the host's interpolated UV and
colour. The vertex stage hands down the primitive's corners in whole stage pixels;
the fragment extrapolates its varying to those corners, which lands on the
packet's own bytes, and runs the GPU's integer rule from there
(`psx_interp.rs`, `gpuInterp` on the page): each gradient a 12-bit quotient truncated
toward zero, stepped from one corner's value plus one half. About a hundredth of
a frame's pixels depend on that truncation. Under the PCSX-Redux instrument the
same corners run that emulator's 16.16 edge and row steps, and a flat textured
quad its outline walk, in integers too.

Three more rules travel with it:

- the depth cue runs on the corner colours, as `DPCS` does, and the GPU
  interpolates the result; a corner on or behind the eye reads the cue at depth
  zero, so a draw whose object carries one `IR0` word (the battle backdrop's
  `+0x78`, an actor's tint) keeps it over a packet the GTE's `SX` / `SY` clamp
  folded, as retail's leaf loads that word for every packet ahead of `DPCS`
  (`lwc2` into `IR0` at `0x80044F5C` in `FUN_80044DC8`);
- a quad whose two halves face opposite ways is drawn whole, since retail links
  the packet when either half faces the eye;
- a ground cell's corners come from its flat reference with the mesh's
  depth-test sink (`GROUND_SINK`) taken back out, through the ground emitter's own
  arithmetic.

The window's 2D primitives (`ScreenPrim`) run it too: each quad carries its whole
packet to the fragment (`screen_prim::QuadPacket`). A blended
untextured Gouraud quad brings its own draw mode, which keeps the dither up in the
chrome buckets as well:
the attached lights (`0xE100023E`), the credits' fade bands (`0xE1000255`).

One quirk is the PCSX-Redux instrument's alone. That emulator writes an undithered
opaque Gouraud texture two pixels at a time (`drawPoly3TGEx4i`) and hands each
pair's colours down in one `int16_t`, so the second pixel takes the first's colour
(`prim_colour_rule`).

### A far-arm fan is two triangles

Every rule above reads the primitive's corner record, and the record comes from
the primitive plan (`prim_near_reject::prim_corner_plan`), which takes two
triangles sharing an edge as one `GT4` in packet order: corners `v0 v1 v2 v3`,
halves `(v0, v1, v2)` and `(v1, v3, v2)`. The far arm (`FUN_8002735C`, a raised
`+0x42` node, [what a raised node draws](renderer/mesh-leaf.md#what-a-raised-0x42-draws))
links a kept quad as two `GT3` packets fanned on `v0`-`v3`, each in its own
bucket, and `object_effect::far_arm_mesh` emits that fan on shared corners, so
the plan records it in outline order. The console rule (`prim_tri_at`) tests
a point against the outline edge `v1`-`v2`, so it interpolates the fan's second
triangle over the first one's corners, its third corner's UV and colour
extrapolated and clamped to a byte, and links the pair at one `AVSZ4` depth.
Under the PCSX-Redux instrument the quad then reads as folded, the widening margins (`pcsx_edge_margin`) point inward,
and the shared edges of abutting quads open into one-pixel gaps and double rows.
Re-led into a packet-ordered `GT4`, the seams close but that emulator's quad size
limit, which retail's two `GT3`s never meet, drops a floor slab. PSX mode
therefore gives each fan triangle corners of its own
(`object_effect::set_fan_triangles_apart`, which both hosts raise with the mode),
so each interpolates, links, walks, size-limits and widens as the `GT3` it is.
Clean output keeps the shared fan, whose near reject and mean-depth order also
read the record.

### An object's registers are floored on the CPU

Retail floors three times before a vertex reaches the GTE: `MulMatrix`
(`FUN_8005B3A8`) each entry of camera times object to q3.12, and `MVMVA` the
camera's and then the object's translation to whole units. An `f32` clip matrix
cannot hold the value those floors read, so a translation just under a whole unit
came out one high and the object stood up to half a pixel off.

`render_kernels::gte::GteDrawCamera` takes a draw's placement back out of its clip
matrix as the whole units and q3.12 entries it was built from, multiplies them by
the frame's camera words in integers and hands the shader whole registers, which an
`f32` keeps; the vertex stage then runs `MVMVA` in integers (`gte_mvmva`). A draw
off that grid keeps the host's matrix. Where the translation floors depends on the
walk:

- an actor or placed object (`FUN_8001ADA4`) runs its world position through the
  camera's `TR`, floored once already;
- a decoration cell (`FUN_801F7088`, the overworld's `FUN_801F69D8`) and a ground
  cell are taken relative to the focus on the CPU and run under the eye words, so
  they floor once (`cop2 0x480012` at `0x801F76F8` / `0x801F7058`). The draw's
  `DRAW_ORDER_CELL` word says so.

The field, the overworld (a scripted shot over it is a `1x` frame like the
field's), the dance hall, the Baka duel and the fishing pond draw this way. The
play page draws the same way: each frame it asks
`play_render_gte_camera` for the frame's words, and each draw
`play_gte_draw_matrix` for the rebuilt matrix (the same kernel call), which its
vertex stage reads as `u_gte_mvp` with the integer `MVMVA` (`gteMvmva`) and the
focus and eye words (`u_gte_focus`, `u_gte_eye`). A draw under the camera takes
registers of its own: an instanced run carries them per instance (`u_gte_inst`, an
RGBA32F row an instance, read by `gl_InstanceID`), so it still draws as one call. A frame
drawn by entry gives each placement a link base of its own; an instance carries its link
word above its cue mode (`a_inst_m3.w`), so the run still forms. The page asks for each
distinct draw matrix once a frame (a memo over `play_gte_draw_matrix`).
Consecutive field-FX parts of one shape merge the same way into one mesh: each
part's registers and model ride its row (`u_gte_draw` 3, the row
`gl_VertexID / u_part_verts`), so the overworld's river mist, 32 parts, draws as
one opaque and one blend call.
A field move-VM part or draw-kind-4 node, which the page otherwise bakes into
its world-space effect stream, keeps its own frame and model under the camera
(`play_field_fx_part_*`), as the window's field-FX pass draws each part through
`fx_cam * model`. The dance hall and the Baka duel, which the page draws through
its single-mesh path, take the frame's registers there (the venue camera, the
duel camera); the page draws the hall in raw world coordinates
(`play_mg_dance_origin`, `play_mg_dance_venue_vp_world`), as the window bakes it,
since a frame re-based on the dancer's spawn floors the camera translation apart.
An NPC's rotation is retail's table pair (`placement_rotation`, `FUN_80026988`)
on both hosts, tilted or not: a float yaw sits between the table's entries, so
its draw kept the `f32` matrix on the window while the page's took registers.

### A flagged colour word raises the cue's low bit

`FUN_80043390` sets bit 0 of the cue weight when the colour word's top byte is not
zero (`ori a2,a2,1` at `0x800433CC`), and the object then draws through the
depth-cue leaves. At weight `1` toward the word's own `0x808080` a channel above
`0x80` drops by one and any other stays. The top byte is set by a record's cull
radius (`+0x1E`) or its flag `+0x12 & 0x800`. A script's 24-bit colour write clears
it (`World::object_colour_word_cleared`), and a light-source row takes no part
(`TSB_LIT_ROW_BIT`). An overworld decoration cues toward `0xD0D0D0` instead, by its
`TR` z with the same bit raised. `DRAW_ORDER_CUE_RAISED` carries it in PSX mode on
the window. The page reads the same words per placed object and terrain cell
(`field_placement_cue_words`, `field_terrain_cue_words`), stages the cue the same
way (`_placementCue`: `RAISED_CUE` with no ramp, or a constant weight with its low
bit set), passes over a lit row in its vertex stage (the lit copy carries
`TSB_LIT_ROW_BIT`, as the window's does), and takes a decoration's cue off its
cell's registers (`play_decoration_cue_ir0`). On the host pair's `lamp_walk`
under `--mode retail` this took the mean pixels apart from `1.21%` to `0.82%`.

### What the clean rasteriser leaves on a retail frame

Off PSX mode the engine draws every vertex at its exact sub-pixel position.
Retail's are truncated, so against a capture the clean frame's texture
content sits about half a stage pixel right, and its rows match. The vertex
positions themselves agree to the census: matched against the packets on a
state's own ordering tables (`draw-family-diff.py`'s per-triangle file), the
engine's corners sit `+0.5` from retail's integer ones on both axes, the
truncation's mean, on a card-boot state and a played-forward one alike, and
the HUD lines up exactly. The horizontal half pixel is what is left once the
scanline's texel row is accounted for: a reference rasteriser over the
retail packets matches both emulators' frames with coverage on the integer
pixel and the texel taken at the pixel centre along the row and at the row
itself across it.

PSX mode removes it. On the retail field states it was tried on the offset
goes and the block score rises or holds within a block (`kor5_field_card_boot` `x +0.56` to `+0.04` stage pixels,
`doman_field_card_boot` `+1.39` to `+0.23`, `conc_field_card_boot` `+1.00`
to `+0.17`), and the battle states it was tried on score the same in both
modes.

### What PSX mode still leaves

At a window-sized target PSX mode is not a uniform gain over the clean
rasteriser: the field states mostly rise, while thin geometry drops - a hit
spark's spikes (`battle_melee_hit_spark`), a cast's ice shards
(`nivora_duel_mid_blazing_slash`). The host covers a pixel wherever the
snapped triangle crosses one of its framebuffer sample points, a supersample
of the stage pixel, while the GPU tests one point per stage pixel. That is
what the [native target](#the-native-target) is for, and the retail-compare
image channel scores PSX mode only on it
([retail-compare](../tooling/retail-compare.md#the-image-channel)).

The GPU's rule cannot be had at the window-sized target by discarding
fragments. A fragment can test the stage pixel's own point with the fill
rule's tie break, but the host only rasterises the part of a stage pixel
inside each triangle: where an edge crosses a stage pixel, the triangle the
rule gives the pixel to has fragments on its own side only, and the other
side's fragments are the ones the test drops, so every diagonal shared edge
cracks.

### A posed body stands where the GTE puts it

In PSX mode both hosts place every vertex of a posed field body (the placed
NPCs and the player) where
retail's integer pipeline puts it, not where the `f32` skin and model matrix
do. The actor draw walk `FUN_8001ADA4` runs `MVMVA` (`sf = 1`) of the actor's
world position through the camera matrix into its eye-space translation
`+0x2C..+0x34`; the posed arm `FUN_8001B964` multiplies the camera matrix
into the actor's `RotMatrix`, `FUN_8001BE80` runs `MVMVA` of each bone's
translation through that product with the actor's translation as `TR`, and
the matrix turns by the bone's angles in place, Z then Y then X, ahead of
the TMD renderer's `RTPS`. Every one of those steps truncates toward minus
infinity, so each translation sits up to a whole eye unit below the exact
value, and at a close-up's depth the sum is about half a stage pixel on every
edge of a character. Port: `legaia_render_kernels::gte::field_actor_bones`
(the per-object `RT` / `TR`) and `ActorGtePlace`, which hands each eye-space
point back through the inverse of the frame's camera view so the body draws
through the camera alone. The window places through its posed builders' hook
(`tmd_to_vram_mesh_posed_with` / `tmd_to_color_mesh_posed_with`); the play
page asks `play_npc_exact_positions` / `player_exact_positions` over its
object-local mesh and draws the answer under the frame flip alone
(`field-actors.js`, `play-view-frame.js`). `web-play`'s
`both_hosts_place_a_body_on_the_same_corners` holds the two on the same
corners, and the host pair's `town_walk` and `dialog` under `--mode retail`
read `0.00%` apart (`0.04%` with the page alone on the `f32` skin). The
placement moves with the camera, so the window re-places its NPC meshes every
redraw instead of memoising them per pose: each slot keeps the halves its TMD
emits (`legaia_tmd::mesh::PosedPlacement`) and writes the new corners over its
own vertex buffers (`Renderer::rewrite_vram_mesh_positions`), so a redraw walks
no packet and allocates nothing.
`LEGAIA_DIAG_FLOAT_ACTORS=1` keeps the window on the `f32` skin as a probe,
`window.__psxFloatActors = true` the page.

A posed prop (a placed object whose bind names a clip: `town01`'s windmill, a
house door) is an actor to retail's draw walk too, so in PSX mode both hosts
pose every one, resting or not, on the GTE's corners: the placement's model
without its coplanar lift, turned and moved by its actor, through
`ActorGtePlace::bones_of_model_into`. The window builds the posed mesh through
`tmd_to_vram_mesh_posed_placed`; the page asks `field_prop_exact_positions`
(`engine-scene`'s `hybrid_env_positions_posed_placed`, the same two builders
under one hook), keyed by `field_prop_exact_stamp`, and draws the answer under
the frame flip alone with no depth lift (`psxPlaced` on the draw). On the host
pair under `--mode retail` this took `town_walk` from `0.88%` to `0.20%` of
pixels apart and `menu` from `1.52%` to `0.13%`.

Measured on `town0e_epilogue_mei_closeup` against the packets on the state's
own ordering tables (`LEGAIA_DIAG_DRAW_TRIS` beside `mednafen-state
display-list --json`): with the `f32` skin Mei's corners sat about half a
stage pixel right of retail's, while the floor's in the same frame matched
across to `0.1`; placed through the GTE, every corner's `x` lands on retail's
integer and all but one `y`. The image score reads `.998`, against
`.968` with the `f32` skin. Across the corpus, against the same binary under
`LEGAIA_DIAG_FLOAT_ACTORS=1`, the rises are the close-ups (`vozz_ozma_hatching_crawl`
`.978` to `1`, `urudre2_king_nebular_dialog` `.980` to `.996`) and the largest
fall is `.006` (`conc3_ceremony_mist_monsters`, whose soldier stands between
the two ordering tables' turn phases either way). The overworld's player takes the same
placement through the walk camera (`FieldCameraFrame::field_view` re-expresses
its frame as a field view under the same `6x` base matrix), and so do the
dance floor's bodies: the dancers are field actors the walk draws through
`FUN_8001B964`, and `DanceCastScene::pose` places each body whose clip
resolves through the venue camera when a host hands it an `ActorGtePlace`
(`DanceCastSurface::frame_placed`, called by the window and by the page's
`play_mg_dance_scene_frame_placed`). `LEGAIA_DIAG_FLOAT_DANCE=1` /
`window.__psxFloatDance = true` are the dance's probes. The five retail
dance stills rise (`minigame_dance_retail_dancing` `.967` to `.983`); the
overworld stills hold.

Battle bodies take the same placement. The battle draw pass `FUN_80048A08`
runs the same chain under the battle's `4x` base matrix: the camera matrix
into the body's `RotMatrix` (`FUN_8005B3A8`), the render scale
(`FUN_8005B4E8`), and per channel an `MVMVA` of the stream's translation
with the body's eye-space translation as `TR`, then the Z, Y, X turns.
`ActorGtePlace::battle` places through the drawn camera
(`World::battle_draw_pose`) and hands the points back in the battle's
world-scaled render frame, so a placed body draws through the battle camera
without the world scale the other actor draws compose on. Both halves of a
body take it (the window's posed override and `battle_body_color_mesh_placed`;
the page's `play_battle_actor_exact_positions` over either rig); a shattering
body, which reads its mesh space, stays on the `f32` skin; the after-image
ghosts are placed at their own ring position. A floor-clipped body is placed too, its mesh-space clip
taken into the placed frame through the body's model and the world scale
(`battle_draws::battle_actor_placed_floor_clip` over `battle_body_model`, the
model both hosts compose): on the `f32` skin Meta's clipped creature cost the
`0x9E` film's arm 7 `.996` to `.991`. The window stages that clip on a placed
body; the page asks `play_battle_actor_placed_floor_clips` on a frame that
clips a body and stages it on a body it placed. `LEGAIA_DIAG_FLOAT_BATTLE=1` /
`window.__psxFloatBattle = true` are the probes. Across the corpus the
battle stills move the most where a body fills the frame
(`battle_nilboa_rock_lizard_earthquake_mid_cast` `.979` to `1`,
`rikuroa_caruban_pre_fire_breath` `.954` to `.967`); the largest fall is
`.006` (`battle_deene_ironman_jagged_earth_mid_cast`).

#### What else a battle places

In PSX mode the battle's effect nodes and parts, its effect-pool billboards, the
ground shadows and the backdrop's turned slot 1 stand on the GTE's corners too
(`ActorGtePlace::node`, `billboard`, `battle_ground_shadow_gte`,
`backdrop_spun_model`; both hosts). A node's point goes through two floored
`MVMVA`s, the camera's and its own. A billboard adds whole half-extents to a
floored centre (`FUN_800195A8`, `0x800195C8..0x8001961C`). The backdrop's turn is
three `MVMVA`s over the composed matrix (`FUN_8004629C`), so its floors are not
those of a camera times a turn. Grade `disassembly` + `capture` (the packets).

The battle has no whole-register camera (`frame_gte_camera` is the field's), so a
placed corner handed back in world space reaches the divide through the vertex
stage's float read (`gte_eye_point`): the camera's `f32` rows floored to q3.12,
which read the placement's eye point one to three units off it (mostly low in `Y`
and `Z` under a cast camera). The probe `LEGAIA_DIAG_FX_EYE=1` (native window)
hands the stage the eye points themselves: each corner the whole `MAC1..3`
`ActorGtePlace::place_node_eye` / `billboard_eye` computes, drawn under the
camera's projection alone (`ActorGtePlace::eye_projection`,
`FxPlacement::apply_eye`), whose rows the stage reads back as the identity. The
placement's camera words are retail's (the matrix and translation the scratchpad
saves at `0x1F8003C8` in `battle_retona_viguro_lv2_thunder_break_mid_cast`), and
the projector law reproduces every corner of a recorded ribbon run
(`FUN_801E1D98`'s `FUN_800195A8` calls). Even so the probe is off by default:

- Death Game's face cards (PROT 0957's stager parts) take it: their outer edges
  stand on retail's columns and their texel rows on retail's lines
  (`taiku_puera_death_game` strict `.9643` to `.9943`, its card frames `.84` to
  `.999`).
- Nearly everything else loses: every Seru film (29 of 29, net `-.29`), 190 of
  581 battle stills (net `-.76`; the camera-relative nodes of
  `battle_kor_shade_fatal_decision_mid_cast` `.984` to `.734`, the summon rays of
  `freed_summon_mid_cast` `.9999` to `.989`). Parts alone still lose the summon
  rays.

So for most battle effects the float read lands nearer retail's packets than the
placement's own eye points: the node chain `ActorGtePlace::node` ports
(`FUN_8001ADA4`) is not yet the one those draws take, and its floors are open. Grade
`capture` (the films and stills above).

The field and the overworld place their effect parts and draw-kind-4 nodes the
same way, through the frame's field camera (`ActorGtePlace::new`, both hosts'
`exact_actor_place`): the render dispatcher `FUN_8001ADA4` is one routine for
every mode. A node's `f32` matrix carries its render scale and turn, which no
whole register reads, so its draw kept the host's projection, and a corner on a
whole pixel could land on either side of it. The Genesis Tree's burst fans and
walls (`vozz_tree_burst`, `vozz_tree_grown`) all meet at a hub retail draws on
column `159` and the `f32` matrix put on `160`; every additive fan's gradient
then read a step off across part of its span, a sparse speckle over the whole
frame (`vozz_tree_burst` exact `.864` to `.995`).

A body's tint reads its view depth off the same floored chain
(`projection::battle_view_depth`). The depth over sixteen sets the cue weight and,
at `0x180`, whether the body takes the flat prim bank, so one unit redraws a whole
body. The weight reaches the GTE with its low bit raised for any colour word with a
mode byte (`0x800433C0..0x800433CC`, `battle_body_blend::draw_word_ir0`): a ghost at
weight `0x1000` is cued by `0x1001`, and a `0x20` ghost's packets carry `0x1F`.

The clean picture takes none of this.

### The field sorts by each primitive's link

In PSX mode the field pass draws each primitive at the depth of its ordering-table
link rather than per pixel (`Renderer::set_field_prim_order`, `prim_mean_depth` on
the vertex stage), wherever the ground keeps retail's buckets: a frame whose ground
takes the dropped floor depth-tests its meshes per pixel instead
([renderer](renderer/field-ground.md#off-retails-vantage-the-floor-is-depth-tested-a-few-units-lower)).
Retail has no depth buffer, and three rules set the link:

- A primitive links at the mean `SZ` of its corners (`mfc2 s2, OTZ` / `andi s2,
  s2, 0xFFFC` / `addu s2, s2, t0` in `FUN_80043B58`), a corner behind the eye
  counting as `0`.
- A primitive of a draw whose colour word carries `0x10000000` links at its
  farthest corner, the banks' max of `SZ0..SZ3` (`FUN_80045194` at
  `0x800452AC..0x800452F8`). The word comes from an object record's flag `0x800`
  ([renderer](renderer/field-ground.md#a-decoration-cell-with-record-flag-0x800-sorts-at-its-farthest-corner)),
  on a decoration cell and on a placed object alike (`FUN_8003A55C` at `0x8003A754`).
- An actor whose `+0x10` carries a bit of `0x80800000` draws with the table base
  `0x28` lower, ten buckets nearer (`FUN_8001ADA4` at `0x8001B204..0x8001B21C`,
  `FUN_8001B964` the same). A prologue's `31 1F` raises the high bit on a placed
  object or a seated prop, and the floor sampler raises `0x800000` on the player
  each step over a cell without bit `0x1000` (`FUN_80019278` at
  `0x80019314..0x80019328`).

The hosts pass the last two per draw (natively `Renderer::set_draw_order`,
`DRAW_ORDER_FAR_CORNER` / `DRAW_ORDER_NEAR_BUCKETS`; on the play page the placement's
`meanDepth` word, from `field_terrain_draw_order` and `field_placement_draw_order`). A ground cell keeps the bucket
its own emitter gives it (the far bucket, or two behind its farthest corner), so
its vertices never take the primitive's rule.

A drop-shadow cell takes the one depth of its own link in that frame, its mean `SZ`
plus the `0xA0 / 4` bias and less the ten buckets of a near actor (`FUN_8001C394`),
not the per-corner scene depth a clean frame tests it with: against a floor's flat
primitive a per-corner depth loses to whichever row the primitive's mean stands in
front of, and on `bubu2_field_door_hop` the player's blob did not show at all.

The three rules hold against a state's table: on `koin1_field_route_walk` every
`0x7F84` quad of the floor sheet sits at the bucket of its farthest corner, and the
terrain's `0x7DC3` wall quads at their mean, ten buckets behind the sheet's rule.
The mean alone, with no record flags and no ground exception, hides floors and
cabinets. With them `concend_field_door_hop` reads `1.000` (`.942` per pixel), where
the sky's quads link among the far ridge's and cover them. `ropeway_field_route_walk`
reads `.990` (`.979`), and its Octam trees are that same ordering.

The overworld's actors and landmarks go through the same draw kernels as a town's
(`FUN_8001ADA4`, `FUN_80043390`), so the rules above hold there too, and PSX mode draws them
by link on the world map as well. A landmark or decoration record carrying `0x800`
sorts at its farthest corner: on `map03` the Conkram plaza's records carry it, and a
player standing there (a retail frame with him poked onto `(66, 103)`, footing `-96`)
paints over it, retail's draw order, where per-pixel depth buries all but his hair.
A landmark takes the ten nearer buckets from its own floor, as a town's placement does: the field
actor tick hands it to the floor sampler (`jal 0x80019278` at `0x8003BC98`), which raises
`0x800000` over a cell without bit `0x1000` (`World::landmark_near_buckets`). On
`map01_tree_revival_cutscene` the Genesis Tree's castle carries it (`+0x10 = 0x08808880`), and its
walls link ten buckets in front of the revival's additive cloud sheet behind them; without it the
sheet washed the castle's lower half (`.961` to `.966`). The ground cells
keep their own `(max SZ >> 5) + 14` bucket (`FUN_801F89B8`). The stage's `flags.w` lane
carries the curvature scale on the world map, so the draw-order word rides in `flags.z`
above the occlusion bit, and the near-bucket shift of `320` `SZ` is taken by that scale.

An NPC takes `0x800000` where a seat samples the floor under it: op `4C 51` calls
`FUN_80019278` on the seated actor (`jal` at `0x801E1938`, on the same `0x20200`
gate as its height write), and the sampler sets or clears the bit from the new
tile's cell (`World::seat_floor_sample_sort_bit`). That is how `dolk2` `P2[7]`
seats King Drake in his throne and draws him there: the seated pose's pelvis
stands inside the throne's back, and only the ten buckets put him in front of it.

A placement takes it from its own floor too. The field actor tick `FUN_8003BC08`
calls the sampler on every placement it does not cull and whose height it does not
hold (`jal` at `0x8003BC98` for the snap, `0x8003BCBC` for the glide), so a walking
NPC carries the bit of the cell it stands on, tick by tick
(`World::tick_field_npc_heights`): it draws ten buckets nearer while it crosses a
placed object's floor and drops back on a ground cell.

The dance hall is drawn by the same path (the decoration pass under game mode
`0x19`, its props through `FUN_80043390`), so PSX mode links it per primitive
too (`camera_frame::prim_link_order` takes `SceneMode::Dance`): the spotlight
beams link nearer than the stage sign behind them and draw over it, where
per-pixel depth cut them at the sign
([retail-compare](../tooling/retail-compare/divergence.md#the-dance-halls-top-band)). The
hall's records with flag `0x800` link at their farthest corner, as a field
cell's do: the hall bakes in two halves by the flag and draws the second with
`DRAW_ORDER_FAR_CORNER`, which keeps the dancers' drop shadows over the floor.
The play page links its one hall mesh the same way (`singlePrimLink`, with
the far-corner records as a run of their own).

Not modelled: a posed prop's record flag `0x800`, and on the field and in the dance
hall the order inside one bucket (retail's last-linked-first, which the battle and the
overworld draw: [one entry draws its last link first](#one-entry-draws-its-last-link-first)).

A clean frame keeps per-pixel depth with one exception, the near shift. A field
actor carrying the near-bucket bit - the player on a cell without `0x1000`, an NPC
a seat or a prologue gave it - tests each vertex's depth ten buckets nearer than it
stands (`DRAW_ORDER_NEAR_CLEAN`, staged as `flags.w = -16`; the page's `meanDepth`
word `7`). Those cells are the ones a placed object's mesh floors - a dais, a
ledge, a bridge - and the actor on them overlaps the mesh around it by design:
per-pixel depth alone buried King Drake in his throne and Vahn in the cliff behind
`rikuroa2`'s chest ledge, where retail's link paints both over it.

A shift moves the depth test, not the clip volume. Within ten buckets of the eye
the shifted key is nearer than the near plane, and on the window's reversed-Z
target a depth past `1` clips the vertex: under `edbylon`'s close shot the lead's
near-shifted hair would lose its crown on the window alone, where the page's log-of-`w`
depth never reaches the clip. Both test such a vertex at the near plane
(`keyed_clip_depth` in `prim_reject.rs`, for every order key the window writes into
clip `z`); a vertex nearer than the plane itself still clips.

### The battle sorts by each primitive's link

A battle has one ordering table too, and every mesh in it goes through the same
per-prim leaves. The bodies are drawn object by object by `FUN_80048A08`
(`jal 0x80043390` at `0x80048ED0`), the effect parts and draw-kind-4 nodes by
the render dispatcher `FUN_8001ADA4`, and the backdrop shell as a background
actor; each leaf links its primitive at the `AVSZ3` / `AVSZ4` mean of its corners
(`ZSF = 0x555 >> 2` / `0x400 >> 2` under the battle shift `2`, so a bucket is `16`
`SZ`). Nothing in the GPU tests depth, so a body and the additive ring around it
sort by link, not by pixel.

In PSX mode both hosts draw every battle mesh primitive at its corners' mean
`w`, the field's machinery: `camera_frame::prim_link_order` raises
`Renderer::set_field_prim_order` in battle as on the field, which stages
`flags.w = -1` on every draw (`prim_mean_depth` over `prim_c0..prim_c3` on the
vertex stage, the blend pass included, since it shares the vertex stage), and
the play page sets `meanDepth` on every battle placement (`primMeanW`). In the
battle units the port draws `SZ` is `w` itself.

| Class | Clean | PSX mode |
|---|---|---|
| Backdrop shell and spun slot | per pixel | corner mean |
| Ground grid | far bucket (`pin_to_far_bucket`, the page's `u_far_slice`) | far bucket |
| Party and monster bodies | per pixel | corner mean |
| After-image ghosts | per pixel, pushed past the body about the eye | corner mean twenty buckets deeper |
| Effect models, parts, draw-kind-4 nodes, ground shadows | per pixel | corner mean; farthest corner on a `0x10000000` word |
| Effect-pool billboards | per pixel | corner mean (the quad's centre) |
| Weapon-trail bands, move-FX streak, clip-tag ribbon | over the 3D frame in their own order | depth-tested at their own link |
| Cast-arm ribbons | depth-tested at their link | depth-tested at their link |
| Theeder fan and beam core, charge beam's near half | over the 3D frame in their own order | depth-tested at their fixed entry (`ot + 0x1000`, `ot + 8`) |
| Theeder prongs, charge beam's far half | over the 3D frame in their own order | depth-tested at their two ends' average entry |
| Battle fades past the text's bucket | over the 3D frame | sorted and depth-tested at their layer's entry |
| Cross Beam's beam bodies | over the 3D frame | sorted and depth-tested at entry `0x400` |
| Other screen primitives (value readout, HUD) | over the 3D frame in their own order | unchanged |

A fixed entry is a depth too: entry `n` holds the leaves whose mean `SZ` is
`16n..16n+15`, so `engine-screens::battle_fx::battle_link_depth` tests a packet
linked there at `w = 16n` (`theeder_prims_by_link`). PROT 0904's retract fan is
the case that needs it: retail links its pairs at entry `0x400`, ahead of the
summon creature's panels (`0x23C..=0x2B5`) and the backdrop shell's near panels
(down to `0x26`), so neither framebuffer of the rising frame shows any of its
additive blue, where a fan composited over the frame paints it across them.

A fade's layer is an entry as well: `FUN_80024EE4` links its quad at `ot + 4 * layer`.
Cross Beam's subtractive wash links at `128` and its rings and beams at `64` and `63`,
so the beams draw over it untouched (`screen_layers::link_battle_fade`). The fade also
links a draw mode with the dither bit down (`0xE100004E` on that frame), so retail draws
everything nearer undithered, and the beam builder's own packets at `0x400` and `2` do the
same through arm 3: the port cuts the frame's dither there
([shading](shading.md#a-battle-frame-can-lose-its-dither), `World::battle_dither_cut`).

A streak ribbon links where its call projected it, not where the drawn camera
puts its anchor. `FUN_801E1D98` links every segment at the entry its anchor's
billboard projection `FUN_800195A8` returned (`jal 0x8003D2C4` at `0x801E20D8` /
`0x801E2278`), through the GTE view the calling pass held. A module arm calls it
ahead of its exit's camera cut, so the pass that cuts to a new framing links its
ribbons at the old one's depth. Ozma's (`0xA0`) arm-7 exit is the case: a
`--ribbon-trace` recording projects that pass's eight calls through arm 7's view
(TR `(0, 4936, 3092)`), and the table the first arm-8 frame draws holds those
ribbons at entries `342..=570`, behind the close-up's shell (`174..=455`), so no
bolt shows on it. The port keeps each built ribbon's link depth beside its packets
(`BattleState::cast_ribbon_links`, `flight_ribbon_links`, the view depth through the
dealing view) and both hosts test the packets there.

A part or node whose colour word carries `0x10000000` links at its farthest corner,
the field's rule for a record flag `0x800`. The dispatcher stages the word's top
byte at `0x1F800043` (`0x800433D8`) and forces a cued bank for any non-zero mode
byte (`ori a2,a2,1` at `0x800433CC`), and every cued leaf tests the byte's `0x10`
except bank 3's split quad leaf `FUN_80045BB4`, whose sixteen `GT3`s link on their
own means (`ColourWord::links_at_far_corner`). The hosts draw such a draw with
`DRAW_ORDER_FAR_CORNER`; the page bakes those parts and nodes into a stream of
their own (`play_battle_fx_far_*`, drawn with `meanDepth` `2`). Inferno's (`0x9E`)
tunnel wall is one: word `0x58000000`, `32` quads `2838` units out whose near
corners reach past the camera. By mean they sort in front of the flame sheet
inside them; the retail table holds the wall in buckets `828..938` and the
flames in `397..584`.

<a id="one-entry-draws-its-last-link-first"></a>

**One entry draws its last link first.** Retail's `addPrim` prepends, so of two packets
linked at one entry the later-linked draws first, whatever their blend, and the first
linked paints over it. A battle frame draws that order (`Renderer::set_link_entries`,
`camera_frame::prim_link_entries`; the page's `setLinkEntries`):

- Each primitive keys at its integer entry, the leaf's own arithmetic over integer `SZ`
  (`prim_near_reject::ot_entry`: `OTZ & 0xFFFC` as a word index, or the farthest corner's
  `SZ >> shift`), not at its continuous mean.
- Inside the entry it steps back by its place in the frame's link order, so the first
  linked stands nearest. The place is the number of primitives linked ahead of its draw,
  carried above the `DRAW_ORDER_*` bits of the draw's order word, plus the primitive's
  ordinal in its mesh, the fraction of the corner record's count lane
  (`prim_ref_count_lane`).
- The opaque pass writes that depth and the blend pass tests it, so a semi-transparent
  primitive linked after an opaque one of the same entry loses to it. The blend list keys
  on the same entry and place (`psx_blend::push_linked_draw_prims`).
- Draws link in retail's class order (`camera_frame::BattleLinkClass`): each body and its
  ground shadow, the backdrop shell, then the effect nodes and billboards. A packet's
  address in the frame's arena is its link order, and the captured tables read so.

The overworld draws that order too (`camera_frame::prim_link_entries` takes
`SceneMode::WorldMap`). Its PROT 0901 leaves link as the field's do (`AVSZ3` /
`AVSZ4`, `mfc2 OTZ` / `andi 0xFFFC` onto the table base, `0x801F7704..0x801F77FC`),
at shift `3` (`0x1F8003A4` in `keikoku_chest_preload`), on the walk camera's `SZ` or a
scripted shot's sixth (`camera_frame::prim_link_scale`), with no near reject armed.
`FUN_80016444` hands the actor lists to the draw walk before the decoration sweep: the
lead's list `0x8007C34C` first, the landmarks' `0x8007C354` after, and only then
`FUN_8001D058` (`0x80016784`), which runs `FUN_801F69D8`'s cell loop - rows outer,
columns inner, both ascending - and the ground emitter last
(`camera_frame::OverworldLinkClass`, `overworld_link_rank`). Two leaf quads of a tree
whose means differ by less than an entry share one, and the one linked first paints
over; keyed by their exact means, the order of such a pair was the hosts' float
rounding, and the window and the page drew it differently toward the horizon. The
order word and the link base ride above `flags.z`'s occlusion bit on the native host,
where the curve holds `flags.w`; the page takes them in `u_prim_mean_depth` and each
placement's `linkClass` (`field_placement_link_ranks`).

Doomsday's arm `0x0A` (PROT 0965) is the clearest case: its blue planet is an opaque disc
(word `0x48000000`, radius `320`) and an additive disc around it (word `0xC9000000`,
radius `384`) on one node point. A retail table of the arm links all `64` of their packets
at entry `692`, the additive ones first in the walk, so the opaque disc covers the
additive one's centre and only the rim glows. Sorted with every semi-transparent primitive
after the opaque ones, the planet reads bright blue
(`cort_evolved_card_pre_doomsday__B6` arm `0x0A` `.906` against `1.000`, arm `0x0B` `.957`
against `1.000`). On the battle stills the order raises fourteen, the most on a backdrop
trunk and a creature's shadow (`battle_vozz_mushrin_strike` `.992` to `1.000`,
`battle_rikuroa2_golem_strike` `.996` to `1.000`), and drops two
(`battle_vozz_viguro_thunder_break_mid_cast` `1.000` to `.998`,
`battle_jou_cort_181_strike` `.989` to `.988`). Grade `disassembly` (the leaves) +
`capture` (the table). On such a frame the page draws the ground shadows from a stream of their own
(`play_battle_fx_shadow_*`), linked with the bodies; on any other they ride its effect
stream. The host pair's `cast_doomsday` scene films the cast on both.

The mean is the primitive's, not the triangle's: retail links a quad at the `AVSZ4`
mean of its four corners with each `SZ` saturated at `0` (`RTPT` and `RTPS` at
`0x80043CC4` / `0x80043D28`, `AVSZ4` at `0x80043D58`, `OTZ & 0xFFFC` at
`0x80043D64..0x80043D78` in `FUN_80043C6C`), so a split quad's two triangles share
one key. `SemiPrim::depth_key` keys each triangle on the corners of the primitive the
shared `prim_corner_plan` puts it in (a quad's four, a lone triangle's three), each
corner's `w` floored at `0` before the mean; the play page keys its own the same way
off the plan it binds (`semiPrimKey`). On most quads a triangle's centroid and the
quad's mean agree to a bucket; on a degenerate fan quad they do not. Mystic Shield's arm-2 pit
(`chitei2_cort_pre_mystic_shield`, a retail table of the arm rasterised with
`ot-raster.py`) is two fans of `GT4`s (code `0x3E`, CLUT `0x7F84`, subtractive)
whose first and third corners are the fan's centre, under `96` additive smoke
sprites (`0x2E`, CLUT `0x76C0`, buckets `84..186`). A near fan quad reaches past the
screen's foot and links at bucket `135`, behind half the smoke; its one real
triangle weights the near rim `2/3` where the mean weights it `1/2`, so the port
sorts it in front of the smoke and the frame shows the pit's dark wedges over it.
Keyed on the quad's mean, the pit sorts behind the near smoke as retail's table
draws it: `chitei2_cort_pre_mystic_shield` reads `.9889` against `.9830` on both film
seats. Across the retail-compare stills six rise (`conc3_ceremony_mist_pillar` `.988`
to `.992`, `battle_tunnelb_nova_scythe_wind_mid_cast` `.994` to `.996`,
`chitei2_cort_pre_guilty_cross` and `chitei2_cort_pre_mystic_circle` to `1.000`) and one
falls, `credits_eddoman_fullscreen_pcsx` `.9955` to `.9946`; no film of the seru, enemy
or arts sets falls more than `.0002`. Grade `disassembly` (the leaf) + `capture` (the table).

The retail table of Dohati's Chaos Breath, arm 1, shows the class
(`ot-raster.py` on a RAM image of the recording): the rings' additive `GT4`s
(code `0x3E`, CLUT `0x7F84`) sit in buckets `50..64` with corners from the top
of the screen to below its bottom, and the body's packets (CLUTs
`0x7900..0x7905`) in `113..308`, so the ring paints over the belly. Per pixel the
belly stands in front of the ring wherever it reaches past the ring's radius.

Worked on Sol Tower's shell: `battle_kor_dead_bone_strike` `.969` to `.993`,
`battle_korb2_kemaro_strike` `.971` to `.990`, `battle_kor_spoon_strike` `.966`
to `.984`.

Two primitives at exactly one mean depth, such as Genocidal Cannon's four
overlapping octagon nodes over one side-band page, keep the first one drawn:
the opaque pass tests depth strictly on both hosts (`Greater` on the window's
reversed-Z buffer, `LESS` on the page), and each blend pass keeps the equal
test. The page bakes those nodes into one stream in the window's draw order,
so the tie lands on the same node on both
([host drift](../tooling/host-drift/host-pair-findings.md#what-it-has-found)).

A backdrop wall authored once a side, two faces over one outline with opposite windings, ties the same way, and the mirrored copy draws both. Its colour word `0x48000000` lowers the dispatcher's winding mask to `0x7FFFFFFF` (`0x80043520..0x80043540`), which every leaf's two-half `NCLIP` test then cannot fail (`0x80044E68..0x80044EAC` in `FUN_80044DC8`), so both faces reach one bucket and the one linked first paints last, whichever way it winds (a bucket draws its newest link first).
`backdrop_shell_mesh` carries that copy once per winding and draws it under the cull, so each face's surviving twin has to stand at its face's own place in the list: it runs each primitive's reversed twin directly after it (a quad's two triangles together, the pairing its corners are read from), and the face first in the TMD keeps the tie. With the reversed run appended whole, a face that winds away in the forward run reached the frame after every forward face and lost; on `garmel`'s stage the wall band (`POLY_GT4`, CLUT `0x7643`) then drew its lit face (top colour `87` or `127`) over the `47` face retail's table draws last (`battle_garmel_party_vahn_tornado_flame_open` `.993` to `.997`, `battle_garmel_party_gala_flying_knee_mid` `.989` to `.994`). Grade `disassembly` + `capture`.

An arts after-image ghost links twenty buckets behind its own corners. The ghost
walk draws each ghost through the body draw `FUN_80048A08` on a node whose `+0x10`
carries `0x800000`, and that arm adds `0x50` bytes to the table base before the
leaves link (`0x80048E60..0x80048E80`) and takes them off after
(`0x80048FEC..0x8004900C`): twenty slots, `320` `SZ` in battle. So the live body
covers its ghost wherever the two overlap, and a ghost trailing a caster covers
what stands more than twenty slots behind it and no nearer. In PSX mode both hosts
draw a ghost at its own pose with `DRAW_ORDER_FAR_BUCKETS` (the page's `meanDepth`
`9`), and the window keys its semi prims twenty slots deeper too
(`prim_near_reject::ot_buckets_view_depth`). The clean frame keeps the stand-in,
each ghost scaled about the eye until it stands past its body, which a depth
buffer needs and a link does not. On the battle stills the link rises fifteen and
drops none: `battle_jou_nighto_v3_eye_beam_mid_cast` `.976` to `.994`,
`battle_deene_ironman_jagged_earth_mid_cast` `.986` to `.996`,
`battle_vahn_tri_somersault_super` `.971` to `.977`.

The battle's screen-space packets link among the scene's. `FUN_800485BC` links
each weapon-trail band at its four corners' projector depths averaged
(`0x80048950..0x80048980`; an entry is `(SZ >> 2) >> 2`, sixteen `SZ`: the
projector `FUN_800195A8` shifts by the table's shift byte `0x1F8003A4`, `srlv` at
`0x80019694`, which the port's trail placement had left at `0`), and
`FUN_801E1AB0` / `FUN_801E1D98` link the move-FX afterimage and each ribbon packet
at the projector's return for their anchor: the launch point (lifted `+0x120` for
the single afterimage) or the clip-tag ribbon's target seat. In PSX mode both hosts
draw those packets depth-tested at that depth (`battle_fx_prims_by_link`, the
screen-prim pass's per-corner depth): the band takes its entry's middle, the
streak and ribbon the anchor's own depth, so a body linked nearer covers them and
they cover what is linked behind. They still draw after the scene's semi-transparent
primitives, so among those they keep the overlay's order. The clean frame
composites them over the 3D frame.

Not modelled: a screen
packet's order among the scene's semi-transparent primitives. Clean rendering keeps
per-pixel depth: a mean pops as the camera turns, which the retail frame shows
and the clean frame need not.

#### The far bucket under the cast wash

The table holds `4096` words and `SZ` saturates at `0xFFFF`, so a quad whose four
corners stand past that depth links in the last word: `AVSZ4` under `ZSF4 = 0x400 >> 2`
is the sum over `16`, `0x3FFF`, and `& 0xFFFC` gives `ot + 0x3FFC`. No triangle reaches
it (`ZSF3 = 0x555 >> 2`). The GPU walks that bucket first, last-linked first. While a
cast module holds its band wash, the dispatchers' tail links the wash's opaque `G4`s
there before the actor walk draws the scene (`FUN_801F2410`,
[`cast_colour_wash`](../../crates/render-kernels/src/cast_colour_wash.rs)), so every scene
quad linked there later is painted first and covered: nothing of it shows. The hosts
draw the wash as a far-plane screen layer, under everything, so the same quad would
draw over it at its own depth. The shared effect-draw list drops such quads from a
draw-kind-4 node's mesh while the band wash covers the far bucket
(`effect_draws::drop_far_bucket_quads`, `World::cast_wash_covers_far_bucket`), in clean
and PSX mode alike, since retail shows none of it either way. Kemaro's arm-17 discs
are the case ([cast module](cast-module/notes-summon-creatures.md)): a retail
table of arm `0x12` rasterised with and without their `32` packets is the same picture.

Not modelled: a mesh part's quads in that bucket (no shipped part is known to reach
it), and the scanline modes' links, which no capture has read.

## Enhanced lighting (enhancement, NOT retail)

`Renderer::set_dynamic_lighting(true)` shades the VRAM-mesh and colour-mesh
passes under a staged `LightingMood` (`set_lighting_mood`), adds the staged
point lights (`set_scene_lights`), draws emissive-tagged prims (TSB / blend
bit 13) at the mood's emissive gain, and composites the staged glow sprites
(`set_glow_sprites` - additive halos + light shafts, the `glow_pipeline`).
**Off by default in the renderer, and off IS retail**: the field path has no
runtime light source (see `psx_light` above), so the WGSL helper
(`dyn_light`) early-returns the input colour when the uniform enable is zero
and the disabled path is pixel-identical to the faithful render.
`play-window` turns it on from the persisted `enhanced_lighting` option
(`I` toggles, `F8` cycles the time of day, `--no-dynamic-lighting` forces
it off).

The derivation - which prims glow, the light list, the moods, the glow
geometry, and the CPU mirror of the shading law - lives in the shared
`legaia_render_kernels::scene_lighting` kernel, so the browser play page lights from the same values.
This crate keeps the WGSL twin (`dyn_light` / `scene_point_gain` in
`shaders.rs`, held to the mirror by the `dyn_light` module's tests) and the
part only wgpu has: `scene_lights::light_view_proj` and the per-light PCF
shadow pass (`set_dyn_shadows`, default on; `--no-dyn-shadows` / the `Y`
key). The full model is on
[renderer.md](renderer/enhanced-lighting.md).

## Camera-occlusion fade (enhancement, NOT retail)

`Renderer::set_occlusion_fade(true)` plus a per-frame
`Renderer::set_occlusion_focus(clip_pos, feet_clip, strength, proj_scale_y)`
dissolve scene fragments that sit between the camera and the player to a
4x4-Bayer screen-door, so the character reads through walls / roofs. **Off
by default in the renderer, and off IS retail** - the disabled path is pixel-identical
(the WGSL `occl_keep` returns 1.0, which no Bayer threshold reaches).
`strength` is the host's eased output of the **visibility gate**
(`engine-scene::field_occlusion`): a 5-point eye-to-player ray-cast against
the static scene that arms the fade only when the character is completely
hidden - a partially visible character never fades. Only draws the frame
draws count: the occluder set is built once per scene from every static
draw, and the gate asks the shared `field_view_window::OccluderGate` for
each range (the terrain crop; for a placed object the tests its own draw
loop makes - not parked at the hide box, live on the windowed static-object
list, through the actor cull at its base position), so a wall the frame does
not draw cannot open a hole over the player. The gate's ray-cast is one-sided (a culled back face, such as a sky panel
seen from outside, hides nothing), and when it arms it also names the draws
on the eye-to-body segments (`FieldOccluders::occluding_draws_where`). A
fragment then fades only when its draw is environment geometry the gate
named (the `set_occlusion_env_draws` watermark exempts the player / NPC
draws, `set_occlusion_fade_draws` stages the rest of the environment solid;
both through the `flags[2]` word `occlusion_fade::OCCL_WORD_*`), it is
nearer the camera than the player by more than a small
depth margin (16 units - hugging occluders still open, actors are
protected by the watermark instead), and it lies inside a screen-space
circle around the player's projected centre and above the line through the
projected feet (`feet_clip`, `occlusion_fade::lift_factor` - the ground in
front of the character and the foot of a wall never dissolve); the keep probability
feathers from 1.0 at the rim to 0.25 at the centre, then blends toward
identity by the strength. Implemented as a fragment `discard` in the
opaque + semi-blend scene entries - no extra pipelines, depth writes
intact. The focus rides in the per-frame group-2 scene uniform;
single-mesh pipelines compile a `return 1.0` stub, like
`scene_point_gain`. Tunables + the CPU lockstep mirror live in the
`occlusion_fade` module. In `play-window` this is ON by default
(`--no-occlusion-fade`, or the `F4` key at runtime - a function key precisely
because it must not collide with a pad-bindable letter), and the feature is
deliberately per-fragment + per-triangle - the site's abandoned per-body
occluder cull is the failure mode it avoids (see
`docs/subsystems/renderer.md`). The browser play page ships the GLSL twin
(`occl_keep`/`occl_bayer` in `site/js/webgl-shaders.js`, constants
mirrored there - keep them in lockstep with this module).

`Renderer::set_texture_window(mask_x, mask_y, off_x, off_y)` maps to
GP0(0xE2) "Texture Window setting" - four 5-bit values in 8-pixel steps
that clamp / wrap texture-coordinate sampling to a smaller window inside
the texture page. Default all-zero is a no-op. The fragment shader
applies the per-pixel
`coord = (coord & ~(mask*8)) | ((offset & mask)*8)` transformation
before texture-page lookup. Retail Legaia leaves the register at zero
almost everywhere; the API is wired primarily so future runtime
LoadImage / DMA-to-VRAM trace work can replay the register state
faithfully.

Toggle is global - apply once per frame before submitting draws.

The [`afterimage`](../../crates/render-kernels/src/afterimage.rs) module (wgpu-free, in `legaia-render-kernels`) ports the battle move-FX
streak draw (`FUN_801e1ab0`): `build_afterimage_quad` assembles one
jittered, semi-transparent textured quad (`POLY_FT4`) from four projected
screen corners + the move's trail-texture id, reproducing the per-corner
`rand` wobble, the random brightness band that picks a texture sub-column,
and the exact UV / CLUT / texpage layout. It takes an injected rng (the
retail source is the BIOS `rand`) so the construction is pure and
unit-tested. `screen_overlay::
afterimage_screen_quad` lifts it into a `ScreenPrim` that the
[`screen_overlay`](../../crates/engine-render/src/screen_overlay.rs) pass links into the screen-space
ordering table and the wgpu renderer draws via `RenderTarget::ScreenOverlay`.

## Volumetric ground fog (enhancement, NOT retail)

`Renderer::set_fog_volume` stages one frame's mist bank
(`render-kernels::fog_volume`, simulated by the `World`); `None` draws
nothing and, if the pass was never built, costs nothing. The pass
(`renderer/fog_volume.rs`) draws twelve instanced horizontal sheets over a
48 x 48 quad mesh between the two halves of the scene pass, depth-tested
against the scene and reading its depth for a soft intersection. The browser
play page draws the same frame through `site/js/webgl-fog-volume.js`, a GLSL
transcription. The simulation, the scene styles and the shading recipe are
on [renderer.md](renderer/ground-fog.md).

**Ground field.** Each field scene's `FogGround`
(`engine-scene::fog_ground::source_for_scene`, captured at scene load by both
hosts over their static draw lists, and built the first time the raised toggle
ticks the bank) puts the sheet mesh on the drawn
floor and stops it over open air, so a tower top such as `teien` carries
no flat bank across the sky around it. Past a rim the mesh keeps
going as a near-vertical spill curtain hugging the wall face, carrying a
third of the bank (`SPILL_SHARE`), then, further out and far below the rim,
as a faint distant haze layer (a negative mesh weight) that lies only where
nothing drawn stands above it.

The field is built from what is on screen, not from what the data holds
(`fog_ground::FogSurfaces`): the placed objects a script hid or scaled to
nothing are left out and the rest are taken at their render scale, as the
hosts draw them; a prim whose texels are almost all the transparent word
(`SURFACE_MIN_OPACITY`) is not a surface; and a semi-transparent prim is
floor only where it lies level (a pond, not a mist veil hung across a
corridor) and is never a wall the spill drapes over. The bank's movers
follow the same rule: a field channel that draws nothing (render scale
`0`, the off-map hide box, a flag word that opts out of the drop shadow)
does not part it. The field also
reaches the shader as an RGBA8 texture at binding 3, visible to both stages
(coverage, spill, flow; at most 256 x 256 texels of 64 world units, uploaded
only when its generation changes): it fades the bank across the floor's edge
at fragment resolution, and breaks the spill into slow, falling tendrils
with gaps - a pour mask along the rim, eroded tendrils, puffs - spread
outward as a slab, with the constants in the frame header
(`FOG_SPILL_CONSTANTS`, `FOG_HAZE_CONSTANTS`). A frame without a field binds
one full-coverage texel, which is the bank as it was before. The recipe is
on [renderer.md](renderer/ground-fog.md).

**Battle profile.** `fog_volume::BATTLE_FOG` sets a battle's bank to a third
of the field opacity and an ankle-high depth, so the stage floor stays
readable; a field-to-battle switch eases it in from zero instead of popping.

**Cost.** The field is CPU work at scene load only: one rasterisation of
the static triangles plus two nearest-site sweeps over at most 65,536
cells. Per frame the pass adds one texture sample per sheet fragment and
per vertex (four more on spill vertices and fragments), a handful of noise
evaluations on spill and haze fragments, and nothing on the CPU.

## Bloom (enhancement, NOT retail)

`Renderer::set_bloom(true)` makes the bright parts of the 3D frame - lamp
halos, emissive props, lit windows, sunlit sky - bleed a soft glow into
their surroundings. **Off by default, and off IS the frame without it**: none
of the passes below run and the scene is the single pass it always was.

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

The response comes from `legaia_render_kernels::bloom::BloomParams`, keyed on
enhanced lighting's mood: the darker the mood the lower the threshold and the
stronger the glow (`for_glow` over `LightingMood::glow`), so at night the
lamps, halos and the Genesis Tree carry it while daylight takes only a faint
lift on its brightest surfaces; with enhanced lighting off the daylight
response applies. The renderer derives it from its own staged mood.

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

## Temporal anti-aliasing and upscaling (enhancement, NOT retail)

`Renderer::set_temporal_aa(TemporalAa::Taa)` accumulates the 3D half of the
frame over time: each frame is drawn with its projection nudged by a
different sub-pixel offset, and a resolve blends it into a history
reprojected through the camera, so edges, fences, railings and foliage stop
crawling. **Off by default, and off IS the frame without it**: no jitter is
staged (the clip matrices are not even multiplied by an identity), no target
or pass is built, and the frame is the one it always was. PSX mode never
runs it - its vertex snap and dither are retail's own picture - and neither
does any frame that is not a `RenderTarget::Scene`. `play-window` and the
play page take it from the persisted `temporal_aa` option (`Insert` cycles
off / TAA / DLSS, `--temporal-aa`, the launcher's and the `F12` panel's
*Temporal AA* row, the page's selector); `--retail` and *No enhancements* pin
it off, and a scripted capture draws without it unless the flag names it.

**Where it sits.** The 3D draws, the SSAO apply, the blend pass, the glow
sprites, the volumetric fog and the bloom composite all land on an offscreen
target; the resolve then writes the spatial chain's input (or, with the chain
off, the presented target), and every
screen-space layer (the attached-light pools, sprites, text, the composited
ordering-table tail) draws after it, so the HUD never ghosts. A later
spatial pass takes the resolved colour as it stands.

**Internal resolution (TAAU).** The frame target is still the one the
resolution machinery picks (`RenderScale`, the native target): the temporal
pass never changes what the HUD or the window draw at. The upscale quality
(`OptionsState::temporal_aa_quality`, `--temporal-aa-quality`) draws the 3D
half in an *internal rect*, the shown scene rect scaled about the target's
origin by `UpscaleQuality::ratio` (DLSS's ladder: 1, 1/1.5, 1/1.72, 1/2,
1/3), inside the same target-sized colour, depth and G-buffer textures; the
pixel-space terms the scene shaders derive from the target size (the
screen-centred pool, the occlusion-fade focus) scale with it. At Native the
internal rect is the shown one and the pass is plain TAA.

**De-jittered texture sampling.** The textures are point-sampled, carry no
mips and are magnified several times over, so a jitter that moved which
texel each pixel reads would have the history converge on a box-filtered
texture: hard texel detail averaged away, the frame visibly softer than with
no anti-aliasing. The textured scene entries (`fs_main`, the blend pass, the
SSAO pre-pass) therefore take their texel at the *unjittered* pixel
(`taa_dejittered` in `shaders/vram_mesh.rs`): the jitter `j` (pixels, `+y`
down, staged in the per-frame scene-lights block as `taa_jitter`) moved the
geometry by `j`, so the attributes the unjittered frame has at a pixel are
the jittered frame's at `p + j`, and the UV and the corner weights the texel
rule and the texture filters bound the primitive by both step to
`v + dpdx(v) * j.x + dpdy(v) * j.y` before any page or window wrapping and
before the filter. A pixel then reads the same texel every frame while the
coverage - the geometry's edges - still moves with the jitter and is
anti-aliased. With the temporal pass off the word is zero and the entries
take the fragment untouched; the single-mesh pipelines, never jittered,
carry a zero stub. The page's twin is the `u_taa_jitter` uniform in
`site/js/webgl-shaders.js` (its `dFdy` runs a row up, so the row term
flips), and `texture_filter_parity` holds both hosts' `taa_unjittered` to
the unjittered triangle's attributes.

**The passes** (`renderer/temporal_aa.rs`):

1. **prep** - at the internal size: the colour copied out of the internal
   rect, the motion vectors, and an inverted depth an upscaler can take;
2. **resolve** - at the shown rect: the current frame's colour - at Native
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

**Motion vectors are the camera's.** The SSAO pre-pass G-buffer's `w` (linear
view depth; run alone when SSAO itself is off) and the unjittered pixel give
the world point through the current camera with its `z` row replaced
(`legaia_render_kernels::temporal_aa::reproject_basis`): the draw-order depth
tricks move clip `z` and never `w`, so the hardware depth would misplace the
field ground. The previous camera puts the point where it stood. A moving
actor's own motion is not in the vectors - per-draw previous transforms would
need a velocity attachment on every scene pipeline - so its pixels lean on
the neighbourhood clip: a faint softening on a fast-moving body, not a
trail. Semi-transparent prims take the motion of what is behind them. The
camera is the one the hosts stage for SSAO (`set_ssao_camera`); a minigame
venue stages none, and its frames resolve with zero motion.

**The history is dropped** (the resolve takes the current gather alone) on a
camera cut (`camera_cut`: the view axis turned past 25 degrees or the zoom
changed past 15 percent), a changed target, rect, ratio or backend, a frame
that ran no temporal pass, a changed scene (`set_temporal_scene`, which the
hosts key on the mode and the scene name), and `reset_temporal_history`. The
bookkeeping is `TemporalTracker`, shared with the page.

**Upscaler backends.** `Dlss` hands the prep pass's outputs (colour, inverted
depth, motion, jitter, reset, render and output size) to a `TemporalUpscaler`
in place of the resolve, and blits its output onto the shown rect. The trait
is the seam a backend plugs into, so the TAA plumbing never names a vendor
type; where no backend is built in or it fails to come up, `Dlss` resolves
with TAA and the settings rows say why
(`legaia_engine_render::dlss_unavailable_reason`).

The one backend today is NVIDIA DLSS Super Resolution (`renderer/dlss.rs`,
the default-off `dlss` feature over `dlss_wgpu`). On a `dlss` build the window
opens its device through `dlss_wgpu` (a Vulkan instance and device carrying
NGX's extensions, on an NVIDIA adapter) and starts NGX, falling back to the
ordinary device when a step fails. The feature is created with
`LowResolutionMotionVectors | InvertedDepth`; the motion is scaled from
render-rect UV to render pixels, the render size is the engine's ladder held
inside the range NGX accepts for the mode (Native maps to DLAA), and the
jitter goes over as the offset the projection moved the geometry by. NGX
keeps its own history; the renderer only blits its output onto the shown
rect. Building, the SDK and the runtime library:
[engine-shell README](../../crates/engine-shell/README.md#dlss-builds).

The browser play page draws the same law through `site/js/webgl-taa.js`, at
its canvas size (no upscale; DLSS is native-only): the scene pass jitters
its view-projection by the engine's packet (`play_taa_frame`), the SSAO
pre-pass fills the G-buffer (a G-buffer-only packet word when SSAO is off),
and after the fog and bloom the pass blits the frame, builds the motion,
resolves into a half-float history and copies it back. GL's rows run
bottom-up; the page's texel helpers flip them so the shared functions work
in top-down pixels, and the scene pass hands the textured fragment the
packet's jitter for its de-jittered texel. The `taa_parity` test evaluates
`taa_resolve` and `taa_motion` on both hosts through `shader_eval`, with the
page's mocks flipped, and the native motion against the kernel.

**Cost.** One prep pass and one resolve pass at the shown size (nine colour
and five motion texel loads, five bilinear history taps per pixel), plus the
SSAO pre-pass when SSAO is off; below Native the 3D half itself draws
`ratio^2` of the pixels.

## Spatial post-processing (enhancement, NOT retail)

`Renderer::set_post_fx` takes three knobs that filter the resolved 3D frame:
spatial anti-aliasing (`SpatialAa`: off, FXAA, SMAA), contrast-adaptive
sharpening (`0..=100` percent) and a colour-grade preset (`ColorGrade`: off,
vivid, warm, cool, CRT gamma). **Every knob off IS the frame without it**:
`post_fx_scene_target` stages nothing, no target is built and the scene is
the single pass it always was. A GPU test (`tests/post_fx_gpu.rs`) holds that
gate. Every knob also defaults off in the persisted options on both play hosts:
the point-sampled picture reads sharpest without anti-aliasing. PSX mode never runs the anti-aliasing
(`PostFx::under_psx`, as it never runs temporal AA), `--retail` and
`pin_retail` force all three off, and a scripted capture draws without
anti-aliasing unless `--spatial-aa` names a mode.

With any knob on, the scene half of a `RenderTarget::Scene` frame - the 3D
draws, the glow sprites, the volumetric fog, bloom's composite when bloom is
on and the temporal resolve when temporal AA is on - lands in the chain's
offscreen input, and `renderer/post_fx.rs` carries it onto the presented
target:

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

The browser play page draws the same passes through
`site/js/webgl-post-fx.js`, after bloom and before the screen-prim layer: it
blits the finished default framebuffer into a texture, as bloom does, and
takes the settings packet (`play_post_fx_params`) and the two lookup tables
(`play_smaa_area_tex`, `play_smaa_search_tex`) from the engine. The
`post_fx_parity` test evaluates all five fragment stages on both hosts
through `shader_eval` over every pixel of a synthetic frame, SMAA's second
and third passes over the edges and weights the native pass before them
produced, and requires them to agree. Under PSX mode the chain stands the
15-bit readout and the frame persistence down, as bloom does.

**Cost.** FXAA: one full-resolution pass of up to 33 taps on an edge pixel
and 5 elsewhere. SMAA: three full-resolution passes; the weight pass walks
up to 16 steps each way on edge pixels only. The closing pass: 5 taps. Each
adds one full-resolution copy target on the native host (two with both
anti-aliasing and a closing pass, plus SMAA's edge and weight targets); the
page adds one resolve blit.

## Display filter (enhancement, NOT retail)

`Renderer::set_display_filter` picks the last pass over the whole presented
frame - the 3D, the screen layers, the HUD and the text alike - which
magnifies the finished picture onto the window
(`legaia_engine_camera::display_filter::DisplayFilter`). **Off by default,
and off IS the present the renderer always had**: `display_filter::present_plan`
sends an unfiltered frame straight to the surface or through the native
target's nearest-neighbour blit, and no filter pipeline is built.

- **Sharp bilinear** holds each stage pixel's centre inside the pixel and
  blends to the neighbour over the last half window pixel either side, so a
  picture stretched to a non-integer scale neither shimmers nor shows blocks
  of uneven width. At a whole-step scale it is the nearest-neighbour magnify
  byte for byte (`display_filter_gpu`).
- **Scanlines** draws a beam across each line: a Gaussian per channel whose
  width follows the channel's brightness (`0.22` to `0.36` of a line), of unit
  area so a flat field keeps its brightness, summed with the neighbouring
  line's tail and worked in linear light (`2.2` gamma in and out). The beam
  is averaged over two points of each window pixel's height so a
  non-integer pixels-per-line count does not beat against the window rows.
- **CRT** is that beam at full strength plus a three-pixel aperture-grille
  mask (the two dimmed stripes' loss given back to the lit one), a barrel
  curvature of `1/32` across and `1/24` down at the corners, rounded corners
  with a one-pixel anti-aliased edge, a vignette and a mild glow from four
  taps a line and a half out. It is written for this port in the spirit of
  the public-domain `crt-lottes`; no shader source is transcribed.
- **LCD** draws the stage pixel grid as one-window-pixel dark gaps over the
  sharp-bilinear picture, the cells' light raised by the gaps' mean loss
  (`lcd_gain`) so the picture keeps its brightness.

### The line grid

Every filter keys to the display's 240 lines. A frame drawn at 240 lines (PSX
mode's native target, the *Native* render scale) is that grid, and the beam
reconstructs each line from its own texel row. A taller frame (the window's
own size, a `2x`..`4x` render scale) sits under a virtual 240-line grid:
each window pixel keeps its full-resolution colour and the beam profile
modulates it, so text and geometry keep their resolution. A 480-line grid
was the other choice; it reads as a fine texture, not a television's lines,
and falls to 2.25 window pixels a line at 1080 lines, where a beam moirés.
The columns the mask and the LCD grid use are the lines at the frame's
aspect (`320` at 4:3, `427` at 16:9).

On a small picture the structure fades rather than aliases: the beam is at
full strength from `2.75` window pixels a line and gone at `1.5`, the LCD
grid likewise by its cells' size, and the CRT mask reaches its strength at a
`960`-line picture from none at `480`, which keeps the HUD readable in a
small window (`legaia_render_kernels::display_filter`).

### Where it sits

On the native target the filter replaces the nearest-neighbour blit and fills
the window at the frame's aspect (`filtered_present_rect`); under *Pixel-exact
scaling* it keeps whole steps. A full-resolution frame draws into a
window-sized offscreen target, which the filter then copies onto the window.
Widescreen needs nothing of its own: the picture rect is the frame's, and a
pillarboxed 4:3 view keeps its bars inside the filtered picture. PSX mode's
15-bit scanout is applied to each tap the filter reads.

Only `Renderer::render` presents through it. `capture_rgba`, the `Print
Screen` shot, the framebuffer grab, the battle-intro capture and the
retail-compare readback all encode the frame into their own target and read
it unfiltered: a screenshot is the game's frame at the size it was drawn,
and the comparison image channel scores the native image the filter never
touches. `--retail` and `pin_retail` pin the filter off.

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

## Texture filtering (enhancement, NOT retail)

Retail's GPU takes one texel per pixel, the one under the UV, out of a
CLUT-indexed VRAM page; colour `0x0000` is transparent and the STP bit routes
a semi-transparent prim's texel to the blend equation. `Renderer::set_texture_filter`
(`legaia_engine_camera::texture_filter::TextureFilter`) offers the filters
PlayStation emulators do. **Nearest is the default, and nearest IS the frame
without the feature**: the filter's code rides in bits 5..6 of the
`tex_window` lane, clear of the window's 5-bit mask, so a nearest draw stages
the unfiltered word bit for bit and the shader runs the unfiltered texel
arithmetic. PSX mode stages nearest whatever is set, so the native target and
`retail-compare` never filter.

The filters live in `shaders/texture_filter.rs`, appended to the VRAM-mesh
shader; the opaque pass, the blend pass and the SSAO pre-pass all take their
texel through `sample_prim_texel`, so the three agree on coverage.

- **Taps resolve through the CLUT first.** A texel is a palette index, so
  each tap is decoded to its BGR555 word before anything is blended.
- **Taps stay in the primitive's rectangle.** The corner UVs are not on the
  fragment, but the UV and the corner weights (`prim_bary`) are both affine
  over the triangle, so their screen gradients give the three corner UVs back
  (`prim_uv_limits`). Taps clamp to that rectangle, the far bound one short
  of the largest corner (the texel the rasteriser stops before), so an atlas
  neighbour never bleeds in. An axis that spans a whole power-of-two tile
  (8 to 256 texels, from a multiple of its size) is a repeating surface - the
  ground's cells - and wraps over the tile instead. A vertex with no
  primitive record reads the open page.
- **Classes, not alpha.** Each tap is transparent, opaque, or semi-transparent
  (STP set on a prim whose STP texels the blend pass draws). The class with
  the most weight wins and only its taps blend, renormalised: a cutout edge
  follows the smooth 50% contour of its coverage with no dark fringe from the
  transparent black, and the opaque and blend passes split a prim on the same
  contour, so no fragment draws twice or not at all.

**Bilinear** blends the four texels around the sample. **xBR** is Hyllian's
level-1 rule per fragment: in the quarter of the texel toward its nearest
corner, an edge running across that corner (weighted colour distances along
the two diagonals over twelve taps) cuts the corner off along a 45-degree
line, anti-aliased over the fragment's texel footprint. Flat areas stay as
crisp as nearest; staircase edges, cutout edges included, become clean
diagonals. A JINC2 filter is not offered: its 16 taps are 32 VRAM reads per
fragment, and its negative lobes ring on the 15-bit palettes.

The 2D layers - text, menu sprites, the screen-primitive overlay - draw
through their own shaders and are never filtered: retail's fonts and windows
are pixel art laid on the display grid, and text stays crisp.

Bilinear draws some polygon borders as faint straight lines - Rim Elm's
ground cells, the battle cliff's panels. These are not the rectangle's clamp:
widening it to the aligned power-of-two tile around the polygon moves no
visible pixel there. The neighbouring polygons map discontinuous texture
(Rim Elm's ground cells jump in both `U` and `V` across the border; the cliff
crosses an edge of its texture that does not tile), and nearest draws the
same step, hidden in the texture's noise. A texture filter reads only the
fragment's own polygon, so it cannot blend across them; the clamp stays at
the polygon, which keeps the protection against atlas neighbours whole.

The browser play page carries the same functions in `webgl-shaders.js`
(`u_tex_filter`, staged by `setTextureFilter`, nearest under PSX
rasterisation). `texture_filter_parity` evaluates the rectangle read, the
bilinear and the xBR samples on both hosts through `shader_eval` over
triangles with known corners - checking every native VRAM read stays inside
the rectangle - and `shading_law_parity` runs the whole fragment stage under
both filters.

**Cost.** Bilinear reads up to eight VRAM words per fragment, xBR up to 24;
uncapped on a GB10 over Rim Elm at a 1440x1080 view, bilinear adds about
half a millisecond of frame time and xBR about one.

## Screen-space ambient occlusion (enhancement, NOT retail)

`Renderer::set_ssao(true)` plus a per-frame `Renderer::set_ssao_camera`
(the scene's world-to-clip) darkens opaque scene geometry where other
geometry closes over it: the foot of a wall, the floor under a table or an
eave, the ground at a character's feet - and, with enhanced lighting on,
adds the contact shadows below. **Off by default in the renderer, and off
IS the frame without it**: no pass is encoded, no pipeline is built, and the
scene shaders' own sources carry no SSAO code. `play-window` and the play
page turn it on from the persisted `ssao` option (`Home` toggles on both
hosts, the page's "Ambient occlusion" box, `--no-ssao` forces it off;
`--retail` and *No enhancements* pin it off, so every retail-compare tier and
every replay renders without it). Retail has no ambient term to occlude - the field path
draws baked colour words with no light source - so the AO multiplies the
finished opaque colour.

It is not a deferred renderer. Shading stays forward; a thin G-buffer
pre-pass exists only to feed the screen-space pass:

1. **pre-pass** (`renderer/ssao.rs`) - the scene's textured and untextured
   draws again, under the same uniform slots and the same `vs_main` as the
   main pass, into one `Rgba32Float` target: `rgb` the view-space normal,
   `a` the linear view depth (clip `w`). The same vertex entry under the
   same depth test means the same fragment wins every pixel, and the
   fragment entries (`fs_ssao_prepass`) repeat the opaque entries' discards
   - effect clip, NCLIP, double-sided copies, the occlusion fade's screen
   door, transparent texels and the STP texels a semi prim defers - so the
   G-buffer covers exactly the opaque fragments the frame shows. It borrows
   the main depth target, which the main pass clears again.
2. **AO** - per pixel, twelve samples on a golden-angle spiral rotated by
   interleaved gradient noise, scored with the Alchemy estimator and faded
   to zero at the world radius, which is what keeps a far wall from haloing
   a silhouette in front of it.
3. **blur** - one horizontal and one vertical pass, each tap weighted by a
   Gaussian, the relative depth difference and the normals' agreement, so the
   noise smooths without bleeding across a silhouette or a crease.
4. **apply** - a full-screen triangle inside the main pass right after the
   opaque draws, blending `framebuffer * ao`. The semi-transparency blend
   pass, the glow sprites, the fog, the bloom and every screen-space layer
   draw after it, so water, glass, halos, sprites, effects and the HUD never
   darken; pixels the pre-pass left empty (sky, backdrops, the letterbox)
   take `1`.

**Characters receive none.** On a character mesh the estimator reads the
mesh's own folds - an arm against the torso, a chin over the neck - as
crevices and paints shadows across faces, so actor draws take no AO. The
pre-pass knows a draw is an actor by the draw watermark the occlusion fade
already reads (`Renderer::set_occlusion_env_draws`, `MeshUniforms.flags[2]
== 0`): the player, NPCs, tile actors and spawned meshes on the field and
on expansion maps, the leader on the world map, every body after the
stage in battle - the stage being the backdrop shell, the ground grid and
the backdrop's slot-1 ribbon, so the floor under a fighter takes the same
AO a field floor does. The play window restarts the watermark each frame at
"all environment" and lowers it where each mode's actors begin. An actor
fragment writes its depth with a zero normal (`ssao_is_actor`), so it
still occludes - the ground under a character's feet keeps its contact
shading and contact shadow - while the AO pass leaves its own pixels at
`1`, the blur and the half-resolution upsample give its texels no weight
(the ground beside a foot averages only ground), and the apply leaves its
pixels untouched. Static world geometry and props keep their AO. The
browser twin marks the same draws by its `noOccl` placements
(`u_occl_allow == 0`).

**Where it runs.** The field, expansion maps, the world map and a battle:
the frames drawn through the scene camera with that actor split. A
minigame venue owns its frame instead - the Baka duel, the Muscle Dome and
the fishing pond under cameras of their own, the dance hall as one baked
mesh with its dancers in it, the slot machine as screen primitives - and
marks no actor draws, so the pass would shade fighters and dancers as
walls and reconstruct view space through the wrong camera. Both hosts ask
`legaia_engine_session::ssao_scope::ssao_applies` before staging the
camera, and stage none there.

**Normals.** The TMDs author normals only on their lit rows, so every
fragment takes the flat face normal: the cross product of the screen
derivatives of its reconstructed view position, turned toward the camera.
On this low-polygon geometry flat normals are what the faces are, and they
cost no vertex data. Clip `w` is the one depth that survives retail's
draw-order tricks - the far-bucket and sorted-cell depths move clip `z`
only - so the reconstruction sees true geometry.

**Resolution.** AO runs at full resolution up to a 540-row target, which
includes the native `320 x 240` frame: a half-resolution texel there would
span two stage pixels, and PSX mode's snapped edges walking across it read
as shimmer. Larger targets run AO and the blur at half resolution on each
axis and upsample with a joint-bilateral blend (bilinear weights times the
blur's depth and normal terms). The AO is applied after the PSX dither, so in
PSX mode it is a smooth term over the 15-bit frame.

**Contact shadows.** Folded into the AO term under the same toggle: while
enhanced lighting is on, each AO texel also marches eight steps toward the
mood's key light (`LightingMood::key_dir`) through the same G-buffer, up to
72 world units, and darkens where the ray passes up to 56 units behind
nearer geometry - the short shadow a character, a crate or an eave casts
where it meets the ground, which a mood light without a shadow map cannot
draw. A hit fades with distance along the ray, so the shadow is a soft-ended
sliver, not a cast silhouette; a face turned from the light takes none (the
baked shading owns it); the strength scales with the key light's luminance.
The march multiplies into the AO texel before the blur, so the blur that
smooths the AO's noise smooths the march's per-pixel jitter too, and no
extra pass or target exists. One knob covers both because they are one
term over one pre-pass, applied by one multiply: a separate toggle would
add a key and a row for no independent cost. The key light is aimed through
`contact_light`, which needs to know the frame the staged camera takes
points in - the field and world-map cameras take the Y-up render frame, a
battle's camera composed with the stage model takes retail's Y-down one
(`Renderer::set_ssao_camera_y_down`). With enhanced lighting off the
strength word is zero and the march does not run.

**The browser twin** is `site/js/webgl-ssao.js`, driven from the scene pass
(`renderAssembled` in `webgl-tmd-assembled-scene.js`): the opaque draws run
a second time, through the scene program itself with its `u_gbuf` switch
on, into an `RGBA32F` G-buffer with its own depth buffer, so the vertex
stage and every discard are the program's own and every colour exit of
`main()` writes the G-buffer word instead (`emit`, `gbuf_word` in
`webgl-shaders.js`); then the AO, blur and apply passes run, before the
scene's blend pass. The numbers arrive from the engine
(`LegaiaRuntime::play_ssao_frame`: view scale, `shader_words`,
`contact_light`, with a battle camera composed with the stage model as the
native window stages it), and the GLSL helpers transcribe the WGSL ones
name for name; `ssao_parity` evaluates both texts against
`legaia_render_kernels::ssao`. GL's window `y` runs up, which the page's
`ssao_view_pos` and `view_to_px` absorb. The pass needs
`EXT_color_buffer_float`; a driver without it turns the pass off for the
session, as it does for one that cannot link it. It stays out of a WebXR
session, whose eyes draw into their own framebuffer.

`LEGAIA_SSAO_VIEW=1` in `play-window` draws the AO term alone in place of the
opaque colour - a tuning view.

**Cost.** One extra draw of the opaque scene into the G-buffer, then three
full-screen passes over the AO target (the AO pass reading twelve samples
plus eight march steps per texel); the frame profiler banks their encoding
as `ssao`. Nothing reaches the simulation.

## Widescreen (enhancement, NOT retail)

The PlayStation projects onto a 320x240 display. The port keeps that display
as the **stage** - the integer-scaled, centred 4:3 rect every 2D surface is
laid out in (`engine-ui::pause_menu::stage_transform`) - and widens only the
3D view around it (`legaia_engine_camera::widescreen`).

**Horizontal-plus.** `widened_scene_rect` grows the stage rect about its
centre at the stage's own height, to the chosen ratio or (*Match window*) to
the surface's whole width. The projection is the one retail-shaped
`psx_camera::psx_projection` at the rect's aspect: it scales clip X by
`(4/3) / aspect`, so the pixel scale is the stage's and a world point lands on
the same surface pixel at every aspect. That is what keeps every
stage-anchored overlay - a damage number, a name plate, the HUD's projected
row - on what it points at, and why a 4:3 view is the original matrix
element for element (`the_widened_projection_keeps_every_points_pixel`).

**The 2D layer stays 4:3** under the *Original* UI layout, and is placed
into the wide frame by the other two ([below](#ui-layout-presets)). Text and
sprite overlays are already in surface pixels on the stage. The screen-primitive pass draws in the widened viewport
through `screen_prim::build_geometry_widened`: every primitive keeps its 4:3
place (NDC `x` divided by the widening) except where an untextured primitive
is drawn to the display's edge (`screen_prim::reaches_display_edge`), which
reaches the widened frame's edge instead - a quad spanning the display
(`0..=319` or `0..=320`: a fade, a wash, a flash, a tint, the cast wash's
gradient bands) and a fill that runs out to column `0` or `320` (the lantern
darkness mask's side fills, `FUN_801E3894`, in `jiji` and `cave01`). A
projected shape's corner lands on those columns only by chance, so moving
geometry keeps its place. A textured quad stays in the column, except the
cast wash's scanline backdrop, a 256-texel row repeated across each line,
which continues its pattern into the margins
(`cast_colour_wash::scanline_margin_strips`). The scene viewport's
clear-colour fill covers the widened rect. A frame grab into VRAM reads the
4:3 column, which under horizontal-plus is the display.

**The battle-entry shatter.** The intro captures the widened view
(`Renderer::capture_view_rgba`, the page's canvas readback) and
`BattleIntro::land_capture_rgba_widened` lands its centred 4:3 column where
retail's capture lands, so every style samples the texels it samples at
4:3. The tile shatter (the ordinary encounter's style) seeds up to twelve
margin columns each side (`battle_intro_tiles::seed_margin_tiles`) by the
retail grid's rules - column step, pivots, jitter, spin and delay per
sub-style - from a stream of its own, so the retail grid and the
transition's draw count are untouched; they sample two pages of the
transition's private VRAM clone the shatter never reads
(`margin_tpage`: `(704, 256)` and `(704, 0)`) and draw only in a widened
view. The depth-cue off-screen reject and the particle styles' corner bound
take the view's edges. The two particle fields (the scatter of a fight whose
first monster is `0x4C`, `0x88` or `0xB3`, and the spin-up of a flags-`0x80`
fight) seed up to thirty margin columns each side the same way
(`battle_intro_particles::seed_margin_particles`: each cell's heading,
velocity, delay and `v` by the retail grid's rules, its `texel_page` word
pointing into the same two margin pages), integrate them on the retail
grid's clock and draw them only in a widened view; they stay out of the
display model the trails draw from, which is the 320-pixel page. The curtain
and the swirl draw over the 4:3 column only.

**The view, the resolution and the target.** The aspect (`4:3`, `16:9`,
`16:10`, `21:9`, *Match window*) and the internal resolution (*Window*,
*Native* 240 lines, `2x`, `3x`, `4x`) are separate settings. A fixed scale
draws a `240 n`-line frame at the view's ratio (`widescreen::frame_target`:
`426 x 240` at 16:9) and magnifies it to the window; *Window* draws at the
window's size. PSX mode draws its native 240 lines at the view's ratio
(`psx_target`): the vertex snap, the fill rule and the dither are retail's
at stage scale 1, and the GTE register limits clamp at `-1024..1023`, wider
than any widened display, so PSX mode and widescreen compose rather than one
forcing the other off.

**The widened stage.** On that target a stage pixel is a target pixel, so
the stage is as wide as the target: `426` pixels at 16:9, not the PSX
screen's `320`. The renderer stages the width
(`prim_near_reject::psx_stage_width`, the fourth word of the scene-lights
block's `gte_sat`, `0` for a 4:3 view) and the scene viewport's origin in
the target (`ground_drop.zw`, non-zero for a pillarboxed shot), and every
stage-pixel step in the mesh vertex stages reads them through
`psx_stage_w()` and `psx_stage_origin()`: the vertex snap, the native
target's pixel centre, and the primitive corners the fragment stage
rebuilds its UVs and colours from ([the GPU's own
interpolation](#the-gpus-own-interpolation)), which are written on the
target's own pixels.

The GTE's arithmetic stays retail's. The widened projection narrows clip
`x` by `320` over the stage's width, and `gte_stage_half_w()` (half the
stage) reads it back as the eye-space `x`, so `IR1`, `SX` with its centre
`160`, the register limits and the GPU's polygon-size limit (`packet_sxy`,
`prim_sxy`) are the values the console computes for the same point; only
the step back to clip space spreads the screen over the wider stage. A
corner lands on the 4:3 stage's pixel plus the widening's half, whole
pixels throughout (`a_widened_stage_keeps_retails_screen_points_on_both_hosts`).
Read on the 4:3 screen, a widened frame's spans came out narrowed by the
same factor, so a primitive the console skips as past `1023` pixels drew.

With the 320-wide grid stretched over the wider target, or the stage left
at the target's corner under a pillarboxed shot, the corners stood up to a
third of the frame off the pixels rebuilt from them and the extrapolated
bytes clamped: field and town models drew a saturated colour per
primitive, ground texels smeared along rows, and a battle body lost its
texture detail to flat patches (Tetsu's face without its eyes). A phone's
screen is always wider than 4:3, so the Android build showed it on every
frame of PSX mode; the desktop showed it only in a widened window.

The play page draws a widened PSX frame the same way: its 240-line canvas
at the view's ratio is a native target (`PlayView._psxWideStage`, staged as
the renderer's `psxWideStage` into `u_gte_sat.w` and `u_psx.z = 2`), with
the screen primitives' native centre and the flipped scene pass of the
320 x 240 canvas. Its pillarbox draws bars over a full-width frame, so it
has no inset stage.

**Culls.** Retail rejects what falls outside the 4:3 screen. A cull that
only decides what is drawn widens with the view; one that feeds game state,
rand order or the frame-cost model keeps its 4:3 answer. The draw culls take
the widening quantised to a 1/64 step (`widescreen::cull_widen`), so the
window's integer-stage rect and the page's even-width canvas crop alike:

- **Widened (draw only):** the visible-tile window's draw copy
  (`field_view_window::crop_framing_at`: terrain, decorations, the ground
  crop, placed objects, NPC draws, occluders, lamp glows), the battle
  move-FX whole-quad reject (`QuadView::rejects`, the draw copy of
  `FUN_80044798`), the PSX-mode ground-grid mask (`cell_mask_spanning`),
  the overworld sky band (`sky_band_sprites_spanning`, which continues the
  band's 256-pixel tile period past both display edges), the battle
  intro's tile and particle rejects, the expansion maps' particle and beam
  screen boxes, and the Baka duel floor mask (`floor_cell_mask_spanning`).
- **Kept at 4:3:** the published visible-tile window the NPC cull, the
  collision candidates and the height hold read (`World::field_npc_culled`),
  `quad_off_screen` itself, the battle link census and `grid_walk`
  the frame-cost model prices, the field frame-cost culls, and the fog
  pool's retire rule (its live count gates `rand()` in the spawner).
- **Fog sheets past the old edge.** The pool still frees a sheet whose
  halves both leave the 4:3 screen; a sheet freed for that reason alone
  joins `FogPool::margin`, a draw-only list that drifts, ages and leaves by
  the pool's own rules against a screen 320 stage pixels wider each side.
  It holds no slot, draws no `rand()` and never reaches the quad count the
  frame-cost model prices; a widened host draws its sheets beside the
  pool's (`HostView::fog_prims_spanning`).

**Rooms that end past the old edge.** Some interiors (`balden2`, `bylon`,
`dolk2`, `nilboa2`, `rayman`, `retock`, `rugi`, `koin4`, `kor4`) are
authored geometry that stops just past the 4:3 edge, so the margins show
the clear colour beyond it. A fit computed from the scene box does not
help: every one of those rooms ends inside its own box, so the projected
box always reaches the view's edges. The margins stay as authored.

**Pillarbox cutscenes** (off by default): while a script owns the field shot
(`engine-screens::view_frame::cutscene_pillarboxed`, the occlusion fade's
script terms) the 3D rect eases to the stage over ten frames
(`widescreen::pillarbox_rect`) and back after. The play page eases black
bars over the canvas's side margins instead; under horizontal-plus the
column between them is the same 4:3 view.

**Before a game starts.** The frame has the chosen shape from the first logo
on, and a change to the Aspect or UI layout row, a resize or fullscreen shows
on the next frame. The publisher logos, the title, the New Game rules screen
and the movies have only 4:3 art: they stand whole in the stage, black beside
them. PROKION's exit wash is a flat fill over the display, so a widened frame
takes it edge to edge (`boot_logos::publisher_logo_wash_rect`). On the page
these screens run before any `PlayView` exists; `legaiaFrontEndShape`
(`play-app.js`) shapes the canvases for them by the view's own rule, so the
canvas a game starts on is the one its title had.

**The two hosts.** The page sizes its canvas through
`widescreen::page_canvas` (the runtime's `view_canvas_size`), the rule the
window's frame target follows; the host-parity test
(`window::geometry::widescreen_host_parity`) pins the projection aspect, the
cull widening, the screen-reject margin and the tile framing equal for every
aspect. One framing differs by design: a fixed shape wider than the window
stops at the window's edges natively and is letterboxed on the page.
*Match window* stops at 32:9 on both.

### UI layout presets

`OptionsState::ui_layout` (`--ui-layout`, the *UI layout* row on the
launcher, the `F12` panel and the play page) picks where the HUD, the
message windows, the pause menu and the shops sit in a widened frame: **Original** (retail's layout in the
4:3 column), **Wide** (anchored to the frame's edges at the stage's scale)
or **Wide Large** (anchored and an eighth larger, the default). The layer is
`legaia_engine_ui::ui_layout`; it moves finished draw lists and changes no
builder, so every retail pen stays where it was traced and Original is the
builders' output untouched.

**Rules, not branches.** A preset is a `LayoutSpec`: per surface family
(`UiGroup`: the battle HUD, the field party readout, the message windows,
the pause menu, the shops) an ordered list of `LayoutRule`s. A rule claims the elements
whose centre lies in its stage region (optionally only those at least a
given size) and places them by an anchor (the stage's left / centre / right
edge and top / middle / bottom row), a pull toward the frame's edge as a
fraction of the extra width, an offset and a scale about the anchor. Anchors
are the stage's rather than the region's, so rules that share one keep their
elements' relative placement exactly. The spec is
serde data, so a layout can be written outside the code.

**Elements.** The draws of one family - texts and chrome sprites in one call -
join into elements where their rects overlap over half of the smaller
quad (the battle HUD, so window borders that cross by a row stay apart, and
so do the panels sinking under the bar that rises through them, which a
label overlapping the bar's plate by a quarter once chained into one
element for the crossing) or
also where they share an edge (the readout and the message windows, whose
empty windows have no glyph over their pieces). So a window's 9-slice and its glyphs move
as one, and the abutting roster panels (`7`, `109`, `211`, each 102 wide)
stay three. A quad covering most of the stage joins nothing and stays.

**Windows as elements.** The pause menu's and the shops' windows abut
exactly (their borders' transparent margin makes the visible gap), so joining
their draws welds a whole screen. `apply_windows` takes the elements from the
host instead: the pause menu's open windows off the menu window table
(`MenuRects::pause_windows_closing`, the walker's live list, each at its live
origin and its descriptor home) and the gold shop's slide set
(`shop::gold_shop_windows`). A draw belongs to the smallest window holding
all of it, else the smallest holding its centre; windows that overlap at
home move as one (the Equip page's list under its main window); draws in no
listed window join among themselves, and a cursor-sized one rides with the
nearest window. Rules claim a window by its home rect, so a sliding window
keeps its rule.

A screen change runs two screens at once: the windows the press closes slide
out to their parks (the carry, `PauseScreenCarry`) while the new screen's
slide in. Each window carries its role (`WindowRole`): the leaving screen is
placed as its own composition, as it stood while it was up, and the open
screen as its own, so neither moves the other where their windows overlap;
the carry names its draws (`PauseScreenCarry::carried`, the head of each
list), which the windows' rects alone cannot tell apart there. On the frame a
press requests a screen the walker's list stands every window any screen's
program creates on its park; those are `Parked`, part of the screen only
where something is drawn in them, or their homes, joined, would take the
menu for one stage-sized composition.

What a screen's rules keep inside the frame is what its windows draw, each
draw counted where its window rests and only as far as its window's frame:
the composition is the same from a window's first slide frame to its last,
and a hand bobbing past a list's edge moves nothing. The hosts clip the
pause menu to the stage before placing it (a parked window must not show in
the margins), so they hand the layout the lists before the clip as well
(`apply_windows_measured`): measured clipped, a window sliding in from under
the stage's edge grew its screen frame by frame, and a screen too tall for
the larger scale at rest took it until the window had nearly landed.

Where the layout places the menu by window, the clip and the overlap order
follow the windows, not the stage. The layout moves each window to its place
in the wide frame, so the stage's edge and where two windows overlap on the
stage are no longer where the frame shows them: trimmed at the stage, a
window coming in from its park showed the trimmed part as a cutout inside the
frame, and cut where a window of the other screen covered it on the stage, a
leaving window showed a hole where that window no longer was. So the hosts
keep a window's draws whole while any of it is on the stage and drop them
once it is wholly off (`pause_menu::clip_to_stage_by_window`; a draw in no
window still trims to the stage), and the screen carry leaves the overlap to
after the layout (`PauseScreenCarry::set_defer_occlusion`), which cuts each
text draw under every lower-id window where both were placed and only as far
as the covering window draws (`pause_menu::occlude_placed`). Sprites are not
cut but stacked: the carry's sprite draws are reordered so the higher ids
draw first and the lowest last, on top. A cut keeps only one part of the draw
it splits (the lists are placed in place), and on a 720-line surface the
window sliding in over a corner of a fill tile split it, leaving a black
strip where nothing covered it. Each placed window's frame is read off the
box its draws span before and after the layout, to the surface pixel. The
original layout, and a frame with no room to rearrange, keep the stage clip
and the stage-space cut.

The carry gives each draw of the leaving screen to the window it rides out
with. Where two closing windows' frames overlap at rest (the Equip page's
main window over the lower span of the item list), a draw inside both is the
window's the draw before it was: each window's chrome and text are emitted as
one run starting at its top-left, inside that window alone. Taken for the
last window holding its corner, the main window's right part rode the list
off to the right and the rest of the main window was cut under itself, in
every layout.

The Save screen coming in stands under the menu's windows sliding out: its
sprites draw before the menu's chrome, and its texts, which the hosts draw
after every sprite, are cut where those windows were placed (each given
`pause_menu::UNDER_EVERY_WINDOW`), so the Load tab's word no longer shows
over the root list crossing it on a 720-line surface.

The shops clip by window too where the layout places them
(`ScreenInputs::clip_by_window`): trimmed at the stage, the party window
sliding out to the left showed as a strip cut off inside the frame. The
Point Card toast that a buy commit raises over both columns is a
`WindowRole::Modal` window: its own element, never joined with the windows
its rect overlaps, and a draw inside it its own. Left off the shop's window
list, the toast's pieces inside the party window rode the left column and
the rest the right, the toast in two halves.

The pause menu's windows over a screen are modal too
(`pause_menu::is_modal_window`): the Door of Light and Incense confirms and
the spell-level and art-learned notices. A modal window stands about the
frame's centre and the columns under it hold still. No rect tells its draws
from the fill tiles of the window under it, so the composition names them
(`PauseMenuDraws::modal`, `Measure::modals`), and the text under it is cut
where the layout puts the window (`occlude_placed`). The Door of Wind's list
closes the Items tab; the layout still measures the screen with it
(`WindowRole::Reserved`), so the screen keeps its scale.

A cursor a window's renderer draws past the window's frame belongs to that
window wherever its bob takes it (`WindowElement::reach`). The Status pager's
triangles stand beside "Condition" (`FUN_801D30A4`: kinds 2 / 3 at `WX-0x10`
/ `WX+0x3A`) and bob two pixels further out on the cursor primitive's table;
at the right triangle's farthest step its centre crossed onto the main
window's frame, and the layout moved it with the main window's column for
those four vsyncs. The reach also counts whole in its window's content, so
the column keeps both triangles on screen at every step without moving with
the bob.

**The shipped presets.** In battle the outer roster panels take the frame's
sides, the breadcrumb trail and the acting member's plaque take the top left
and the target plaque the top right; everything else - the middle panel, the
active-member bar and its AP plate, the command ring and round prompt, the
item and magic windows over the panels, the intro names - scales about the
stage centre as one composition (layout rule names: `banner`, `top-left`,
`top-right`, `panel-left`, `panel-right`, `centre`), so the item window's description box still
sits on the panels (its gradient is 1-pixel rows in 32-pixel tiles, pieces
that only one shared anchor keeps together). The message banner across
the top row (a Seru absorbed, a magic level up: `0x59`, `0x65`) is held
whole about the stage's top centre by the `banner` rule. Its fill columns,
border runs and glyphs abut rather than overlap, so joined from the draws
it fell apart into runs and the top row's two rules took its halves to the
frame's two sides; the HUD builder names it as one piece instead
(`battle_hud_chrome::message_banner_glide`, a glide whose two seats are the
banner's own, so its slide from above the stage rides along). The outer panels grow from the
middle row too, level with the middle one. The field readout's plates spread like the roster panels.
Message windows (the dialogue reading box, choice windows, notices, the
post-battle report) stay centred and grow from the nearer edge: down from the
top in the top half, up from the bottom in the bottom half, so a box and its
choice window keep their spacing, and then snap to a 6-pixel margin from
that edge, clearing the middle of the picture. The pause menu and the shops
part their two columns (the command list, tabs and small panels left; the
lists, the party column and the status page right) toward the frame's edges
by 0.45 of the extra width; a window spanning most of the stage (a frame
at least 250 stage pixels wide: the Equip page's main window, the options
list) keeps the centre. The Status page's main window (234) is the right
column's: kept centred, it stood apart from the left column by the whole
extra width on 21:9. Under Wide Large they
are drawn an eighth larger and parted fully to the edges, so the larger
columns clear each other - but only where the surface is tall enough for the
whole screen at that scale inside the safe margin: such a group
(`fit_height`) drops its scale whole, and takes its unscaled pull, otherwise.
Its rules also move vertically as one, so a tab never parts from the window
under it. The pause menu's Save and Load screen is its own group (`save`):
the save select's slot pills, hand, block grid and slot panel point at each
other across the stage, so it is not parted; Wide leaves it, and Wide Large
scales it whole about the stage centre where it fits. The save group is
placed by joining its draws, not by window, and the joined path honours
`fit_height` too: a slot opened on a card stands about 210 stage rows high,
which at an eighth larger overruns a 720- or 960-line surface, so there it
keeps the stage's scale. The rule keeps that whole slot-open screen as its
rest box (`LayoutRule::keep`) from the first frame: measured as drawn, the
screen took the larger scale while short and dropped it, a jump of the
whole screen, the frame the card's grid and the slot panel came in. While
the menu's windows slide out as the screen comes in, its own sprites and
texts (the new screen's, after the carried ones) are still placed by the
save rule, so its tab, bar and pills stand where they settle; placed by the
menu's columns for those frames they jumped as the slide ended. The title's
Continue screen is the same composition under the same rule; the title art
behind it keeps the stage. The arts chain editor,
one large window, keeps the centre and takes the menu's scale where it fits.

**Wider list windows.** Where the frame has room, the Items and Magic list
windows (ids 15 and 18) grow a column: `MenuRects::with_list_columns`
widens the descriptor rect by one list content width (`LIST_COLUMN_STRIDE`,
132) a column, and each column draws one of the list kernel's 12-row pages,
so a page shows 24 rows (`items_screen_model_paged`,
`magic_screen_model_paged`). The kernel's navigation is unchanged: Up and
Down wrap within a column, which is a kernel page, and Left and Right step a
column. A host asks `MenuRects::fitting_list_columns` how many columns fit:
both screens, with the list grown, laid out by the menu's rules
(`ui_layout::windows_fit`), must stay inside the safe margin with no two
windows overlapping. That gives a second column on 21:9; a 16:9 or 16:10
frame has no room for one beside the left column, so the lists stay retail's
there, and Original never widens. The widened list reaches past the stage,
so the pause menu's stage clip (`clip_to_stage_with`) lets it through to the
layout.

**Scale steps.** A rule's scale resolves to surface pixels per stage pixel
(`step_scale`): a whole number where one lies within 4 % of the asked scale,
so glyphs stay pixel-crisp (an eighth larger is exactly 7 at stage scale 6
and 9 at 8), else the nearest half (4.5 at stage scale 4, the 1080-line
class; 3.5 at 3, the 720-line one), a tie going back to the stage's (stage
scale 2 keeps 2). Wide Large is an eighth, not a quarter: a quarter larger
ran the larger windows into each other and, on a 720-line screen, against
the frame's edge.

**The safe margin.** Each rule's elements are nudged back inside the frame
if the scale or the pull pushed them past it, to `SAFE_MARGIN` (4 stage
pixels) in from every edge, where an overscanning television or a rounded
phone corner cannot cut them. A rule with a rest box (`LayoutRule::keep`)
keeps that box inside the frame instead of what it draws: the battle HUD's
rules carry theirs (the panels at row 164, the centre's windows between the
plaque row and the panels' foot), because its chips, panels and item and
magic windows slide in and out in pieces, some of them already inside the
stage while still moving - a command chip rising from the bottom-right
corner as a battle menu opens moved the whole centre composition a dozen
stage pixels up and back at every step through the menus. Otherwise the
nudge measures only the part of a rule's
content inside the stage: its rows always, and its columns too for the
joined families (battle, field readout, message windows), whose builders lay
out inside the stage at rest. What lies past the stage's edge is mid-slide (a
roster panel dropping out at a round's turn, a command chip coming in from
the side), so it slides through the placement as it slides through the
stage, rather than holding at the frame's edge and pushing the rest of its
rule along. The pause menu and the shops keep their columns, since a widened
list window stands past the stage at rest.

**Glides between rules.** A tab that glides from one rule's region into
another's - the `Begin` (or `Run`) tab walking from the round prompt up to
the breadcrumb trail, a chosen command's chip or item name flying from the
ring or the item window onto the trail - would be placed by one rule and then
the other, jumping sideways where it crossed. The battle HUD builder names
each such glide (`BattleHudDraws::glides`, a `ui_layout::Glide`: where the
tab is drawn, where the glide raised it, where it lands;
`battle_screens::battle_layout_glides` hands them to both hosts), and
`apply_glides` places its draws by the starting rule shifted toward the
landing rule's place by how far along the glide it is: it leaves where the
ring's rule draws it, lands where the trail's does, and moves one way
between.

A glide may list its own draws (`Glide::members`): they are placed with it
whatever crosses them, and a piece that only slides in place is held to its
rule the same way (`Glide::held`). The active-member bar is, because it drops
out under the roster panels rising in, and so are the item, magic and arts
lists, which the command chips cross. Found by where they lie, the bar came
apart into three and followed the panels to the sides, and a chip's halves
and a list's rows traded places for the slide.

The magic window is one composition with its `Lv` / `MP` tabs (the
`spell-window` rule): it takes the larger scale where the rows above the stage
have room for the tabs, and the stage's on a 720-line frame (`LayoutRule::fit`).
The arts list fills the rows between the breadcrumb trail and the command
bar, so it keeps the stage's scale at every size (`arts-list`).

An edge a snap or a nudge holds to a frame line is each axis's reference
line: every draw of the rule maps by its offset from that edge, so the edge
lands on the line's pixel exactly and the rule's borders and glyphs keep
their pixel distances from it while the content under the hold moves.
Mapped from the anchor, the anchor's rounding and each draw's own rounding
put the held edge a pixel either side of the line as the content moved, and
on the half-pixel scales the whole rule shook by a pixel for as long as a
slide ran.

`tests/ui_layout_fit.rs` in `engine-ui` lays
the battle HUD, the field readout, the dialogue box, every pause screen and
the gold shop out at 16:9, 21:9 and 16:10 from 720 to 2160 lines and asserts
that every window stays inside the margin and no two windows apart in the
retail layout overlap. The frame is the 3D view's current width, the pillarbox ease
included on the window (the page takes the 4:3 column while its bars hold); on a frame less than 16 stage pixels wider than 4:3
(a 4:3 view, a window just wider) every preset is the original.

**What it leaves alone.** World-anchored overlays - the damage numerals,
the passive badges over the player, the value readout's font fallback - keep
their projected place. So do the overworld map display's place labels and
compass letters, though they ride the field message layer beside the message
windows: each label is a box on its place's projected point and each letter
stands on a plate the screen-primitive pass draws, so while the display is up
the hosts leave that layer as drawn (`field_messages::layout_leaves`). Placed
by the dialogue rules, the labels left the points they name and every letter
left its plate. The title screen and its Continue save select, the
minigames and the F12 panel stay in the stage. Message windows keep retail's
width under every preset: no retail text surface wraps, so every line break
in a dialogue is authored (a `0x7C` or a new `0x1F` line,
[dialog-font](../formats/dialog-font.md#line-width-and-wrapping)), and the
pager reveals and pages by those rows. A wider box would show the same rows
beside empty space; using the width means re-breaking the authored text,
rejoining rows across `0x7C` while keeping the name and item substitutions,
the ink codes and the typewriter's per-row cap, which the layer does not
do.

**Layout files.** A `LayoutFile` (`ui_layout.toml`) gives a modder the
rules: under `[wide]` and `[wide_large]`, any group it names
(`battle`, `field_hud`, `dialogue`, `menu`, `shop`, `save`, each with `join`,
`fit_height` and its `[[...rules]]`) replaces that group's shipped rules,
and a group it leaves out keeps them. An unknown preset or group is refused
(`LayoutFile` and `SpecPatch` deny unknown fields); an unknown key inside a
group or rule is read past, and `LayoutFile::ignored_keys` names it for the
load log and the pack validator (`ui_layout_keys`) as a warning. Original
has no entry. `--ui-layout-file FILE` and the page's `set_ui_layout_file`
install one for the session, and an active expansion pack's
`assets/ui_layout.toml` is laid over it (`sync_pack_layout`, keyed by the
pack, so a reload swaps it). The pack format is unchanged: the file rides the
pack's `assets/` like any modder file.

```toml
# The battle HUD down the left edge, a quarter larger, in Wide Large.
[wide_large.battle]
join = "overlap"
[[wide_large.battle.rules]]
name = "everything-left"
h = "left"
v = "middle"
scale = 1.25
```

**The pickers.** `preset_thumbnail` draws a schematic of each preset (a
dialogue window over the three roster panels on a 16:9 frame) by running the
preset's own rules on stand-in quads, so a picture cannot disagree with its
layout; the launcher's help box, the `F12` panel's help band and the play
page's row (`LegaiaRuntime::ui_layout_previews_json`) draw it.

**Where it is off.** `pin_retail` pins Original (the preset rides the
widescreen pin), and a scripted run draws Original unless `--ui-layout`
names one; an automated browser holds the page at Original unless its URL
names `?ui-layout=` (`set_ui_layout_session`, not persisted). The retail
comparison corpus runs PSX mode at 4:3, where every preset is the original.

**Where it is off.** `OptionsState::pin_retail` (`--retail`, the page's
No enhancements box) pins 4:3, and a scripted run (`--screenshot`, every
retail-compare, film and capture child) draws 4:3 unless `--aspect` names
one; an automated browser holds the page at 4:3 unless its URL names
`?aspect=`. The simulation never reads the view: the same pad script yields
the same world traces at 4:3 and 21:9.

**Cost.** One wider viewport: more fragments, and the widened culls draw the
geometry that falls in the margins. Per frame on the host, the rect and the
widening are a few float operations; the screen-primitive pass divides each
vertex's `x` once. The battle intro ticks up to 384 margin tiles beside the
retail grid's 256 and lands the two margin pages once; the fog pool steps
its margin sheets (at most 80) after its own walk.

## Screen-space overlay pass

**One stage for every window size.** Every 2D draw and the 3D pass's
viewport (`scene_viewport_for`) sit on the 320x240 stage
`pause_menu::stage_transform` centres at the largest integer scale the
surface holds, up to `BOOT_UI_STAGE_MAX_SCALE` (16x). The frame around it is
therefore under one stage step on each axis: a 960x720 window on a 2x HiDPI
desktop (1920x1440) is the stage at 6x with no border, and a 1.5x one
(1440x1080) is 4x inside an 80 / 60 px frame.

**The tint is retail's, 5-bit.** The text / sprite shader tints every quad
through `ui_tint` - WGSL generated from `legaia_render_kernels::ui_tint`, the
same kernel the browser page tints its atlas copies with: the texel truncated
to 5 bits, times the colour, truncated again (`(T5 * C) >> 7`), and a font
drop shadow under a known ink drawn as that ink's own CLUT entry rather than a
multiply of the fill ([dialog font](../formats/dialog-font.md)). The
truncation is the pipeline-overridable `UI_QUANTIZE`; the renderer keeps both
pipeline sets and `Renderer::set_ui_psx_tint` picks one, retail by default.

[`screen_overlay`](../../crates/engine-render/src/screen_overlay.rs) is the render capability behind
`RenderTarget::ScreenOverlay`: a `ScreenPrim` is either a textured
`POLY_FT4` (`ScreenQuad` - four screen corners + UV/CLUT/texpage + a 24-bit
modulation colour) or a solid/blended `FlatQuad`, each carrying an OT
`ot_index`. `order_primitives` reproduces the retail `AddPrim`/`DrawOTag`
walk - farthest bucket first, later-submitted-first within a bucket (the
same convention as `psx_blend::sort_blend_list`). `build_geometry` emits a
flat NDC vertex/index buffer plus a run list coalesced by blend class, which
the renderer uploads once per frame and draws one indexed run at a time
(opaque pipeline or the matching per-ABR blend pipeline). Semi-transparency
is per texel, as on the GPU: a semi run draws twice, its textured prims'
STP-clear texels solid through `fs_semi_opaque` and then the STP-set texels
plus every pixel of its untextured prims through the blend pipeline. The play
page's screen-prim pass (`u_stp_pass`) and the CPU twin
`screen_prim_raster` apply the same rule. Blending every texel instead is
visible: the fishing HUD draws an additive `m` glyph under its LINE plate,
which retail's all-STP-clear palette hides and a whole-quad blend shows
through the digits.

`build_geometry` then merges runs where the picture allows (`batch_runs`): a
quad takes the first run of its class at or after the run of every earlier
quad it overlaps (the run after it, where the two may not share one), so
quads that cover no common pixel stop costing a draw each. A
semi-transparent run moves as a whole, since its two passes group its quads,
and two semi runs that overlap never merge. Every pixel sees its primitives
in the same order and pass grouping as unmerged; only the draw count falls.
The battle-entry shatter is what it is for: each tile's four blended and six
opaque faces sort among every other tile's, which unmerged draws a run or two per quad
(1,242 GL draw calls in one frame at 4:3, 2,385 at 16:9 with the margin
columns) and merged about a hundred runs.

The corner projection itself is ported in [`billboard`](../../crates/render-kernels/src/billboard.rs)
(`FUN_800195a8`): `project_billboard` transforms a center point to view
space under the ambient camera (MVMVA, low-halfword wrap), fans out the
four ±half-size corners, optionally spins them in-plane (`Rz` from the
12-bit PSX angle space), and perspective-divides each (RTPT×3 + RTPS),
returning the screen corners in the exact order the retail `POLY_FT4`
packet consumes plus the OT-bucket depth. The divide is the GTE's UNR
reciprocal and each stored corner is saturated to the SXY FIFO's signed
11 bits, both through the same kernels the `Camera::transform` COP2
oracle is pinned against - so a behind-camera corner takes the hardware's
`0x1FFFF`-quotient smear rather than a sentinel. `afterimage::
project_streak_corners` reproduces the streak caller's invocation
(`+0x120` Y push, dynamic half-width, half-height `0x100`). `psx_sin` /
`psx_cos` reproduce the retail `RotMatrix*` trig LUT -
`trunc(4096·sin(2π·a/4096))`, pinned entry-for-entry by the disc-gated
`gte_sin_lut_real` oracle in `engine-shell`.

A `ScreenQuad` also carries an optional per-vertex `gouraud` array, which
makes it a `POLY_GT4` rather than a `POLY_FT4`. The transition styles need
it: a built transition quad carries a separate top-edge and bottom-edge
colour, and the gradient between them *is* the effect.

Two render targets consume the pass. `RenderTarget::ScreenOverlay` is the
whole-frame form - it clears and draws nothing but quads.
`RenderTarget::SceneWithScreenPrims` is the compositing form, drawing the
ordered quads on top of a `Scene` in the same frame; that is what any real
consumer needs, since a streak over a battle scene or a transition strip
over a field scene cannot be expressed by the whole-frame form. Retail draws
no such distinction - 3D primitives and screen-space packets share one
ordering table and one `DrawOTag` walk - so the split is a port artifact and
this variant is where the halves meet.

<a id="a-casts-frames-build-on-earlier-ones"></a>

**A cast's frames build on earlier ones.** A retail battle frame's farthest bucket
holds an opaque black rect, and an arm that arms the wash has it hold the subtractive
quad instead, so that frame's additive layers sum over the frames before
([cast modules](cast-module/port-presentation.md)). The quad's colour is the armed
one times the frame's step, each lane clamped to `0xFF` (`FUN_80046978`,
`0x80046994..0x800469EC`): Ozma's `0x101010` drains `(64, 64, 64)` on a step-`4`
frame and `(48, 48, 48)` on a step-`3` one (`World::cast_armed_wash_prim`). `Renderer::set_frame_persist`
reproduces it on the native target, which is the one target that outlives its
frame: while `World::cast_frame_persists` holds, each frame loads an earlier
frame instead of clearing, and a capture seeds from the same one. Retail's
earlier frame is the same display page two game frames back, so the renderer keeps
a ring of presented frames and reads the one two battle frames back
(`World::cast_frame_persist_vsyncs`, `Renderer::set_frame_persist_depth`) rather
than building on the last one, which fills the buffer eight times too fast. Two
frames are twice the running frame's span: eight vsyncs at the step `4` a heavy
arm runs at, ten when a streaming clip runs each pass a vsync past its step.
Genocidal Cannon's arm 6 runs at that span, and read at a fixed eight its white
decayed off a page one frame newer than retail's, a frame ahead of the
recording: the mid-cast film's arm 6 reads `.975` at eight and `.993` at two
spans. The page flips once a battle frame, whatever the frame spans: the frame-end pass
`FUN_80016B6C` waits its `VSync` (`0x800171C0`), puts the display and draw environments of
page `gp+0x434` (`PutDispEnv` at `0x80017230`, `PutDrawEnv` at `0x80017254`), toggles the
page (`0x8001727C..0x80017284`) and draws the table (`0x80017288`). So the page two back is
found by the frames' own starts (`BattleState::frame_start_ticks`), not twice the running
frame's span: under the span law a frame after an overrun runs a vsync shorter than the one
before, and twice its own span read the frame before last on its closing vsync. Thunder
Storm's arms 4 to 6 showed the previous frame's white burst there
(`battle_chitei2_gilium_thunder_storm_mid_cast` `.849` with the law and priced frames, `.960`
read by the starts, `.965` by default). Grade `disassembly` for the flip, `capture` for the
films. The frame step itself is [a table read off a recording](battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is), not a
measurement of the running frame's cost.

The ring is kept from the moment a cast module is resident, not from the first
persisting frame (`Renderer::set_frame_ring_keep`, `World::cast_module_resident`).
An arm that arms the wash does so from its own body, a pass after the arm before it
set the phase, so the run's first persisting frame reads a page two passes back that
predates the run. Seeded from the last frame instead, it read the run's own first
frame: Thunder Storm's arm 4 stood its second pass on its first pass's white, where
retail's other page still held the dark frame before the arm (luma `231` against
`144` on the left edge). Kept, the two pages part as retail's do and arm 4 reads
`.862` against `.839` on `noaru_gilium_lv2_thunder_storm`.

<a id="a-super-arts-frames-build-on-earlier-ones"></a>

**A Super Art's frames do too.** The cast modules are not the only arm. The tint
pass `FUN_80050120` ends on its own one (`0x80050840..0x800508B4`): when the
backdrop pair's weight `+0x78` reads the full `0x1000`, the pass has just skipped
its colour stores (bit 3 of `0x1F800394` clear, the ambient on its floor) and
`ctx[+0x243] == 2`, it calls `FUN_8004695C(0x141414)`. The latch reads `2` under a
Super or Miracle Art's solo clip, so once the stage has faded to black each frame
builds on the page two frames back, drained by `0x141414` times the step
(`World::tick_battle_ambient` sets `BattleState::art_wash_armed`;
`World::cast_armed_wash` returns it after a resident module's own). This is
Tri-Somersault's finisher: retail keeps the previous pages' pink flare and its
numeral on screen, fading, so two `419`s stand stacked where a cleared frame
draws one. The ring fills while the latch reads `2`
(`World::battle_frame_ring_keep`, which both hosts' ring-keep reads), since the
latch rises at the solo commit, long before the backdrop is out.
`LEGAIA_DIAG_NO_ART_WASH=1` leaves it unarmed (a probe). On the arts films'
`--retail-steps` replays, state `0x1F` of Tri-Somersault goes `.819` to `.951`
and the film `.947` to `.967`; Dragon Fangs `.953` to `.973`, Super Ironhead
`.968` to `.974`. Grade `disassembly` for the arm, `capture` for the films.

The play page does the same under PSX rasterisation: `LegaiaPsxTarget`
([`webgl-psx-target.js`](../../site/js/webgl-psx-target.js)) holds the same ring,
`renderAssembled` asks it for the picture at the scene's clear (after the frame's
ticks, through `play_cast_frame_persists`), reads it as deep as
`play_cast_frame_persist_depth` says, and `play_cast_module_resident` keeps
the ring filling while one may be asked for. The ring's size, the depth's clamp and
the slot a read lands on are the shared kernel's (`render_kernels::frame_persist`),
which the native ring reads too. Bloom stands the frames down on both
hosts, since it reads the frame it adds to. The page's text layer is a canvas of
its own, so a name plaque's letters do not enter the ring as the window's do. The
window's own target and the browser's clean-rasterisation canvas still clear:
there the additive arms draw dimmer than retail. Both hosts advance the ring once
per drawn frame, which is a vsync only on a 60 Hz display.

**Backdrops draw first.** A screen primitive whose four corners sit at the
far plane (`ScreenPrim::is_backdrop`) is one retail links into the farthest
bucket: PROT 0898's cast colour wash (`ot + 0x3FFC`) and the overworld sky
band. Composited after the 3D pass, a far-plane depth test keeps it off
opaque geometry but not off a blended primitive, which writes no depth, so a
wash drawn there erases every additive effect over the sky. Both hosts split the under
list (`screen_prim::split_backdrop`) and draw the backdrops in the scene pass
after the clear and before the first 3D draw: the native renderer's
`draw_screen_overlay_backdrop_runs`, the play page's `preSceneHook` on
`renderAssembled` (`play_screen_prim_backdrop_run_end` names the span).

The primitives are authored in the **PSX display space** (320x240), not the
window: every retail emitter clamps against `0x140`/`0xF0`, so the renderer
hands `build_geometry` that space and the overlay stretches over the whole
surface.

Fixed-point GTE math helpers (`q3.12` rotation, `q19.12` translation)
live in [`gte`](../../crates/render-kernels/src/gte.rs) - hosted wgpu-free in
`legaia-render-kernels` so the browser play page links the same arithmetic;
production rendering still uses f32
wgpu math, but the module is the single citation point for retail-correct
fixed-point arithmetic when re-targeting captured GTE traces.

## Landing a drawn frame back in VRAM

On the console the framebuffer *is* VRAM - the display area is a rect inside
the same 1024x512 halfword page textures are read from - so a primitive can
sample pixels the GPU drew moments earlier. The renderer only ever pushed
the software page *to* the GPU; [`vram_capture`](../../crates/render-kernels/src/vram_capture.rs)
(wgpu-free, in `legaia-render-kernels`) is the
missing direction. `blit_rgba_into_vram` quantises an RGBA8 readback to
BGR555 and writes it into a `psx_tim::Vram` rect, and
`Renderer::capture_into_vram` wires that to `capture_rgba`. The write lands
in the CPU-side page, so the capture is equally visible to `move_image`,
`region_has_data` and the VRAM parity oracle.

The quantisation is exact rather than approximate: the shaders' last stage
expands a 5-bit channel as `(c5 << 3) | (c5 >> 2)`, so `byte >> 3` recovers
`c5` for all 32 values. A capture at the native 320x240 is not resampled at
all; a window-sized frame is point-sampled down.

`FIELD_CAPTURE_ROWS` / `FIELD_CAPTURE_COLS` name the two 15-bpp rects the
transition's texture-page words decode to, each spanning VRAM columns
`320..=639` on its own row. Only **`FIELD_CAPTURE_COLS` is a capture
destination**: the rows rect is the intermediate the curtain's column pass
renders into every frame, and no style samples it from the capture.
Inside the columns page the frame lands four rows down
(`FIELD_CAPTURE_LAND`, retail's drawn-row-to-`v` offset) and the rows around
it are cleared to transparent (`FIELD_CAPTURE_CLEARS`), as the transition
init does
([where the capture lands](battle-stage-camera/intro.md#where-the-capture-lands-in-the-page)).

## The field ripple

`FUN_801D7EA0` (PROT 0897) is a frame-buffer effect, not geometry: for each
display row `i` in `4 .. 0xE4` it copies row `i` of the frame just drawn to the
scratch row `(0, 1)` with a `MoveImage`, clears the row near-black with a
`LINE_F2`, and draws the copy back as two one-row `POLY_FT4`s, `u 0 .. 255`
over `x_a .. x_b` and `u 255 .. 319` over `x_b .. x_c`, all in the OT layer the
script names (`2` at every site), so it warps whatever sorts deeper and leaves
the text over it alone. The extents follow the sine table
([world-map.md](world-map/render-dispatch.md#gate-arm-chain---fun_801d1344---fun_801d8258),
`world_map_horizon::emit_horizon`); the scene scripts that raise it are three
(`ropeway`, `rugi`, `uru`).

The port draws it as a pass of its own, `renderer/field_ripple.rs`:
`Renderer::set_field_ripple` takes the frame's rows (`World::field_ripple_rows`),
the 3D half then lands in an offscreen input, and one fullscreen draw writes
each pixel of the first 224 display rows from its own row of that input at the
column the band maps it to, black outside `x_a .. x_c`, onto the spatial post
chain's input or the presented frame. The screen layers and the text draw after
it. On the PSX native target a display pixel is a target pixel and the column
is the GPU's truncated `u`; a larger clean frame carries the same map through
the stage's scale. The page's `webgl-field-ripple.js` is the same pass over a
blit of its frame (`play_field_ripple_rows`). A frame with no rows takes no
extra pass, so every other scene's picture is unchanged.

## Field-to-battle transition emitter

`battle_intro` is the per-frame, per-style working-set
owner that stands between the (already live) transition state machine in
`engine-core` and the ordering table above. It seeds the selected style's
working set, advances it off the transition entity's own clock, and emits
`ScreenPrim`s plus the per-style fade. The emitter itself is wgpu-free and
lives in [`legaia-render-kernels`](../../crates/render-kernels/src/battle_intro.rs) - both hosts arm it -
and [`src/battle_intro.rs`](../../crates/engine-render/src/battle_intro.rs) here holds the
one renderer-bound wrapper, `update_field_capture`, which turns
`Renderer::capture_scene_rgba` output into the emitter's `land_capture_rgba` /
`refresh_captured_page` calls. The target it reads back is the caller's: the
play window hands it the frame it presents, screen layers and enhancement
passes included, less the transition's own primitives
([what the capture holds](battle-stage-camera/intro.md#what-the-capture-holds)).

All five styles tick and all five emit: `emit_particle_field` (both particle
arms) plus `emit_spinup_ring`, `emit_tile`, `emit_swirl_band`, and
`intro_quad_to_screen` for the curtain.

The curtain is the one with a second output. Its packet builder produces
screen-space corners, so there is no projection step to invent - but retail
draws its two passes into two different places. The column pass runs under a
`SetDrawArea(320, 0, 320, 240)` that the row pass then samples as texture pages
`0x105` / `0x108`, so the effect is a render-to-texture and only the row pass is
on screen. `compose_curtain_intermediate` rasterises the column quads into that
rect on the CPU each frame (there is no render-to-VRAM target for a
screen-space quad list), and the one-shot field capture goes into the *columns*
rect only. The tile shatter - the default random-encounter style - has all of
its inputs pinned too: the ten-face packet is `engine-vm`'s `tile_face_quads`,
the projection + accept chain is the FT4 handler's (`emit_tile`, with
`euler_rot_psx` as the `FUN_80026988` port), and the 4bpp shade page its side
faces sample is `field_char_textures` entry 0, re-landed in the transition's
cloned page at capture time.

Two retail nuances stay un-carried and are stated rather than hidden: the
dispatcher's depth-cue bank (the screen overlay has no channel for it) and the
frame-to-frame **accumulation** every style rides on - retail subtracts a small
constant from the display buffer instead of clearing, so its strips leave
fading trails where the port's leave black.

## GTE register-transfer + memory ops

Beyond the cop2 instruction set the [`gte`](../../crates/render-kernels/src/gte.rs) module ships
the four MIPS register-transfer ops (`MFC2` / `MTC2` / `CFC2` / `CTC2`)
and the two memory ops (`LWC2` / `SWC2`) so engines can replay a captured
GTE trace without re-deriving the cop2 register layout. `read_data` /
`write_data` map the 32 cop2 data registers (V0..V2 packed pairs, RGBC,
OTZ, IR0..IR3, SXY-FIFO push slot `SXYP`, SZ-FIFO entries, RGB-FIFO
entries, MAC0..MAC3, packed `IRGB` / `ORGB`, `LZCS` / `LZCR`) to typed
register fields; `read_ctrl` / `write_ctrl` handle the 32 control
registers. LWC2 / SWC2 thread through a `Cop2Mem` trait - `VecMem`
backs replay against captured RAM snapshots; `NullMem` is the default
for tests that don't exercise memory.

## Battle HUD pipeline

`battle_hud_draws_for(font, frame, pen)` produces a `BattleHudDraws` for the
in-battle HUD: a `text` list sampling the dialog-font atlas and a `sprites`
list sampling the resident system-UI atlas. The view types `HudSlotView` /
`HudPopupView` / `HudLogView` keep the renderer agnostic to engine-core /
engine-vm types (matches the existing `ShopRow` / `level_up_draws_for`
pattern).

The default surface is retail's, off the packet-pinned
`engine-ui::battle_chrome`: per-member roster panels (102x48 at `y 164`) at
rest, replaced for the acting member by the full-width active-actor bar at
`(8, 188)`, each carrying name / `HP` label + `cur` right-aligned + `max`
running forward / the same pair for `MP` - and **no gauge bar**. A top-left
plaque names the actor the frame belongs to, which is also the port's whole
monster readout since retail draws no monster gauge. Popups sit at slot_y - 16 (heal = green, crit = yellow, plain damage =
cyan; the heal colour serves the fatal-decision restore, which retail pushes,
and every other restore under the heal-numerals enhancement, which retail
throws silently); fade alpha multiplies into the text colour's alpha channel. Monster
rows, the LV / AP tail and the "ENCOUNTER!" banner are diagnostic-only,
behind `LEGAIA_DIAG_HUD`. Geometry provenance, including which retail table
the measurement falsified, is on
[`docs/subsystems/battle.md`](battle.md#the-drawn-surface).

HP and MP readouts are tinted by the **four-tier retail colour law**
(`hp_bar_color_index` / `mp_bar_color_index`, ports of FUN_800349EC /
FUN_80035EA8): danger at `cur <= max >> 2`, caution at `cur <= max >> 1` or any
active status flag, normal above that, and - HP only - a K.O. tier at zero. The
native window is the consumer: `engine-shell/.../window/hud.rs` calls this
builder for every battle frame from the `BattleHud` model that
`window/battle.rs::sync_battle_hud_rows` refreshes.

Column offsets are pinned, not guessed - the bar's and the panel's off the
display-list walk, the diagnostic row's off retail-dialog-font advances. A
disc-gated test walks all three sets against the real font, which is what
catches a field overrunning the next column.

## Menu chrome

`menu_window_chrome_draws_for(rects, dst_rect, origin, scale)` is the
reusable 9-slice bordered-window primitive shared by every faithful menu
panel. It composes the interior fill + border of an arbitrary
`(x, y, w, h)` stage rect from the resident system-UI atlas tiles
(`SaveMenuAtlasRects`, the same `PROT.DAT[0x018E0]` sprite sheet the save
screen builds). `scale_stage_text_draws(draws, origin, scale)` is its text
companion: it maps a menu's glyphs, laid out in 320×240 stage pixels, into
surface coordinates so text and frame stay locked at any window size. The
field pause menu and its sub-screens (status / spells / items / equip /
arts) route through both, framed by the play-window at the placement rects
documented in [`docs/subsystems/field-menu.md`](field-menu.md).

## Frame profiler

`profile` is an opt-in per-frame timing breakdown for `play-window`. It is
off by default and free when off (every entry point short-circuits on one
cached `bool`), so the instrumented call sites cost a predicted branch per
frame. Enable it with `LEGAIA_PROFILE=1`; a rolling one-second summary goes
to stderr:

```text
[profile] 1052.7 fps over 629 frames | frame avg  0.93ms p50  0.82 p99  3.49 \
  | draws 288+92 | tick 0.00 pose:actor 0.25 pose:prop 0.11 pose 0.01 \
    drawlist 0.02 acquire 0.08 uniforms 0.02 encode 0.33 submit 0.07 present 0.03
```

The stages carve the frame at the boundaries that matter: `tick` (world
sim), `pose:*` (per-frame mesh skinning + upload), `drawlist` (building the
scene draw list), then the renderer's own `acquire` (swapchain wait),
`uniforms` (per-draw uniform staging), `encode`, `submit` and `present`.
`draws N+M` is the scene's textured + untextured draw-call count, so the
`encode` cost is attributable per draw.
With SSAO on, `ssao` banks encoding its pre-pass and passes, which `encode`
then excludes.

Two companion knobs make it a repeatable benchmark:

| Env var | Effect |
|---|---|
| `LEGAIA_PROFILE=1` | Enable the breakdown. |
| `LEGAIA_PROFILE_FRAMES=N` | Print a final summary and exit after `N` frames. |
| `LEGAIA_VSYNC=off` | Configure the surface with an uncapped present mode. |
| `LEGAIA_PROFILE_SKIP=N` | Leave the first `N` frames out of the closing `[bench]` line. |

`scripts/ci/frame-bench.py` runs these over a fixed scene set
([`frame-bench.md`](../tooling/frame-bench.md)).

`LEGAIA_VSYNC=off` matters for measurement: with the default `AutoVsync`
the frame time is pinned to the display refresh interval and the whole cost
of a frame lands in `acquire`, so a vsync'd run reads the refresh rate
rather than the engine's own headroom.

**Skinned actors are memoised, not rebuilt.** A field NPC's ANM clip is a
short loop over a fixed set of poses, so the skinned mesh for a given
`(placement slot, clip frame)` is a constant. `play-window` skins and
uploads it on the first visit to that frame and reuses the GPU buffers
afterwards; the playhead still advances every frame, so the animation is
unchanged. Rebuilding it per frame instead - re-deriving identical vertex
bytes into freshly allocated GPU buffers - dominates the field frame in a
populated town. `LEGAIA_POSE_CACHE_VERIFY=1` re-checks the memo against the
live pose on every cache hit and logs any mismatch, which is what pins the
`(slot, frame)` key as non-aliasing.

**A rebuilt mesh writes over last frame's buffers.** A posed body, a live prop
and a morph are rebuilt into a mesh of the same size per frame. A buffer dropped
within two frames of its birth goes back to a pool
([`buffer_pool`](../../crates/engine-render/src/renderer/buffer_pool.rs)), and the
next mesh of its exact size takes it. A long-lived mesh frees its buffers as ever.

**A re-placed body writes over its own buffers, in one staged write.** A mesh
whose vertices move every frame and nothing else (a PSX-mode GTE placement)
keeps its buffers: `Renderer::rewrite_vram_mesh_positions` /
`rewrite_color_mesh_positions` pack its new vertex bytes into one frame-wide
staging buffer, written once and copied into each mesh on the frame's first
encoder. A queue write per mesh would cost the driver a fresh staging
allocation each.

**The shadow stage draws only what each light reaches.** A draw whose box lies
wholly outside a lamp's frustum writes no depth into that lamp's layer, so leaving
it out moves no shadow.

## Retail draw-decision kernels (reference ports)

A family of modules ports SCUS passes that *decide* what the draw path does
rather than emit geometry. Each is pure and unit-tested, and none is called by
a host: they carry `REPLACED-BY` naming the engine mechanism
that does the routine's job (or, for `battle_on_screen`, that nothing on the
disc references it).

- [`actor_bind`](../../crates/engine-scene/src/actor_bind.rs) (`FUN_80020f88`) - resolves an actor's
  mesh-pool index off its `.MAP` placement record (`rec[+0x10] + prefix`,
  the rule [`renderer.md`](renderer.md) records as
  replacing the falsified positional one) and reports whether a `0x9C`-byte
  render node must be allocated.
- [`battle_on_screen`](../../crates/render-kernels/src/battle_on_screen.rs) (`FUN_8005126C`) - re-anchors
  a battle sprite on its seat actor and tests the projected box's horizontal
  span against `[0, 0x140]`. Horizontal only: retail reads the X of two
  corners and no Y at all, which is what separates it from the rectangle
  probe `FUN_8001B73C`.
- [`mode_transition`](../../crates/engine-mode/src/mode_transition.rs) (`FUN_80016230`) - the
  mode-entry prologue: frame-pacing reset, the RAM-cached-overlay word-sum
  verdict, and the field snapshot a battle / cutscene / minigame mode is
  entered behind.
- [`contact_candidates`](../../crates/engine-field/src/contact_candidates.rs) (`FUN_801CF754`) - the field actor-contact
  **broad phase**, not a render cull: the per-frame candidate list (a
  `+/-0x180` window around the player, capped at `0x20`, falling back to the
  full actor walk when full) that the contact probe `FUN_801CFC40` reads.
  `REPLACED-BY` the engine's contact probes, which test every candidate
  directly; the retail-numbering reference stays here.

[`gte_trace`](../../crates/engine-render/src/gte_trace.rs) sits beside them as the harness rather than a
kernel: a deterministic record of the cop2 register state before and after
each op, so a captured GTE trace can be replayed against the `gte` module's
arithmetic.
