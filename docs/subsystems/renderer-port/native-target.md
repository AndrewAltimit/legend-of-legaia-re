# Port renderer: the native target

Part of [the port's wgpu renderer](../renderer-port.md): drawing every pass at the display's own 320 x 240 and magnifying it.

`Renderer::set_native_resolution(Some((320, 240)))` draws every pass of a
frame - the 3D scene, the composited screen primitives, the text and sprite
overlays, the fades - into an offscreen texture the size of the PSX display
([`native_target`](../../../crates/engine-render/src/renderer/native_target.rs)),
and presents it on the largest rect of its shape the window holds: a
nearest-neighbour blit where that is a whole scale, the sharp-bilinear pass
where it is not (`display_filter::present_plan`). While it is on, `Renderer::surface_size` is
the native size, so every host lays its 2D out at stage scale 1 without
knowing the window is larger (`Renderer::presented_size` is the window's), and
`capture_rgba` reads back the native frame itself. The browser page does the
same with its canvases: PSX rasterisation gives the GL canvas and the overlay
canvas a `320 x 240` backing store and lets the browser magnify them with
`image-rendering: pixelated`, or, between two whole scales, through its own
sharp-bilinear pass (`_psxFrameBetweenSteps` in
[`play-view-frame.js`](../../../site/js/play-view-frame.js)). Magnified by a
fraction with nearest sampling, a stage pixel would come out two or three
device pixels wide by turns.

In widescreen the target keeps the display's `240` lines and widens to the
view's ratio (`widescreen::psx_target`: `320 x 240` at 4:3, `426 x 240` at
16:9), so the vertex snap, fill rule and dither stay retail's at stage scale 1
while the horizontal-plus view shows more of the scene. The vertex stages read
the stage's real width, not the console's `320`. A 4:3 view is the retail frame
the image channel scores.

The target follows the display retail runs. The slot machine runs a 640-wide
display ([`minigame-slot-machine.md`](../minigame-slot-machine.md#the-display-is-640-wide)),
so while it is up the window's PSX frame is `640 x 240`
(`minigame_hud::display_width`, `Renderer::set_screen_display_width`): the screen
primitives are authored in its pixels, the stage and scene rects stand down, and
the blit lays the frame out as the 4:3 picture the display shows, each pixel half
as wide as it is tall. The play page sizes its canvas the same way
(`play_screen_display_width`). Off PSX mode the stage stays 320 wide.

A display filter replaces the blit ([display filter](enhancements-filters.md#display-filter-enhancement-not-retail));
the capture still reads the native frame itself.

Retail's persisting battle frames (`set_frame_persist`) stay a PSX-mode
behaviour: a fixed render scale's target clears every frame as the window's
own does.

## Fitting the window

A clean frame draws at the window's own size, and the picture reaches the
window's edges at every size. The 2D surfaces are laid out on a stage at a
whole scale (`pause_menu::stage_transform`), which a 1080-line window does not
hold: 320x240 fits it 4.5 times. `layout_size_for` names the **layout** for such
a window, its shape with the stage at the nearest whole step (`1706 x 960` for
`1920 x 1080`), and `Renderer::set_layout_size` maps that layout onto the
whole window:

- `Renderer::surface_size` is the layout, so hosts place text, sprites and
  the scene viewport as on a window of that size. `window_to_frame` converts the pointer position back through the same mapping.
- The 3D viewport is converted to window pixels and the 3D passes rasterise
  there, at full resolution.
- The 2D quads are magnified by the odd fraction (1.125 here). Each carries
  its texel bounds, and the shader averages the texels under a window pixel
  (`boxed_texel` in the text shader, `smooth_texel` in the screen-primitive
  one): every texel keeps its width, a pixel on a boundary takes a share of
  both sides, and nothing bleeds in from the next sprite of the atlas. Quads
  that share an edge share its position, so tiled windows show no seam.
- A window the stage fits whole has no layout of its own and draws the texels
  unfiltered, byte for byte as before.

Drawing the text at 5x and shrinking the frame, and drawing at 4x and
stretching it, both soften every glyph edge: a whole frame resampled once has
no texel grid to hold on to. The direct draw keeps edges as sharp as at a
whole step.

| Window | Layout | Stage scale | Picture |
|---|---|---|---|
| 1366x768 | 1280x720 | 3.2 | whole window |
| 1600x900 | 1706x960 | 3.75 | whole window |
| 1920x1080 | 1706x960 | 4.5 | whole window |
| 1920x1200 | - | 5 | whole window |
| 2560x1080 | 2276x960 | 4.5 | whole window |
| 2560x1440, 3440x1440 | - | 6 | whole window |
| 3840x2160 | - | 9 | whole window |

That is *Match window*. A fixed aspect fills the largest rect of its shape
(16:9 is all of 1920x1080, 4:3 is 1440x1080 with black at the sides), and a
window narrower than 4:3 keeps black above and below. *Pixel-exact scaling*
(`OptionsState::integer_scale`) sets no layout and holds every present to a
whole scale, black around it: 960 lines on a 1080-line window.

The page's context has MSAA, which cannot change after creation and which WebGL
cannot turn off on the canvas's framebuffer. So a PSX frame on the page draws into
a single-sample framebuffer of its own
([`webgl-psx-target.js`](../../../site/js/webgl-psx-target.js)) and is copied to the
canvas once: "the screen" is that framebuffer until the frame ends, reads inside
the frame included. On the canvas itself the fill rule below would not hold, since
a polygon edge resolves to a blend of partly covered samples. The native renderer
is single-sample throughout, and the page's enhanced mode keeps its MSAA
(but for [one driver path](../../tooling/host-drift/host-pair.md#black-copies-of-a-multisampled-canvas)).
The scene program samples its UV, Gouraud colour and corner weights at the
centroid (`centroid` on `v_uv_pw`, `v_affine_w`, `v_flat_rgba_pw`,
`v_prim_bary_pw` in [`webgl-shaders.js`](../../../site/js/webgl-shaders.js)): an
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
(`ScreenPrimPass.drawRuns` in [`play-app.js`](../../../site/js/play-app.js)) and the
scene pass (`TmdRenderer.sceneFlip` in
[`webgl-tmd-assembled-scene.js`](../../../site/js/webgl-tmd-assembled-scene.js), a
`FrameFlip` from [`webgl-psx-target.js`](../../../site/js/webgl-psx-target.js)). The
scene pass's vertex stage mirrors y after every rule that places a corner
(`u_flip_y` in [`webgl-shaders.js`](../../../site/js/webgl-shaders.js)), and its
fragment stage reads the window position, the facing and the dither row the right
way up (`fragCoord`, `frontFacing`); the copy carries depth both ways, so the
passes after it test against the scene's depth. Ambient occlusion resolves onto
the frame between two flipped halves. A frame drawn the right way up (a copy the
driver refuses, or `window.__psxFlipScene=false` for a comparison) falls back to
lifting the primitive a sixteenth of a row (`PSX_NATIVE_TIE_ROWS`), the smallest
step its sub-pixel grid keeps, with the UV and the Gouraud colour read that much
lower again; that settles flat edges only
([host drift](../../tooling/host-drift.md#the-host-pair-run)).

At stage scale 1 PSX mode rasterises the GPU's way, which no fragment trick
at a window-sized target could. The snapped vertices move half a stage pixel
down and right (`psx_native_centre`, PSX mode's `psx_params.z = 2`), so the
host's pixel centre is the integer point the GPU tests a pixel at, and at that point the host's top-left rule matches the GPU's fill rule: coverage is whole stage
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
([retail-compare](../../tooling/retail-compare.md#the-image-channel)).

That GPU's rows also cover other pixels than the console's. It steps along each edge in 16.16 fixed point from the corner's whole `x` and fills `[left >> 16, (right >>
16) - 1]` on every row (`src/gpu/soft/soft.cc`, the `drawPoly*` row loops:
`xmin = m_leftX >> 16`, `xmax = (m_rightX >> 16) - 1`), so pixel `j` is drawn
when `left < j + 1 <= right` - the console's test at the integer point
`j + 1`, with the tie on the other side. An edge on a whole pixel (a snapped
corner's own column) covers the same pixels either way; a slanted edge's row
starts and ends one pixel further left. Its rows are the console's
(`m_yMin = y1`, `m_yMax = y3 - 1`). Under the rule the snapped vertex moves a
hair under half a stage pixel left instead of half a pixel right
(`psx_native_centre_rule`), so the host's pixel centre is at that point.
The span also starts from the left edge's own `U` / `V` and steps a whole
pixel per pixel (`posX = m_leftU`, `posX += difX`), so pixel `j` takes the
value at `j + fract(left)`: the fragment finds its row's left edge back along
the row from its barycentric weights (`PCSX_SPAN_PROBE`) and samples there,
stopping `PSX_ROW_EDGE_MARGIN` inside the triangle, so a left-edge pixel reads the texel at the edge. `koin3_disco_king_points_box` shows it: a dance-hall
beam's left edge maps the bright first row of its strip texture
(`V = 0x40`), which the capture draws as a solid one-pixel line one column
left of where the console's rule puts the beam's first pixel.

One row loop keeps a pixel the rule drops: an opaque flat-shaded textured
triangle on a 4- or 8-bit page (`drawPoly3TEx4` / `drawPoly3TEx8`, the path
without semi-transparency or the mask test) fills `xmax = right >> 16`, less
one only where that leaves a pixel, so a row whose edges meet in one pixel
paints it. A body's edge-on triangles show as hairlines, except on column `0`:
the depth-cued leaves' off-screen test ([`FUN_80044798`](../renderer/dispatch.md#off-screen-reject))
drops a packet whose every `SX <= 0`, so a cued draw's hairline there is never sent
(`tri_past_left_edge`). Three kinds of body keep it, because no such leaf writes
their packets: an uncued one (at cue weight `0` it draws through bank 0), one whose
object effect is raised (the table renderer `FUN_8002735C`) and a shattered one
(`FUN_80029888`). The last two carry `TSB_RUNTIME_PACKET_BIT`. `s9E`'s creature is
the worked case: its triangle `(-18, 175)`, `(-12, 135)`, `(0, 117)` shows its one
pixel on column `0`. Every other polygon
path - flat, Gouraud, textured or not, semi-transparent or not, the 15-bit
pages, the `POLY_FT4` drawn by its outline - fills `(right >> 16) - 1`; sprites and
fills are whole rectangles.

No sample point draws that row, nor the pixel a truncated edge quotient adds where
the exact edge meets a whole pixel. A battle or field frame under the instrument
therefore draws each primitive a hair wide (`pcsx_edge_margin`, an opaque `FT3` over its
whole box) and the fragment keeps the pixels the integer walk fills
(`pcsx_tri_span`, `quad_walk_span`). A field frame links each primitive at its own
entry as a battle frame does, and the host's sample point drew a slanted wall
seam a pixel off its walk every few rows: `rayman2_field_door_hop` reads `.9945`
without the walk's spans and `.9998` with them.

A corner another corner of the packet stands on is one corner of that outline. The ring
builder `FUN_80028158` writes each slice of a disc as a quad with its apex twice (a
battle body's ground shadow, a subtractive `GT4` fan), and the vertex stage finds a
vertex's margin by the first corner at its position, so both copies take one margin:
the corner's own, out along the edges to the nearest corners that stand elsewhere. With
the margin of a zero-length edge instead, the apex stood a hair inside the slice and the
host never offered the far half of the walk's top row, nor the pixels the walks of two
slices both fill on their shared edge: `battle_item_target_gaza2_retail` lost `58` shadow
pixels that way.

A sharp corner has to move much further than the margin for its two edges to move by the
margin. The lone corner of a split quad moves the whole way, up to 8 pixels: held to half a
pixel, the thin rays of Horn's summon (`s9C`) lose the pixels the stepped edge adds along
their length. Four kinds of corner are held to half a pixel:

- The two corners a quad's halves share carry the cut between the halves with them.
- On a folded quad the outside of the outline is the inside of one half, so a longer move
  shrinks that half. `s8F` read a colour step low at `(44, 194)` that way.
- A triangle's colours are read back off the host's plane, a step off once its tip moves
  that far. A quad has its packet's colours (below).
- A quad closed to a triangle, two of its corners in one place.

A margin only approximates the walk, so a battle frame does not rely on it for a primitive
the emulator walks as triangles. The vertex stage stretches each half until its host
triangle holds the whole packet box (`pcsx_half_corner`, `pcsx_halves_apart`), and the
fragment keeps the pixels of its own half's walk (`tri_span_has`). The host then offers
every walked pixel once per half, whatever the primitive's shape: a ray closed to a
triangle, a folded quad, a sliver a pixel wide. A blended pixel that both walks fill takes
both layers, as the emulator's two triangles do. The margin remains for field frames.

The walk also decides which half of a split quad paints a pixel. PCSX-Redux draws
a Gouraud or untextured quad's second half `(v1, v3, v2)` first and its first half
`(v0, v1, v2)` over it (`drawPoly4TGEx4`, `drawPolyShade4`), and each half's
truncated walk puts the shared edge a hair off the exact one. A pixel the first
half's walk fills takes that half's texel and colour, whichever side of the exact
edge its sample point lies (`prim_tri_walked`): on a battle ground cell or a body's
quad the other half's plane read a texel or a colour step apart, an isolated pixel
on the diagonal.

<a id="a-colour-stepped-below-zero"></a>
A Gouraud span starts from its left edge's colour, which the truncated edge puts up to a pixel
outside the packet, so at a sliver's end a channel can step below zero or above `255`. The console
saturates it. PCSX-Redux does not: a negative channel over black is stored at full, and over
anything else it loses a step. The comparison look draws those
pixels as the emulator does (`renderer::pcsx_wrap`, `prim_raw`), and the looks a player sees
saturate as the console does. This one rule covers most of the scattered pixels on thin rays.

The pixel can also reach the host from the other half's triangle alone. The widened
halves overlap a hair, and at a quad's tip (a battle ground cell's right corner) only
the second half's host triangle offers the pixel the first half's walk paints. Its
fragment then has the first half's corners but its own plane, and extrapolated to the
corner that plane does not hold it read the texel beside retail's. A split quad
therefore stages its four corner UVs (`quad_split_known`, the normal lane the `POLY_FT4` drawn by its outline uses), and such a fragment takes them whole. A fragment whose
plane does not read them back keeps its plane's, which a draw whose vertex stage moves
its UVs needs.
`battle_target_cursor_rugi_slippery_retail` reads `14` differing pixels with it.

A fragment exactly on the shared edge weighs neither lone corner, so its host triangle
is unknown and it takes the packet's corners too. The packet's values are used only where
the two shared corners read back from the fragment's plane as the packet holds them, and
the host snaps a corner to `1/256` of a pixel. On a sliver one pixel wide the plane runs
tens of texels a pixel, so those corners read back a texel or two off. The guard allows
that error in proportion to the gradient (`PCSX_EDGE_MARGIN`). Without it, the edge
of a body's sliver quad takes a texel from outside the quad: a red pixel on a black
edge in `noaru_songi_genocidal_cannon`.

The packet colour has the same tip. A crossed fragment's own colour plane, extrapolated
to the corner its host triangle lacks, can land a step off the packet's corner, so a
split quad also stages its four corner colours (in the flat-ref lane's second half,
which nothing reads on a mesh with no flat refs) and the vertex stage cues each at its
own corner as it cues its vertex's (`split_quad_corner_colours`). The fragment packs them
beside its winding verdict, the stage having no free location left, and a crossed
fragment interpolates the walked half from them (`split_quad_colour`), under the same
guard the UVs take. A fragment of the walked half itself takes them too, once its third
corner passes the guard: a ray's plane runs its whole colour across a pixel, and read off
that plane the frames of `garmel_zeto_pre_big_wave__56` had a pixel one step bright.
Its corner UVs take the same rule.

A walk-ground cell can also be bent: simple, but with one corner inside the triangle of
the other three. PCSX-Redux walks a flat quad's left and right chains
(`setupSectionsFlatTextured4`), which pass the inner corner by, so it fills the whole
triangle where the two halves stop at that corner. The vertex stage stands the cell's first
half on the triangle, wound as the two halves are together, and collapses the second
(`ground_cell_walk_corners`, `ground_cell_bent`). `map01`'s near hill foots on such a cell in
`map01_tree_revival_cutscene`. The rule is the emulator's, not the console's, and applies
under its instrument alone.

A folded quad, whose halves face opposite ways on screen, overlaps itself, and both
halves lie on one side of the shared edge, so no side test says which half a pixel is
of. A fragment there interpolates over the half its own host triangle is
(`fragment_tri`): read off the other half's corners, extrapolated from its own plane, a
whole triangle of a walk-ground cell sits a 5-bit step off. The console draws the halves
in turn, the second over the first, so a walk-ground cell's first half gives way where
the second covers it (`folded_cell_covered`); another mesh's folded quad keeps the depth
test's order there, since its second half can hold clear texels. PCSX-Redux draws the second first, so under its rule
an opaque pixel both walks fill is the first half's, unless its texel is clear there; a
blended one takes both, each in its own colour, the first half's last. The index list
holds the halves the other way round, so on a folded textured quad drawn apart each host
triangle stands for the other half (`apart_swapped`): averaged in list order, the edges of
the rays of `s8B` came out at half their red. An untextured one still blends in list order.
A pixel of the widened host triangle that neither
half's walk fills is not drawn, as on an unfolded quad (`winding_dropped`): a battle
ground's horizon cells fold, and the hair they kept was a pixel or two on most battle stills.

The same loops blend a flat packet in pixel pairs and, where a span is odd, its last
pixel alone (`getTextureTransColShade`). That routine leaves green and blue in place
in the 15-bit word, so mode 3's shift and mode 2's subtraction keep fractions the pair
routine drops, and its mode 0 halves the texel ahead of the modulate
(`pcsx_odd_pixel_foreground`). The composited screen quads a field frame links
into the same table take the rule too (`blend_out` in the screen overlay): an
actor's drop shadow is four mode-0 `POLY_FT4` cells, and the last pixel of each
odd row read a step brighter than the capture where the pair's average stood in
for `(B >> 1) + ((t5 >> 1) * c8 >> 7)`.

A thin Gouraud sliver over black can leave a white or full-channel pixel in a
capture that no console draws. PCSX-Redux steps the colour from the span's edge, and at a
sliver's end the interpolated channel can stand a hair under zero; `>> 16` makes it `-1`.
Over a black background the blend's sum then stays negative, and the saturation test
(`& 0x7fffff00`) reads it as an overflow and stores `31` (`getTextureTransColShadeXDither`).
The console starts its colours half a step up. The rule does not copy the pixels: they are
the remainder of `s9C` and the isolated white dots of the Songi casts.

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
which matches the port's frame to the pixel; the capture's walk fills `0 -> 3 -> 1 ->
2` and the grass covers the top tenth of the screen. Under the rule each corner
of a flat quad stands in for the one whose slot it takes in the walk's outline,
wound as the packet's first triangle is (`quad_walk_outline_corner`), so the
two triangles cover the walk's polygon and the fragment reads the walk's UV.
The console draws neither: its first triangle spans `2047` columns and the
polygon-size limit skips it. The stand-in runs in battle frames only. On the
field it lifts `map03_field_door_hop` (`1.000`) but opens black holes
in `concend_field_door_hop` and `vozz_field_card_boot` that the captures do not
show, in passes that test the winding of each face; how the walk meets the field's
winding test is not read yet.

A walk-ground cell takes the stand-in on every frame. Its emitter judges the whole cell and not a
face, so no winding test meets it. On the overworld a mountain's foot is a row of such cells seen
near edge-on, and they fold (`(51, 7)`, `(76, 16)`, `(58, 11)`, `(78, -7)` in
`map01_field_door_hop`'s table). On the packet's own corners the host never offered part of the
pixels the walk fills. Its fragment reads the cell's UV plane at the corners the host had
(`ground_cell_host_at`). `map01_field_door_hop` reads `.9985` with the rule and `.9854` without,
and `map01_tree_revival_cutscene` `.9917` and `.9664`. This is PCSX-Redux's raster, which only the
capture instrument follows; the console's two triangles are what the play hosts draw. Grade
`capture`.

The rule also applies to the screen overlay's flat textured quads: lightning, effect
ribbons and the other packets a cast builds in screen space. Their vertices cover the packet's bounding box, and the fragment stage keeps only the pixels in the walk (`FLAG_WALK_BOXED`,
`overlay_walked`). A twisted segment of a bolt, drawn as two triangles, blends twice where they overlap and leaves gaps where neither reaches. The films of Ozma's `0xA0`
and Viguro's `0x87` read `exact` `.9999` and `1.0000` by the walk, `.9996` and
`.9997` by triangles. Grade `capture`.

The same holds for a quad that stands nearly edge-on. A body's small faces often
land with one half of no area, or with halves that face opposite ways, and the
walk fills pixels there that neither triangle holds, however wide it is drawn. An
opaque body hides it, since another face covers the pixel. An after-image does
not: its faces add, so each lost pixel is a layer too dark. In a battle frame the
quad's four vertices therefore cover the packet's box, as an opaque triangle's
three do, so the host offers every pixel once and the fragment keeps the walk's
(`pcsx_quad_boxed`, `quad_walk_covers`). The box is wound as the packet's first
half with an area.

The winding test on such a quad is its leaf's. A Gouraud group's leaf keeps a quad
on a half of no area, whichever way the other half faces (`bltz` / `bgtz` at
`0x80045A38..0x80045A6C`); a flat group's wants a half that faces the eye
(`blez` / `bgez` at `0x80044E78..0x80044EAC`). Both reach the GPU as `POLY_FT4` under
handler bank 2, which the after-image walk and the near-camera ghosts draw through,
so a Gouraud group's quad keeps `TSB_GOURAUD_BIT` beside the flat tag there
(`battle_body_blend::apply_flat_bank`). On the console's rules both hosts keep it by that
bit alone (`gt4_half_edge_on`). With the loose test on every flat quad,
Hurricane Kick's close-up held a sliver of some `700` pixels that retail drops. Super Tempest's ghost frame at vsync `755` differed from retail's in
`284` pixels without the box and in `7` with it, and Multi Cutter's panel matches.

With this rule, a fragment on a triangle's top edge samples exactly on that edge, where `V` equals the corner's value. The host's interpolation lands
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
corners share one `V` (an effect beam sampling a two-texel strip) puts every fragment exactly on a texel boundary, and the page's `uv * w / w` landed a hair under it where
the window's `linear` varying holds the corners' value: the page read the row
above on part of the primitive ([host drift](../../tooling/host-drift/open-differences.md#a-texel-tie-in-the-clean-frame)).

The composited screen primitives take the same pixel centre and texel bias
on the native target: a sprite drawn one texel per pixel samples the same
texels either way, and a scaled quad - an ending vignette's photo shrunk to
a corner - samples the GPU's.
Under the PCSX-Redux rule they take no half-texel bias. That emulator rasterises a flat `POLY_FT4` as one shape, starting from the left edge's `U` / `V` at the first column and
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
left edge's own values beside `U` / `V` (`cR1 = m_leftR`, `cR1 += difR`), so pixel `j` also takes the colour at `j + fract(left)`, and under the rule the
fragment's packet colour moves back along its row by the texel's distance
(`pcsx_span_colour`, `pcsx_span_back`). On a steep ramp the host's own
centre is a whole step of colour further right. Rogue Flame's rays are the
case: each is two `GT4`s bright on their shared edge and black on the outer
ones, under an additive blend, and at the host's centre every ray drew one
to two pixels off along both sides
(`battle_rugi_rogue_rogue_flame_mid_cast` `.988` against `.996`).
