# Port renderer: widescreen

Part of [the port's wgpu renderer](../renderer-port.md): horizontal-plus widescreen, the cull widening and the window framing.

The PlayStation projects onto a 320x240 display. The port keeps that display as the
**stage**, the whole-scaled, centred 4:3 rect every 2D surface is laid out in
(`engine-ui::pause_menu::stage_transform`), and widens only the 3D view around it
(`legaia_engine_camera::widescreen`).

**Horizontal-plus.** `widened_scene_rect` grows the stage rect about its centre at the
stage's own height, to the chosen ratio or (*Match window*) to the surface's whole
width. The projection is the one retail-shaped `psx_camera::psx_projection` at the
rect's aspect. It scales clip X by `(4/3) / aspect`, so the pixel scale is the stage's
and a world point is drawn on the same surface pixel at every aspect. Every
stage-anchored overlay (a damage number, a name plate, the HUD's projected row)
therefore stays on what it points at, and a 4:3 view is the original matrix element for
element (`the_widened_projection_keeps_every_points_pixel`). The widened rect differs
from the stage's width by an even count, so its centre is the stage's to the pixel: 16:9
on 480 lines is 853.3 pixels, and a rect 853 wide put the whole view half a pixel aside
of the 4:3 one (Thunder Storm's fine beam texture read as a 23% difference in the twin
sweep).

**The 2D layer stays 4:3** under the *Original* UI layout, and is placed into the wide
frame by the other two ([UI layout presets](ui-layout-presets.md)). Text and sprite
overlays are already in surface pixels on the stage. The screen-primitive pass draws in
the widened viewport through `screen_prim::build_geometry_widened`. Every primitive
keeps its 4:3 place (NDC `x` divided by the widening), except that an untextured
primitive drawn to the display's edge (`screen_prim::reaches_display_edge`) reaches the
widened frame's edge instead. Two kinds qualify:

- a quad spanning the display (`0..=319` or `0..=320`: a fade, a wash, a flash, a tint,
  the cast wash's gradient bands);
- a fill in one flat colour that runs out to column `0` or `320` (the lantern darkness
  mask's side fills, `FUN_801E3894`, in `jiji` and `cave01`).

Both need a side lying on the edge. A full-width quad is a wash only with upright sides,
so a light pool seen from close up, its ring segments wider than the display, keeps its
shape (`widened_geometry_keeps_a_shape_wider_than_the_display_in_place`). A projected
shape's corner is on those columns only by chance, so moving geometry keeps its place,
and a shaded quad short of the full width is a shape. For example, an attached light's
gouraud fan (`FUN_801E3658`) has its apex on the light's centre, which is on column `0`
whenever the light is. Extended to the widened edge it drew long wedges out of Rim Elm's
Genesis tree glow in `town0b`
(`widened_geometry_keeps_a_light_pool_on_column_zero_in_place`).

A textured quad stays in the column, except the cast wash's scanline backdrop, a
256-texel row repeated across each line, which continues its pattern into the margins
(`cast_colour_wash::scanline_margin_strips`). The scene viewport's clear-colour fill
covers the widened rect. A frame grab into VRAM reads the 4:3 column, which under
horizontal-plus is the display.

**The battle-entry shatter.** The intro captures the widened view
(`Renderer::capture_view_rgba`, the page's canvas readback), and
`BattleIntro::land_capture_rgba_widened` writes its centred 4:3 column where retail's
capture goes, so every style samples the texels it samples at 4:3.

The tile shatter (the ordinary encounter's style) seeds up to twelve margin columns each
side (`battle_intro_tiles::seed_margin_tiles`) by the retail grid's rules (column step,
pivots, jitter, spin and delay per sub-style). It uses a separate random stream, so the
retail grid and the transition's draw count are untouched. The margin tiles sample two
pages of the transition's private VRAM clone the shatter never reads (`margin_tpage`:
`(704, 256)` and `(704, 0)`) and draw only in a widened view. The depth-cue off-screen
reject and the particle styles' corner bound take the view's edges.

The two particle fields (the scatter of a fight whose first monster is `0x4C`, `0x88` or
`0xB3`, and the spin-up of a flags-`0x80` fight) seed up to thirty margin columns each
side the same way (`battle_intro_particles::seed_margin_particles`). Each cell's
heading, velocity, delay and `v` follow the retail grid's rules. Its `texel_page` word
points into separate margin pages: the shatter's right one, and `(320, 0)` on the left,
since the shatter's left page is in the rect the particle styles keep their display
model in. They are integrated on the retail grid's clock and drawn only in a widened
view.

The trails draw from a model of the display nothing clears, which is the 320-pixel
column, so each margin keeps a separate display beside it
(`battle_intro::margin_display`): the captured margin at first, then the same buffer
pair, wash and patches as the column's. Without it the trails stopped on the column's
edge in a hard vertical line. A margin's display is `160` pixels wide, which covers a
view up to twice the width of 4:3; beyond that is the captured picture, dimmed by the
wash. The column's own model takes none of the margin patches. The curtain and the swirl
draw over the 4:3 column only.

The aspect (`4:3`, `16:9`, `16:10`, `21:9`, *Match window*) and the internal resolution
(*Window*, *Native* 240 lines, `2x`, `3x`, `4x`) are separate settings. A fixed scale
draws a `240 n`-line frame at the view's ratio (`widescreen::frame_target`: `426 x 240`
at 16:9) and magnifies it to the window; *Window* draws at the window's size. PSX mode
draws its native 240 lines at the view's ratio (`psx_target`). The vertex snap, the fill
rule and the dither are retail's at stage scale 1, and the GTE register limits clamp at
`-1024..1023`, wider than any widened display, so PSX mode and widescreen work together
and neither forces the other off.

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
interpolation](gpu-rules.md#the-gpus-own-interpolation)), which are written on the
target's own pixels.

The GTE's arithmetic stays retail's. The widened projection narrows clip `x` by `320`
over the stage's width, and `gte_stage_half_w()` (half the stage) reads it back as the
eye-space `x`. `IR1`, `SX` with its centre `160`, the register limits and the GPU's
polygon-size limit (`packet_sxy`, `prim_sxy`) are therefore the values the console
computes for the same point; only the step back to clip space spreads the screen over
the wider stage. A corner is drawn on the 4:3 stage's pixel plus the widening's half,
whole pixels throughout (`a_widened_stage_keeps_retails_screen_points_on_both_hosts`).
Read on the 4:3 screen, a widened frame's spans came out narrowed by the same factor, so
a primitive the console skips as past `1023` pixels drew.

With the 320-wide grid stretched over the wider target, or the stage left at the
target's corner under a pillarboxed shot, the corners were up to a third of the frame
off the pixels rebuilt from them and the extrapolated bytes clamped. Field and town
models drew a saturated colour per primitive, ground texels smeared along rows, and a
battle body lost its texture detail to flat patches (Tetsu's face without its eyes). A
phone's screen is always wider than 4:3, so the Android build showed it on every frame
of PSX mode; the desktop showed it only in a widened window.

The play page draws a widened PSX frame the same way: its 240-line canvas
at the view's ratio is a native target (`PlayView._psxWideStage`, staged as
the renderer's `psxWideStage` into `u_gte_sat.w` and `u_psx.z = 2`), with
the screen primitives' native centre and the flipped scene pass of the
320 x 240 canvas. Its pillarbox draws bars over a full-width frame, so it
has no inset stage.

A clean frame draws nothing on that grid, but its test for sheets past the
polygon-size limit measures spans in stage pixels, so it takes the stage's
width too, on both hosts (`psx_stage_width`, the page's
`TmdRenderer._stageWidth`). Measured against `320`, a sheet of `dohaty`'s mist
beside the lens read half as wide as it is and covered the picture in blocks.

**Culls.** Retail rejects what falls outside the 4:3 screen. A cull that only decides
what is drawn widens with the view; one that feeds game state, rand order or the
frame-cost model keeps its 4:3 result. The draw culls take the widening quantised to a
1/64 step (`widescreen::cull_widen`), so the window's integer-stage rect and the page's
even-width canvas crop alike:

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
- Fog sheets past the old edge. The pool still frees a sheet whose halves both leave the
  4:3 screen. A sheet freed for that reason alone joins `FogPool::margin`, a draw-only
  list that drifts, ages and leaves by the pool's own rules against a screen 320 stage
  pixels wider each side. The 4:3 frame has freed it and the pool has spawned another in
  its place, so none of it draws over the 4:3 column: the widened host cuts each margin
  sheet at the column's edges and draws only what lies beside them, its light ramped up
  from nothing at the edge to full 48 stage pixels out
  (`screen_passes::margin_sheet_pieces`). Drawn whole, or faded by the share of its
  width inside, a sheet that a turn or its drift brought back put a bright band over
  `retona` `P2[16]`'s sky that the 4:3 frame does not have. It uses no slot, draws no
  `rand()` and never reaches the quad count the frame-cost model prices; a widened host
  draws its sheets beside the pool's (`HostView::fog_prims_spanning`).
- Fog between two passes. The pool walks once a game frame and the smooth camera moves
  every vsync, so a widened host re-projects the sheets against the widened screen
  (`FogQuad::reproject`); against the 4:3 one the margins' fog blinked out on every
  other vsync of a walk. A sheet across the old edge keeps the half the 4:3 test leaves
  out (`FogPool::beside_quads`), drawn whole, so it does not end in a straight cut.
  After a camera cut the sheets are still the last shot's until the next pass, and such
  a half can be anywhere in the new one: past 32 stage pixels into the column it draws
  as a margin sheet does (`screen_passes::FOG_BESIDE_REACH`). Drawn whole, it put a
  white band across `retona` `P2[10]`'s sky on the first frame of a shot.
- Fog on the ground the view gains. The emitter chooses tiles of the 4:3 view's window
  alone, so past the old edge the fog thinned to a tenth. Each sheet the spawner places
  therefore adds a margin sheet on either side, one sampled rectangle on along the map
  axis nearer the view's sides (`FogPool::spawn_beside`): the rectangles tile the
  ground, so the margins get as many sheets per tile as the window, its cap included.
  They use a separate random stream. The walk-region box limits them as it limits the
  pool's, so fog still ends where the region does (`vell`'s left, `vozz`'s and `map03`'s
  right, both sides of `chitei2`'s corridor).

<a id="the-window-grows-across-the-line-of-sight"></a>

## Visible-tile window in widescreen

Some tile windows (op `0x46`) exist to hide things. `urudre1` `P2[2]` puts Vahn alone
among the stars by ending the window just behind him, `dolk` `P2[9]` makes the dark
round a Ra-Seru the same way, and `koin1b` `P2[5]` leaves out the potted palm between
the camera and the table. A wider view adds to the sides only, so the draw copy grows
there and keeps its depth (`CropFraming::Wide`, `field_view_window::wide_window`: the
tiles the view gains at the sides, turned onto the two axes by the camera's yaw). A
distance preset's own growth stays even and comes first. When the window was grown
evenly for the width as well, the room Vahn had left hung at the top of the stars and
the palm was in front of him.

A window grown along the map's axes is still a rectangle, and under a camera turned off
those axes its growth also moves the edge nearest the lens. In `vozz` `P2[17]` the ferns
the script keeps off the hatching Ra-Seru appeared over Vahn's legs, in `jagaroom`
stalactites crossed the shot, and in `retona` the cliffs round the Genesis Tree were in
front of the sky.

A widened view therefore has a guard (`ViewCells::column`, `WideColumn`): the window it
grew from and the camera's eye-space map, taken from the shot as the hosts draw it (the
live camera globals, `frame_step::scripted_view`, not the staged params a glide is still
moving toward). A cell, ground cell or actor that only the growth lets in draws only
when its box, from two tiles below the focus to six above, is wholly to one side of the
4:3 column (`EyeProjection::beside_column`). A ground quad is tested on its own corners
(`ViewCells::ground_quad_visible`), since a heightfield cell whose corner heights differ
is a cliff face. A decoration or placed object is tested over the tiles its placed
vertices are on, not its cell and cull radius (`CellKey::reach`,
`field_env::draw_reach`): `edbalden`'s hedge runs are placed objects whose radius-3 box
was beside the column while the hedge reached into it, and the credits' wide frame drew
a hedge the 4:3 frame does not. The margins fill and the column is the 4:3 frame; a cell
that straddles the column's edge stays out, as it does at 4:3.

Growth by whole tiles along two axes does not reach a wide view's corners when the
camera is turned off them. `bubu1` `P2[2]` had holes in its margins: a cliff, a wedge of
grass and a cell of water. The guard therefore also admits a cell or actor past the
grown window that is level with the picture's edge: moved sideways across the shot, at
its own depth, to the column's edge (`EyeProjection::at_column_edge`), it is on a cell
in the 4:3 window. A window that ends short of the column's edge, as the ones that hide
things do, admits nothing this way.

The floor continues past an edge of the window (`wide_ground_window`), under the same
guard. A grown ground cell draws only where every cell from it to the 4:3 window draws
(`field_ground::crop_indices`, `ViewCells::ground_toward_window`). Without that
condition the guard left out a cell that straddles the column's edge, and a cliff behind
such a cell hung in `retona` `P2[10]`'s sky as a slab with a strip of sky under it. A
cell the map has no quad for breaks no run, and level floor needs none. A level cell
across the column's edge draws too where it adjoins the 4:3 window and is no higher than
the focus: left out, it is a hole at the 4:3 edge that a wide view shows whole. The
overworld keeps the even growth with retail's far edge.

## Other passes

**The field ripple.** The row warp of `ropeway`, `rugi` and `uru`
([the field ripple](../renderer-port.md#the-field-ripple)) continues each row's two
slopes to the view's edges. When it was limited to the column, the column swayed between
two still margins with black slivers where a row fell short.

**Skies that end inside the wide view.** `opurud`'s sky is a dome round the
village, and its opening shot films from outside it, about `8800` units off
the dome's centre against a radius of `6900`. The dome's outline then falls
inside the widened picture, with the clear colour past it. The kernel
`render-kernels::sky_fill` continues the picture there: it reflects the frame's
sky shells in the vertical plane through the eye and the outline, so the part
past the outline mirrors the part before it and the two meet without a step.

- A shell is a dome or a flat upright panel of 1900 by 1200 units or more
  (`scene_assembly::sky_shell`); `son`'s sky is a panel 2560 units square.
- All the shells of a frame share one plane a side. `opurud` hangs one dome in
  front of another, and two planes left a tile of horizon between them.
- The outline is where most rows of the picture's edge end. A row that crosses
  the dome's lower rim ends anywhere, and is left out.
- A dome narrows to its crown. A picture that includes the crown, as `taiku`'s first
  view of the Floating Castle does, has rows at its top that end sooner, and the
  reflection leaves a notch there. One more reflection, in the plane of the soonest of
  those ends, is drawn behind it.
- The reflections draw behind the whole frame, then the unreflected shells behind those,
  each in its own far layer (`pin_to_far_bucket_layer`, the page's `farLayer`). The
  unreflected shells fill in for the panels the polygon-size limit skips past the 4:3
  picture.
- A 4:3 view, the PSX mode and the overworld draw none of it.

**The foot of a dome sky.** `dohaty`'s opaque sky ends level with the sea, and the
sea ends short of it. Between them the disc draws one more ring: the sky mirrored,
fading to black, blended over what lies behind. Retail's view hides it behind the
tower. From the *Far* camera the ring blends over the clear colour and reads as a
black band along the horizon, so `sky_fill::sky_feet` puts the mirrored dome itself
behind the ring, in the level plane the opaque faces end at.

- It draws from a distance preset, at any shape, and never in PSX mode. A shot at
  retail's distance keeps only the disc's ring, as in `korout`'s dark water.
- A dome without a blended ring gets no such mirrored dome. Anything dark under it
  belongs to the scene, such as the doorway in `ropeway2`'s pyramid.
- The eye has to be above that plane, and the scene has to clear to a dark colour. A
  scene that clears to a sky colour ends its picture in it on purpose.

**A battle's mist ribbon.** The mist round an arena is a ring of upright panels
that face inward. A camera backed out past the ring sees the near ones from
behind, and retail's `NCLIP` drops them, so the mist ends in a hard vertical
edge that a 4:3 picture leaves outside and a wide one shows (`rikuroa`). On a
clean view wider than 4:3 `scene_host::backdrop_ribbon_fade` thins each panel
out by how squarely it faces the eye, to nothing where the next one drops. A
camera inside the ring changes nothing, and neither does a mirrored second copy,
which draws both its sides.

**A cast's screen wash.** Some casts wash the picture with a flat ring of one colour,
square to the lens and only a little larger than the 4:3 picture. Jedo's flash spans
columns `-21..341`, and a wide view showed its edges as a bar on each side. On a clean
wide view `effect_draws::widen_screen_washes` grows such a ring about its own centre on
both hosts. It takes only a ring of a single colour that covers every corner of the 4:3
picture; anything smaller, tilted or shaded is an object in the scene. Zora's tunnel
(Dark Typhoon) is one of these. It only just fills the 4:3 picture, so on a 16:9 or 21:9
view its rim shows on both sides, against black through the cast and against the red
wash at its end.

**A tunnel's mouth.** Gimard's fire tunnel and the disc behind Horn are flat rings
square to the lens, lit at the outer rim, whose rim is just past the corners of the 4:3
picture. A wide view showed the rim at both sides, with nothing beyond it.
`effect_draws::carry_ring_past_rim` adds a copy of the ring turned inside out about that
rim, so the texture continues without a seam; the ring is not changed. Two conditions
limit it. The rim has to be one closed loop round the picture, which leaves out a spray
of loose shards. The hole has to be at most `0.78` of the rim, which leaves out a
shockwave: a thin band that grows across the screen until it has left it (Vera, Iota,
Gilium).

Iota's vortex is two textured discs on one plane, a hexagon and a decagon, and Swordie's
wash is an octagon of the same kind. A disc has no hole to turn out, so its bands past a
fifth of the way to the rim (`DISC_BAND`) are continued instead, in the rim's colour. A
disc that falls off to black at the rim, or has no bands, ends where the game ends it.
Both hosts take the copy from the same function.

A plane square to the lens recedes toward the sides of a wide view, where the battle
stage's shell curves in. At 21:9 the shell's foot was in front of Swordie's wash as a
dark wedge at the right edge. When a frame has one continued sheet, its faces outside
the 4:3 picture therefore come nearer (`effect_draws::bring_margin_faces_nearer`), each
whole and along its own view rays, so they cover the same pixels. Sheets that share a
plane, as Iota's do, keep it.

**The battle ground under the lens.** The console's polygon-size limit skips a tile
that spans the eye. On a low camera (Swordie's close shot) those tiles lie past the
4:3 picture, and a wide view showed their place black in the lower corners. A clean
battle frame keeps every tile of the ground grid; the near plane cuts it.

**Swordie's split sheet.** The cast opens on two opaque grey panels that cut the 320x224
picture along a slash and fall apart. A wide view showed the battlefield beside them,
and any clean view showed it on the sixteen lines below them.
`cast_swordie::swordie_split_margins` extends each panel's outer side and foot past the
retail frame, and `swordie_streak_margin` extends the slash with them. All of it is
outside the 320x224 picture, so the retail frame is the same.

**The overworld's sea.** A kingdom's ground ends with its `128 x 128` cells, and a 21:9
map display reaches past them at the eastern coast. Where a line's outermost cell is
open sea, `engine-scene::sea_apron` repeats the line's last four cells outward for 24
more, so the sea continues. The mesh takes the extra cells when the scene loads, unless
the session is pinned to the original game.

**The overworld's sky under a distance preset.** Retail's sky band is 128 rows placed at
the horizon point of the camera, and the terrain covers its foot. The *Far* and
*Farther* camera draw the terrain from an eye pulled back in depth, so the band is
placed from that eye too (`world_map_sky::sky_band_spanning`). Placed from retail's own
eye it was ten rows high at *Far*, and a line of the clear colour ran between `map03`'s
sea and sky. From *Farther* the map's edge is lower than the band reaches, so its last
row is repeated down behind the terrain (`screen_prim::sky_band_foot_prims`). At
retail's distance neither applies.

**Open ground past a town.** Some maps end their open ground with flat sheets
laid off the floor grid: Rim Elm's grass east of its wall is one sheet of
`512 x 1792` units, and the river town (`bubu1`, `bubu2`) backs its south bank
with three. A 4:3 picture stays inside them. A wide one shows the clear colour
past their ends, and in the gap between Rim Elm's wall and its sheet.
`engine-scene::ground_sheet` repeats such a sheet round the piece of floor grid
it borders:

- A sheet is flat, fills its own rectangle, measures at least `512` units a
  side, and lies off the grid within eight cells of it. A room's floor lies on the grid, so it is never treated as one.
- Every other copy is mirrored, so the baked shading matches at each seam. A mirrored copy draws with the reflected `NCLIP` side.
- The copies draw in a far layer behind the whole frame, so they cover the clear
  colour and nothing the map draws.
- They end at water. A flat translucent sheet past one end of the ground (Rim
  Elm's sea) blends over whatever is behind it, and grass there turned the sea
  green. The last copy is stretched to the water's edge and slopes down to it.
- The water runs on as well (`GroundSheets::water_copies`). Rim Elm's sea is four
  translucent sheets, `5632 x 2302` units together, and the shot of the town from the air
  sees past their right end. The whole of it is repeated along the coast and out to sea,
  blended as the authored sheets are and in the same far layer. A copy meets the
  authored water edge to edge and never lies over it. Water counts when its sheets lie
  at one height, fill one rectangle and end a repeated sheet's ground.
- Only the sheets beside the ground under the camera's focus, or within eight
  cells of it, are repeated. A room elsewhere on the same map keeps its black
  surround.
- A 4:3 view, the PSX mode and the overworld draw none of them.

**Open ground on the floor grid.** A map lays its places side by side on one `128 x 128`
grid, and a forest or a bank ends where its cells do. Retail's picture stops short of
that edge; a wide one showed the ground cut off on a straight or stepped line with the
clear colour beyond (`suimon`, `vell`, `vozz`, `retona`, `deene`).
`engine-scene::ground_apron` extends each row of such a piece for up to 24 cells,
mirrored about its last cell and level with it:

- A piece is open ground when it has at least `400` cells joined edge to edge and fills
  55% of the rectangle round it (`keikoku`'s bent canyons fill 56%). Room floors have
  under `200`, and a cave's passages leave most of their rectangle empty.
- The scene must clear to a colour. Maps shown to their edge have one near their
  ground's (`(8, 8, 8)` in the forests, `(168, 168, 176)` in `suimon`); rooms and
  halls clear to black and keep their black surround. Two scenes of open ground clear
  to black too and are named (`GROUND_UNDER_BLACK`): `opdeene`, the opening's forest,
  is `deene`'s map and sets no colour, and `concend`'s rock stands under a dome of sky
  whose foot a wide view sees past.
- Where that colour is near black (no channel over `16`), the piece also runs on
  for 12 rows past its near and far ends, and the corners and notches of its
  outline are filled, with the one-cell gaps the map leaves under its trees. A
  cell repeats the ground nearest to it along its row or its column. A larger
  gap inside a piece is a pit or a stream and stays. Under a light clear colour
  the ground keeps its horizon, as `suimon`'s does beside the castle.
- The ends draw only in a shot that looks down over the whole picture (the top edge
  falls at least `0.15` per unit forward). `retona`'s Genesis Tree is shot lower, with
  mountains and sky behind the ground, and only its sides are extended.
- A clear colour with its blue at least 24 over its red is a sky, and the ground ends in
  it. The Sky Gardens (`teien`, `edteien`) are 400 cells of lawn behind a wall; when
  they were extended, the lawn stuck out over the wall as a shelf of grass in the air.
  A piece that reaches column 0 or 127 of the grid is the exception
  (`cut_by_the_grid`): the size of the map ends it, so it is extended under a sky as
  well. `geremi`'s plain stops at column 0 beside its western houses, where the wide
  view showed a wedge of the clear colour.
- Only the piece under the camera's focus is continued, a side row stops where it meets
  another piece, and the cells draw in the ground's far bucket, under everything the map
  draws. Past the walk region's box the ground crop takes the neighbouring pieces away,
  and the ends' apron covers their cells there.
- The piece's own columns past the walk region's box draw with it. The ground crop ends
  at that box, and `vozz`'s western forest has four columns outside it, so with the
  apron alone there was a gap between it and the ground it continues.
- A 4:3 view, the PSX mode, the overworld and a session pinned to the original game draw
  none of it.

Some scenes are left as authored. `son`'s gaps show its dark blue clear colour between
the rocks and read as sky; the caves of `retona` and `deene` are surrounded by near
black and read as darkness; `balden`'s street ends in a small black corner under a black
clear colour.

**Ground before the camera.** Retail draws no ground outside the walk region, and its
picture ends before the region does. The *Far* camera sees past it: `uru2`'s grass goes on
for some rows south of the region its entrance stands in, and the picture ended there in a
black strip. `field_view_window::near_ground` adds the piece's own cells past the sides of
the region that face the camera, up to 24 cells out. It needs a camera further back than
retail's or turned from it, not a wide view, and never applies to a scripted shot, to PSX
mode or to a session pinned to the original game.

Where the grid itself ends just beyond, as it does a few steps south of the entrances of
`uru` and `uru2`, the ground carries on past its first row. Both clear to black, so both are
named as open ground beside `concend`.

**A backdrop that ends.** `suimon`'s mountains are one flat upright panel `4480` units wide,
behind the meadow on either side of the castle gate, and a wide view reaches past its right
end. `ground_sheet` repeats such a panel past both ends, every other copy mirrored, in the
far layer its ground sheets use. A panel counts when it is at least `3000` units wide and
`512` high and stands within eight cells of the edge of an open piece of ground. No other
field scene's terrain has one.

The evening sky behind the Soren camp in the ending (`edson`) is also one panel, `3040` units
wide and `2304` high, and an actor carries it. A 4:3 picture stops just inside its ends; a
wide one showed the blue clear colour on both sides. `ground_sheet::backdrop_sides` mirrors
such a panel once past each end, before the actor's own transform, in the same far layer. An
actor's panel counts when it is at least `2560` units wide and `2048` high.

**The dark round the tree pit.** Rim Elm's Genesis Tree pit is a set of its own on the
town's map, with a skirt of black faces round its wall. A wide or pulled-back view sees past
the skirt to the clear colour, which is the town's blue sky. While the camera looks down
into the pit the frame clears to black (`engine-scene::pit_surround`). A shot that has the
sky in it keeps the sky's colour.

Some rooms end just past the old edge as well (`balden2`, `bylon`, `dolk2`, `nilboa2`,
`rayman`, `retock`, `rugi`, `koin4`, `kor4`). Their authored geometry stops there, so
the margins show the clear colour beyond it. A fit computed from the scene box does not
help: every one of those rooms ends inside its own box, so the projected box always
reaches the view's edges. The margins stay as authored.

**Pillarbox cutscenes** (off by default): while a script owns the field shot
(`engine-screens::view_frame::cutscene_pillarboxed`, the occlusion fade's script
conditions) the 3D rect eases to the stage over ten frames
(`widescreen::pillarbox_rect`) and back after. The play page eases black bars over the
canvas's side margins instead; under horizontal-plus the column between them is the same
4:3 view.

**Before a game starts.** The frame has the chosen shape from the first logo on, and a
change to the Aspect or UI layout row, a resize or fullscreen shows on the next frame.
The publisher logos, the title, the New Game rules screen and the movies have only 4:3
art: they are drawn whole in the stage, with black beside them. PROKION's exit wash is a
flat fill over the display, so a widened frame takes it edge to edge
(`boot_logos::publisher_logo_wash_rect`). On the page these screens run before any
`PlayView` exists; `legaiaFrontEndShape` (`play-app.js`) shapes the canvases for them by
the view's own rule, so the canvas a game starts on is the one its title had.

**The two hosts.** The page sizes its canvas through
`widescreen::page_canvas` (the runtime's `view_canvas_size`), the rule the
window's frame target follows; the host-parity test
(`window::geometry::widescreen_host_parity`) pins the projection aspect, the
cull widening, the screen-reject margin and the tile framing equal for every
aspect. One framing differs by design: a fixed shape wider than the window
stops at the window's edges natively and is letterboxed on the page.
*Match window* stops at 32:9 on both.

## When the view is 4:3

`OptionsState::pin_retail` (`--retail`, the page's No enhancements box) pins 4:3. A scripted run (`--screenshot`, and every retail-compare, film and capture child) draws 4:3 unless `--aspect` names a ratio, and an automated browser holds the page at 4:3 unless its URL names `?aspect=`. The simulation never reads the view: the same pad script yields the same world traces at 4:3 and 21:9.

## Cost

The view is one wider viewport: more fragments, and the widened culls draw the geometry
that falls in the margins. Per frame on the host, the rect and the widening are a few
float operations, and the screen-primitive pass divides each vertex's `x` once. The
battle intro ticks up to 384 margin tiles beside the retail grid's 256 and writes the
two margin pages once. The fog pool steps its margin sheets (at most 80) after its own
walk.
