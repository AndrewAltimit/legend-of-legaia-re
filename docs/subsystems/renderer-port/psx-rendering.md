# Port renderer: PSX-style rendering and semi-transparency

Part of [the port's wgpu renderer](../renderer-port.md): the PSX rasterisation traits, the semi-transparency passes, the GPU's draw mode and dither parity.

The 3D mesh pipelines carry the PSX rasterisation traits below. Only three
of them - the GTE's register limits, vertex snap and dithering - are gated, by
`Renderer::set_psx_mode(true)` (off by default); the rest are unconditional,
and semi-transparency has its own switch. PSX mode also sets the
field's [draw order](link-order.md#the-field-sorts-by-each-primitives-link). The hosts run PSX mode on the
[native target](native-target.md), the frame drawn at the display's own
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
  ([renderer](../renderer/limits.md#whole-units-inside-the-limits)).
- Sub-pixel vertex snap ("vertex jitter"). Clip-space `x`/`y` are
  truncated onto the 320 x 240 stage's pixel grid (rows top-down), whatever
  scale the host draws the stage at - the GTE's `SX` / `SY` are an
  arithmetic-shift floor ([renderer](../renderer.md)). That gives the
  characteristic per-vertex shimmer on slow-moving geometry and puts each
  edge on retail's pixel boundary. The floor reads `PSX_SNAP_TIE_BIAS`, a
  1024th of a pixel, past the exact position on both hosts: a corner the
  engine places on a whole pixel (a sprite-arm quad's, retail's integer
  screen offset) keeps that pixel whichever side each host's float error
  lands ([host drift](../../tooling/host-drift.md#open-differences)).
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
  `(t5 * colour) >> 4` (`psx_modulate_gpu`; [shading](../shading.md#step-4-the-colour-word---why-raw-textures-look-darker-or-brighter)).
  Under the PCSX-Redux texel rule the dither and the Gouraud blend foreground
  take that emulator's table instead, an instrument for its captures
  ([retail-compare](../../tooling/retail-compare/divergence.md#a-pcsx-redux-frame-keeps-what-the-console-floors)).
- TSB / CBA flat shading per primitive. Texture page and CLUT base
  remain `@interpolate(flat)` so each triangle samples from the same
  page and palette, matching `GP0(0x24)` semantics.
- PSX texture blending - the lighting. Retail runs *no light source* on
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

## Semi-transparency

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
([renderer](../renderer/knobs-faithful.md#psx-mode-blends-at-the-gpus-5-bit-precision)). Blend draws depth-test (`LessEqual`) but don't write
depth, and run after all opaque scene draws. `blend_apply` is the CPU
mirror the blend-state mapping is unit-tested against.

Untextured prims are the exception. Untextured (`F*`/`G*`) ABE prims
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

<a id="the-gpu-carries-its-draw-mode"></a>

### Carried draw mode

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

[`ot_draw_state.py`](../../../scripts/pcsx-redux/ot_draw_state.py) walks each drawn
table of the retail save-state library carrying that state. Across `1215`
tables, of the `1385` untextured semi prims `65` carry an ABR the last `E1` does
not name, and all of them sit among a battle body's own packets while its colour
word forces semi-transparency (the near-camera pass `0x83000000`, the capture
fade): the body's textured prims carry the monster's TMD ABR `1` ORed with the
word's, and the body's untextured groups follow in that mode. A weapon trail's
`0x3B` bands blend by the carried mode too, as films of the arts show
([weapon trail](../battle-actor-rendering.md#weapon-trail-builder-fun_8005112c--fun_80048310--fun_800485bc)). Every other
untextured semi prim follows an `E1` or a textured prim at ABR `0`: the
overworld pointer (`world_map_display_map01_retail`), the screen washes and
fades.
No effect part inherits a mode, because no effect model of PROT `0871` or
`0898..=1100` holds an untextured face.

A battle body's untextured half. The body draw `FUN_80048A08` hands every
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
Songi). An after-image ghost draws its untextured half too, because the walk
`FUN_80049348` re-runs the body's whole draw: both hosts pose the half with the
ghost, raise ABE and ABR 1 on every blend word and take the colour to the
ghost's (`battle_draws::battle_ghost_color_mesh`, the page's
`play_battle_actor_ghost_color_*`). On a film of Songi's Hyper Attack
(`battle_retona_approach_m136_0a070708`) retail adds exactly `0x50/0x50/0x30`
and `0x40/0x40/0x20` there, his two ghosts' colours with no texel. Not modelled:
a shattering body's untextured half. The dispatcher never writes ABR into an untextured packet
(`apply_render_state_color` in `summon/part_draw.rs`), so the port's mode `0`
is the carried mode for each of them.

`E2` (texture window) and `E6` (mask bits) occur in no table. An `E1` that lowers
the dither bit comes ahead of the 2D chrome (the HUD's buckets `0..1`, the menu and
shop windows) and, on the overworld, in the farthest bucket of all: the sky band
[`FUN_801F73E4`](../world-map/terrain-placing.md#sky-band-fun_801f73e4) links its draw-mode packet
there with `dtd` clear, so every overworld frame draws undithered from its first
primitive. `World::frame_dither` answers no while the overworld shows.

The chrome's draw-mode packet heads the HUD's run, not bucket `1` itself: a packet linked into the
bucket after the HUD lands ahead of it and draws with the dither still up. The battle damage
popup is one (`FUN_801DF6B8` links its digits at `ot + 4` after the HUD, and
`battle_menu_rugi_barra_retail`'s table opens bucket `1` with the three digit `POLY_FT4`s, then
`0xE100001E`). The console dithers those digits, so the port marks them as drawn with the dither
up (`screen_prim::TPAGE_DITHER_UP`, set by `battle_numerals` on a quad at `POPUP_OT`) and they
take the blended-polygon dither that the bucket rule (`CHROME_OT_BUCKETS`) keeps off the rest of
the chrome. It shows only on a Mednafen capture, since PCSX-Redux leaves a flat textured polygon
undithered (`battle_gimard_tail_fire_a` / `_b`). A field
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
[end of a module line's load](../battle-stage-camera/frame-cost-cd.md#where-a-lines-clamp-ends)).

A draw can force semi-transparency on every prim. Retail's prim
dispatcher `FUN_80043390` reads the actor's colour word (`+0x74`) top byte as
primitive flags and ORs them into every packet it builds: bit 31 into the
command's semi-transparency bit (`0x80043510..0x8004351C`), bits 24..=25 into
each textured packet's texpage ABR (`0x80043504..0x8004350C`, OR'd at e.g.
`0x80044D44`). Field-VM `4C D6` writes that byte
([`script-vm-menuctrl.md`](../script-vm-menuctrl.md)). The port carries it as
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

Ordering mirrors the retail ordering table, at per-primitive
granularity. Every semi prim of every semi-carrying draw (textured and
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
([shading](../shading.md#step-6-semi-transparency)). In PSX mode the blend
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

A field actor's untextured half dithers by its packet kind on both hosts. The GPU dithers a
`POLY_G3` / `POLY_G4` whatever its corners hold, and one whose corners agree looks flat to the
shaders' derivative test, so the kind rides bit 12 of the fill's blend word
(`legaia_tmd::mesh::BLEND_GOURAUD_BIT`): the window's colour mesh takes it from its builder, the
page's hybrid actor mesh from `tag_hybrid_fill_packets`. Untagged, the page wrote Vahn's
one-colour trousers truncated where the window dithers them, one 5-bit level on every other
pixel of a posed party body. With the tag the two walks read `0.00%` of pixels apart at a zero
threshold (`lamp_walk`'s worst frame `0.02%`, `cave_walk`'s `0.01%`).

The screen-space pass dithers its polygons too. The GPU dithers a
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

A blended Gouraud polygon under a lowered dither bit has its own routine. Every
pixel goes through `getTextureTransColShadeX`, which works on the packed 15-bit word:
green and blue keep the fractions red drops, so a mode-2 subtrahend rounds up on those
two channels, and mode 0 halves the texel ahead of the modulate. A flat polygon takes
it only on a span's odd last pixel. The rule is the PCSX-Redux instrument's
(`pcsx_odd_pixel_foreground` in `blend_pass_color`); the console table, which the
browser page draws under, does not read it. Plasma Strike's vortex is the case.

A Gouraud quad linked with the 2D chrome sits behind the packet that lowers the
dither bit, so it carries `screen_prim::FLAG_CHROME` and neither table reaches it.
The slot machine's rules page is the case: its window is `POLY_GT4` marble tiles in
bucket `1` behind `0xE100001E`.

The dialogue window's fill raises the bit again. `FUN_8002C69C` links its own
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
