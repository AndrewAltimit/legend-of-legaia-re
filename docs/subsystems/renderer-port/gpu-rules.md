# Port renderer: the GPU's line walk, interpolation and register floors

Part of [the port's wgpu renderer](../renderer-port.md): the line walk, the GPU's interpolation, far-arm fans, floored registers, flagged colour words and what each mode still leaves.

<a id="the-gpus-line-walk"></a>

## Lines

The GPU draws a line packet (GP0 `0x40..=0x5F`) between two whole-pixel endpoints, one
pixel a step along the longer axis, both ends lit. The screen primitives are quads, so
PSX mode replaces a line with the runs of each row it lights, each a one-row flat quad
(`render-kernels::gpu_line`); a semi-transparent line blends each of its pixels once.
There are two rules for stepping the minor axis, and they differ only where the ideal
line crosses a pixel boundary exactly half way:

- the console's fixed-point walk orders the ends left to right, steps the
  delta over the longer extent in 32.32 with the division rounded away from
  zero, and starts half a pixel in, so a tie rounds toward the far end and a
  zero-length line lights its pixel. This is the rule the accuracy emulators
  document from hardware tests; no console capture in the corpus pins it;
- PCSX-Redux's software GPU (`drawSoftwareLineFlat` in its `soft.cc`) runs a midpoint
  Bresenham per octant that keeps the row on a tie and draws nothing for a zero-length
  line. The port uses it where it reproduces that emulator's captures, as it uses its
  span rules (`ui_tint::truncated_rows`). Its clip leaves the stage's last column and
  row, `319` and `223`, out of a sloped line (`639` on the slot machine's display,
  `LineRule::PcsxReduxWide`).

The two also disagree on a line that is too long. The console draws nothing once a line
spans `1024` pixels across or `512` down. PCSX-Redux (`CheckCoordL`) skips one only when
it spans more than that and its smaller coordinate on that axis is negative, so a long
line that starts on the screen is drawn. Deadly Rain links such a streak, `(-179, 817)`
to `(68, 53)`, on one pass against Lucifer, and the recording shows it.

The slot machine's paylines use it on the 640-wide display
([paylines](../minigame-slot-machine.md#the-paylines-are-3d-lines---fun_801d3380)).
Their diagonals cross a row boundary half way at step 177 of 354, so the two rules
differ by one pixel on each.

A Gouraud line (`0x50..=0x5F`) steps its colour one step a pixel along the same walk
(`gpu_line::shaded_line_pixels`), and the two rules differ again:

- the console keeps each channel in 20.12 fixed point, starting from the first point's
  value plus one half. The step is the colour delta over the longer extent truncated
  toward zero, and the pixel is dithered when the draw mode's dither is up;
- PCSX-Redux (`drawSoftwareLineShade` and its four octant loops) keeps 8.16 from the
  first value, truncated, and writes the pixel undithered. A sloped line it walks right
  to left is turned round with both colours set to the second point's
  (`rgb0 = rgb1; ...; rgb1 = rgb0;`), so it draws flat in that colour; an axis line
  keeps its gradient.

PSX mode replaces each run of a row and colour with one quad
(`gpu_line::shaded_line_run_quads`), a Gouraud one under the console's rule so the
renderer dithers it. Deadly Rain's streaks (`cast_rain::rain_line_prims`) and both
fishing lines (`engine-ui::fishing::line::fishing_line_prims`) draw through it; the
hosts pass the walk to the composer (`screen_layers::line_walk`), and the clean stage
keeps a one-pixel quad along each line.

The other line packets retail builds, by the code byte stored at a packet's
`+7` or the word at `+4` (a sweep over `SCUS_942.54` and every overlay; a
packet whose code is copied from a table would not show):

| Builder | Where | Code | Draws |
|---|---|---|---|
| `FUN_801D3380` | slot machine (PROT 0975) | `0x43` | the five paylines |
| `FUN_801F7B88` | Slippery summon (PROT 0920) | `0x53` | Deadly Rain's streaks (`render-kernels::cast_rain`) |
| `FUN_801D7EA0` | field (PROT 0897) | `0x40` | the field ripple's row clear ([the field ripple](../renderer-port.md#the-field-ripple)) |
| `FUN_801E7448` | field (PROT 0897) | `0x40` | a grey cross under the debug top view |
| `FUN_801D26CC` | fishing (PROT 0972) | `0x50` | the fishing line, fish to rod tip |
| `FUN_801D5298` | fishing (PROT 0972) | `0x50` | the line a landed fish hangs from |
| `FUN_8001CE34` / `FUN_8001CCFC` | `SCUS_942.54` | `0x40` | dev 3D and 2D lines; no live caller |

The PsyQ `SetLineF2` .. `SetLineG4` helpers in `SCUS_942.54` have no caller, and no
builder makes a polyline. The paylines, the rain and the fishing lines draw through the
walk. The world map's scanline is a full-width horizontal line, where the two rules
agree. No host draws its emitter's batch, because the scripts that arm it run in field
scenes, where the port does not keep their words
([`world-map.md`](../world-map/render-dispatch.md#fun_801d7ea0---world-map-poly_ft4-batch-emitter-832-bytes)).
The debug cross and the dev helpers have no live caller.

<a id="the-gpus-own-interpolation"></a>

## Interpolation

On the native target a fragment does not use the host's interpolated UV and colour. The
vertex stage passes down the primitive's corners in whole stage pixels. The fragment
extrapolates its varying to those corners, which gives the packet's own bytes, and runs
the GPU's integer rule from there (`psx_interp.rs`, `gpuInterp` on the page): each
gradient is a 12-bit quotient truncated toward zero, stepped from one corner's value
plus one half. About a hundredth of a frame's pixels depend on that truncation. Under
the PCSX-Redux rule the same corners run that emulator's 16.16 edge and row steps, and a
flat textured quad its outline walk, in integers too.

Three more rules apply with it:

- the depth cue runs on the corner colours, as `DPCS` does, and the GPU interpolates the
  result. A corner on or behind the eye reads the cue at depth zero, so a draw whose
  object has one `IR0` word (the battle backdrop's `+0x78`, an actor's tint) keeps it
  over a packet the GTE's `SX` / `SY` clamp folded, as retail's leaf loads that word for
  every packet ahead of `DPCS` (`lwc2` into `IR0` at `0x80044F5C` in `FUN_80044DC8`);
- a quad whose two halves face opposite ways is drawn whole, since retail links
  the packet when either half faces the eye;
- a ground cell's corners come from its flat reference with the mesh's
  depth-test sink (`GROUND_SINK`) taken back out, through the ground emitter's own
  arithmetic.

The window's 2D primitives (`ScreenPrim`) run it too: each quad passes its whole packet
to the fragment (`screen_prim::QuadPacket`). A blended untextured Gouraud quad has its
own draw mode, which keeps the dither up in the chrome buckets as well: the attached
lights (`0xE100023E`), the credits' fade bands (`0xE1000255`).

Under the console rule a pixel on a quad's shared edge `v1`-`v2` goes to the half the
GPU's fill rule gives it. A triangle fills its left and top edges and leaves its right
and bottom ones, so the shared pixel is drawn by the half to its right, or below it on a
level edge (`overlay_tie_second` in the overlay shader, `gpuFragment` on the play page).
The halves step their own truncated gradients from their own corners, and where the
plane is at a half texel on that edge they read neighbouring texels.

A battle popup digit the pop ramp has scaled is an example. It draws `24` texels over
`18` pixels, so at nine across and nine down both `U` and `V` are `11.5`, on the
diagonal. `battle_gimard_tail_fire_b`'s pixels `(237, 41)` and `(256, 41)` are those
two, and they match retail's on the second half. No Mednafen still falls under the rule.
A PCSX-Redux still keeps that emulator's own walk: a quad it splits is drawn as two
halves over the packet's box, each keeping the pixels its own triangle walk fills
(`FLAG_HALVES_BOXED`), and a flat textured one is walked by its outline. The mesh pass's
quads (`prim_tri_at`) still give a shared pixel to the first half.

Three quirks exist only in PCSX-Redux. That emulator writes an undithered opaque Gouraud
texture two pixels at a time (`drawPoly3TGEx4i`) and passes each pair's colours down in
one `int16_t`, so the second pixel takes the first's colour (`prim_colour_rule`).

The port does not reproduce the second. The emulator's truncated colour gradient can end
a fade to black one step under zero. Its overflow test (`r & 0x7fffff00` in
`getTextureTransColShadeXDither`) then reads the negative sum over a black pixel as too
large and writes full brightness. Rolling Combo's additive fades leave such isolated
yellow, red and white pixels on the black stage. Whether a pixel overflows depends on
the pixel beneath it, which the blend state cannot test, and the console saturates
correctly. The port leaves those pixels black.

The third is in its 8-bit quad loop. A flat textured quad on an 8-bit page draws two
pixels at a time too, and where the drawn span is odd, the last pixel reads the `V` one
step past its own (`posY + difY` in `drawPoly4TEx8` and `drawPoly4TEx8_S`; the 4-bit,
direct-colour and triangle loops read the pixel's own). The sky panels of the outdoor
battle stages are such quads, so their last column, often the screen's column `319`,
takes the next texel row wherever `V` is about to turn (`quad_walk_page_uv`).

<a id="a-far-arm-fan-is-two-triangles"></a>

## Far-arm fans

Every rule above reads the primitive's corner record. The record comes from the
primitive plan (`prim_near_reject::prim_corner_plan`), which takes two triangles sharing
an edge as one `GT4` in packet order: corners `v0 v1 v2 v3`, halves `(v0, v1, v2)` and
`(v1, v3, v2)`. The far arm (`FUN_8002735C`, the draw path of a node with `+0x42`
raised, [what a raised node draws](../renderer/mesh-leaf.md#what-a-raised-0x42-draws))
links a kept quad as two `GT3` packets fanned on `v0`-`v3`, each in its own bucket.
`object_effect::far_arm_mesh` emits that fan on shared corners, so the plan records it
in outline order.

The console rule (`prim_tri_at`) tests a point against the outline edge `v1`-`v2`. On
such a record it interpolates the fan's second triangle over the first one's corners,
with its third corner's UV and colour extrapolated and clamped to a byte, and links the
pair at one `AVSZ4` depth. Under the PCSX-Redux rule the quad then reads as folded, the
widening margins (`pcsx_edge_margin`) point inward, and the shared edges of abutting
quads open into one-pixel gaps and double rows. Re-ordering the fan into a
packet-ordered `GT4` closes the seams, but that emulator's quad size limit, which
retail's two `GT3`s never meet, then drops a floor slab.

PSX mode therefore gives each fan triangle corners of its own
(`object_effect::set_fan_triangles_apart`, which both hosts raise with the mode), so
each interpolates, links, walks, size-limits and widens as the `GT3` it is. Clean output
keeps the shared fan, whose near reject and mean-depth order also read the record.

The arm's winding test is an `NCLIP` over the first three corners as `RTPT` wrote them, in
whole pixels, and a negative area drops the quad. `far_arm_node_mesh` takes the test on
the same whole pixels where the node is placed through the GTE. On unrounded
corners a far, nearly edge-on side of Stone Circle's pillars passed the test that retail's
rounded corners fail, and drew a one-pixel sliver.

<a id="an-objects-registers-are-floored-on-the-cpu"></a>

## Register rounding

Retail floors three times before a vertex reaches the GTE: `MulMatrix` (`FUN_8005B3A8`)
floors each entry of camera times object to q3.12, and `MVMVA` floors the camera's and
then the object's translation to whole units. An `f32` clip matrix cannot represent the
value those floors read, so a translation just under a whole unit came out one high and
the object was drawn up to half a pixel off.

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

The two walks also build the rotation differently. An actor's `RT` is the camera
matrix times its one Euler matrix (`FUN_80026988`). A decoration cell has no matrix of
its own: the walk turns the loaded camera matrix about `X`, `Y` and `Z` in turn (`jal`
to `0x800461A4`, `0x8004629C`, `0x8004638C` at `0x801F77AC..0x801F77DC`), each turn a
product floored to q3.12. A cell turned about one axis reads the same either way; a
leaning one can differ by a few units of an entry, a pixel on some corners
(`tunnela_room_99_22`'s rock). The kernel reads the three angles back out of the cell's
matrix. Two trios build one matrix and it takes the one that leans less; at a quarter
turn of `Y` the angles do not separate and the cell keeps the single product.

The field, the overworld (a scripted shot over it is a `1x` frame like the field's), the
dance hall, the Baka duel and the fishing pond draw this way, on the play page too. Each
frame the page asks `play_render_gte_camera` for the frame's words, and each draw
`play_gte_draw_matrix` for the rebuilt matrix (the same kernel call). Its vertex stage
reads that as `u_gte_mvp` with the integer `MVMVA` (`gteMvmva`) and the focus and eye
words (`u_gte_focus`, `u_gte_eye`). The page asks for each distinct draw matrix once a
frame (a memo over `play_gte_draw_matrix`).

A draw under the camera takes registers of its own. An instanced run has them per
instance (`u_gte_inst`, an RGBA32F row an instance, read by `gl_InstanceID`), so it
still draws as one call. A frame drawn by entry gives each placement a link base of its
own; an instance keeps its link word above its cue mode (`a_inst_m3.w`), so the run
still forms. Consecutive field-FX parts of one shape merge the same way into one mesh.
Each part's registers and model are in its row (`u_gte_draw` 3, the row
`gl_VertexID / u_part_verts`), so the overworld's river mist, 32 parts, draws as one
opaque and one blend call.

A field move-VM part or draw-kind-4 node, which the page otherwise bakes into its
world-space effect stream, keeps its own frame and model under the camera
(`play_field_fx_part_*`), as the window's field-FX pass draws each part through
`fx_cam * model`. The dance hall and the Baka duel, which the page draws through its
single-mesh path, take the frame's registers there (the venue camera, the duel camera).
The page draws the hall in raw world coordinates (`play_mg_dance_origin`,
`play_mg_dance_venue_vp_world`), as the window bakes it, since a frame re-based on the
dancer's spawn floors the camera translation differently.

An NPC's rotation is retail's table pair (`placement_rotation`, `FUN_80026988`) on both
hosts, tilted or not. A float yaw falls between the table's entries, so the window's
draw then kept the `f32` matrix while the page's took registers.

<a id="a-flagged-colour-word-raises-the-cues-low-bit"></a>

## Depth-cue low bit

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

<a id="what-the-clean-rasteriser-leaves-on-a-retail-frame"></a>

## Remaining differences of the clean rasteriser

Off PSX mode the engine draws every vertex at its exact sub-pixel position. Retail's are
truncated, so against a capture the clean frame's texture content sits about half a
stage pixel right, and its rows match. The vertex positions themselves agree with the
census. Matched against the packets on a state's own ordering tables
(`draw-family-diff.py`'s per-triangle file), the engine's corners sit `+0.5` from
retail's integer ones on both axes, the truncation's mean, on a card-boot state and a
played-forward one alike, and the HUD lines up exactly. The horizontal half pixel
remains once the scanline's texel row is accounted for: a reference rasteriser over the
retail packets matches both emulators' frames with coverage on the integer pixel and the
texel taken at the pixel centre along the row and at the row itself across it.

PSX mode removes it: on the retail field states the offset falls to
`+0.04` stage pixels on `kor5_field_card_boot` (`+0.56` clean), `+0.23` on
`doman_field_card_boot` (`+1.39`) and `+0.17` on `conc_field_card_boot`
(`+1.00`), the block score rising or holding, and the battle states score the
same in both modes.

<a id="what-psx-mode-still-leaves"></a>

## Remaining differences in PSX mode

At a window-sized target PSX mode is not a uniform gain over the clean rasteriser. The
field states mostly rise, while thin geometry drops: a hit spark's spikes
(`battle_melee_hit_spark`), a cast's ice shards (`nivora_duel_mid_blazing_slash`). The
host covers a pixel wherever the snapped triangle crosses one of its framebuffer sample
points, a supersample of the stage pixel, while the GPU tests one point per stage pixel.
The [native target](native-target.md) solves this, and the retail-compare image channel
scores PSX mode only on it
([retail-compare](../../tooling/retail-compare.md#the-image-channel)).

Discarding fragments at the window-sized target cannot reproduce the GPU's rule. A
fragment can test the stage pixel's own point with the fill rule's tie break, but the
host only rasterises the part of a stage pixel inside each triangle. Where an edge
crosses a stage pixel, the triangle that should own the pixel has fragments on its own
side only, and the test drops the other side's fragments, so every diagonal shared edge
cracks.
