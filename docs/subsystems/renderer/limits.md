# Renderer: the GPU and GTE limits

Part of [the renderer](../renderer.md): the GPU polygon-size limit, whole units inside the limits and the GTE's register limits.

## The GPU polygon-size limit

The prim leaves hand the GPU the GTE's `SXY` with no clip of their own, and the GPU
skips any polygon whose corners lie more than `1023` pixels apart horizontally or `511`
vertically. A corner just in front of the eye, or behind it, projects far off screen:
`RTPS` divides by `SZ` saturated at `0` with its quotient capped at `0x1FFFF` (`H / SZ`
at most `2`), and `SX` / `SY` saturate to `-0x400..=0x3FF`. In battle that removes the
primitives of a body whose limbs reach past the camera, for example in a summon close-up
that puts a monster between the eye and the caster.

Both hosts run the span test in the same vertex stage as the near reject
(`prim_near_reject::gpu_span_rejected`, the WGSL `prim_sxy` and the GLSL `primSxy`). It
is active in battle and on the field (`camera_frame::prim_gpu_span_h`: the battle
camera's `H = 256`, the field camera's own `_DAT_8007B6F4`, passed in the enable
component of the parameters). A split quad is dropped only when both halves exceed the
limit. The 2D quads take the same limit (`screen_prim::gpu_wrap_packets`): Turning
Laser's glow has the corners `(183, 130)`, `(185, 130)`, `(-1024, 1023)` and
`(-1022, 1023)` on one pass, and retail shows none of it.

The limit applies to the corners as the GTE wrote them, so the span test applies the
GTE's register limits to them first (`prim_near_reject::gte_screen_offset`): `IR1` /
`IR2` saturated to `-0x8000..=0x7FFF` and `SZ` to `0..=0xFFFF` ahead of the divide, then
`SX` / `SY`. The `IR2` cap lowers a corner that is far above the eye, so its primitive
can pass a limit that its unsaturated projection would fail.

`vozz`'s backdrop trunks are an example (`POLY_GT4`, CLUT `0x77C2`, `10349` units tall).
On `battle_vozz_viguro_thunder_break_mid_cast` the nearest trunk's top is at
`IR2 = -40216`. Without saturation that would put it `527` rows above its foot, past
both the console's limit and PCSX-Redux's, and the trunk would be dropped. The GTE
writes `-0x8000`, which puts the corner at `y = -303`, `432` rows up, and both GPUs draw
it: retail's tables have it at `-278` and `-280` on the RAM's two poses. Grade
`disassembly` (the GTE's limits, the GPU's) + `capture` (the tables).

A PCSX-Redux capture runs its own limit instead, which drops both more and less than the
console's. Its software GPU measures a corner pair only from a corner whose coordinate
is negative (`SoftRenderer::checkCoord3` / `checkCoord4`), and one such pair past
`1024 x 512` rejects a whole quad, where the console skips the one triangle; a primitive
with no negative coordinate is drawn at any size. `rikuroa_field_card_walk` shows both.
It leaves out a near wall quad whose halves span `513` and `443` rows (a corner at
`y = -26`). It draws the floor quad beside it, corners `(109, 286)`, `(-29, 887)`,
`(31, 194)` and `(-285, 487)`, whose halves span `693` rows with no negative `y`, as the
light wedge in the frame's bottom-left; the console would skip both halves.

When the port reproduces a PCSX-Redux state it uses that rule in place of the console's,
beside the emulator's texel rule (`PsxTexelRule::PcsxRedux`, `pcsx_quad_rejected` /
`pcsx_tri_rejected` in the WGSL). The sign tests read the packet's own screen frame, Y
down; the vertex stage's offsets are Y up and are flipped first. Read in the Y-up frame,
the floor quad's `y = 887` corner tested as negative and the wedge was dropped.

The same emulator fills a flat quad by walking its outline, so a quad the GTE's screen
clamp twisted covers a different shape there than the console's triangles do. The
backdrop panel of `balden_devil_pump_pre_multi_cutter`'s far shot is an example: a
raster of retail's own table by triangles matches the port's frame where the capture
shows grass across the sky. When the port reproduces a battle capture, it covers such a
quad as that walk does ([renderer-port](../renderer-port/native-target.md)).

On the field the console rule keeps `rim_elm_queen_bee_battle`'s frame clear: its camera
is beside a decoration rock whose near face projects past the span. The dance hall
applies the same rule to its baked hall on the CPU
([`minigame-dance.md`](../minigame-dance.md#the-camera-keyframe-track)).

<a id="clean-and-enhanced-frames-keep-the-long-primitives"></a>

### Limit outside PSX mode

The limit belongs to the console's hardware, and clean rasterisation is not bound by it.
A frame without the PSX snap skips an oversize half only when the half is an artefact
that the limit keeps off a retail screen (`prim_near_reject::clean_span_rejected`, the
WGSL `clean_half_rejected` and the GLSL `cleanHalfRejected`). That is the case when:

- one of its corners is garbled by the GTE: its divide is capped (`SZ` under `H / 2`, a
  corner at, behind or just in front of the eye) or its `SX` / `SY` saturates, so it is
  not drawn where the scene puts it (`gte_corner_garbled`);
- or it fails PCSX-Redux's limit: a corner pair past `1024 x 512` from a
  corner with a negative screen coordinate. Scene geometry beside the camera
  that the limit hides runs off the screen's top or left edge this way:
  `conc3_ceremony_mist_pillar` frames the ceremony past a pillar just right
  of the eye, every corner in front of it, which the clean frame would
  otherwise paint across the right third of the screen.

The near reject ahead of it is unchanged. `vozz_tree_burst` is a case the rule keeps:
the Genesis Tree burst throws two rays off the screen's foot, `620` and `855` rows tall,
every corner well in front of the eye and none negative. The console skips both, a
PCSX-Redux capture draws them, and so does the clean frame, with the white centre they
add to. Beyond that the rule draws what PCSX-Redux draws, garbled corners aside:
`orb_summon_mid_cast`'s clean frame shows a sliver of a near body in its bottom-left
corner that the console, and the Mednafen capture, leave out. PSX mode keeps the
console's limit, or that of the emulator behind the capture.

A field frame that shows more than retail's picture (widescreen, a distance preset, a
re-aimed view; `field_view_window::long_reach`) also keeps an oversize primitive that
runs far ahead of the eye, with a corner at `SZ` `800` or more
(`prim_near_reject::keep_long`, `LONG_REACH_SZ`). The walls of `juui1`'s tunnel are long
panels that start behind the eye, so their near corners are garbled. Retail skips them,
and the holes are at or past the edge of its 4:3 picture. A wider view showed them as
black wedges that came and went as the camera moved. A pillar beside the lens is wholly
near the eye and is still skipped. The near reject applies as before: without it, dark
stair panels a few units from the eye cover a corner of `koin3` and `korb2`.

A scripted shot is framed with the limit in mind, so a 4:3 view of one skips what the
console skips. `edbylon`'s near wall stands between the camera and the beds, and drawing
it blacked out the left of the picture. A wide view keeps a panel that reaches `SZ`
`8192` (`LongReach::Sky`, `SKY_REACH_SZ`), farther than a room's wall. Only a sky's
panel reaches that far. `korout`'s dome surrounds the bridge, and without the panel
beside the lens the wide view of the bridge shots showed black at the left.

<a id="a-near-body-that-survives-the-limit"></a>

### Near bodies within the limit

`theeder_summon_mid_cast` puts monster `0xA1` (Gilium) between the eye and the caster.
Its render node's colour word reads `0x87FF2020` (Venom's `0xFF2020`, the ghost's `0x83`
and bit 26), where the far Giliums' read `0x00FF2020`. `FUN_80043390` therefore takes
bank 2 (`0xA0`), whose `GT3` / `GT4` leaves (`0x800457C4`, `0x80045988`) emit
flat-textured `POLY_FT3` / `POLY_FT4` packets (codes `0x24` / `0x2C`, one colour, taken
from the first corner and depth-cued toward the tint by `DPCS`) on tpage `0x75`, ABR
`3`. The near body is drawn whole: its packets' screen corners match the engine's
projection of the same pose prim for prim, the claw tips across the caster included. Its
texels are dark (the leg CLUT tops out at `(128, 88, 0)`), so `B + F/4` under
`(67, 67, 179)` adds under twenty a channel. Because so little is added, the
single-sided [body cull](culling.md#the-field-pass-culls-back-faces) matters to its
brightness.

<a id="a-kill-camera-through-the-monster"></a>

### Cameras inside a monster

The defeat camera sweeps from the dying monster to the victor. On the way it passes so
close to the body that its near faces fill half the frame for a couple of frames. A
PCSX-Redux film of the Caruban fight (`rikuroa_pre_caruban`, monster HP poked to 1,
`scripts/pcsx-redux/autorun_film.lua`) shows two such frames in retail. The port's flat
dark-blue frames on the same sweep are the same effect, not a stray primitive.

## Whole units inside the limits

The GTE works in integers, and each step floors. `FUN_80026988` builds the camera
rotation as q3.12 words from a truncated sine table. `MulMatrix` floors the product with
an object's own matrix to q3.12. `MVMVA` floors the translation it produces. `RTPS`
floors the eye-space sum, divides through a reciprocal table, and floors the screen
point. The rounding is always down, so it does not average out. Against a real-number
projection it moves whole outlines a pixel up and left, and this accounts for the
largest single share of the pixels a float projection gets wrong against retail's.

PSX mode repeats it. `psx_camera::camera_rotation` is then the q3.12 matrix at every
whole angle, blended between them so that a frame drawn between two ticks does not
step, and the mesh vertex stages floor the matrix, the translation and the sum in
the same places (`gte_eye_point`, `gte_quotient`; `gteEyePoint`, `gteQuotient` on
the page). The ground emitters differ in one step: they load the eye words as `TR`
and hand over corners relative to the focus, so no translation is floored.
The dance hall and the Baka duel go through the same stages on their own camera's
`H` (`camera_frame::gte_saturation`, `MinigameState::stage_h`). The fishing venue does
not: its sky stands at a depth past what `SZ` holds.

The rounding applies to each screen register separately. `RTPS` computes `SX` and `SY`
in separate sums, so a corner whose `SX` is at its limit still has a floored `SY`. Under
the capped quotient `0x1FFFF` the product falls one sixteen-bit fraction short of twice
`IR2`, so an `IR2` of `32` gives `63` rows and not `64`. Corner 1 of the grass panel in
Devil Pump's far shot shows this: the packet has `(1023, 177)`, where `2 * IR2` would
give `178`. `gte_screen_point` and the page's `gteScreenPoint` therefore take the
integer product one register at a time. The strict film
`balden_devil_pump_pre_multi_cutter__65` reads `.9999` that way, and `.9982` with both
registers left unfloored when either saturates. Grade `capture`.

The view build folds the focus into the translation through `MVMVA` (`cop2 0x480012` in
`FUN_8003D344`, called from `FUN_800172C0`) and stores the result back as the
translation, so the fold is floored a component at a time. For pitch `93`, yaw `554`,
`tr = (0, 768, 4112)` and the battle focus `(163, 0, 186)`, a recording's scratchpad
matrix at `0x1F8003C8` has `(988, 767, 4113)`, where the exact fold is
`(988.99, 767.79, 4113.19)`. The live words of eight PCSX-Redux battle states read the
same way: the matrix is four times the q3.12 Euler matrix, entry for entry, and the
translation the floored fold.

A battle frame has no register camera, so its stages floor the host's `f32` fold. They
add a 64th of a unit first, to cover the `f32` error on a whole value, so a fold in the
last 64th under a unit was read as the next unit. One unit of translation is a twentieth
of a pixel at that depth: about one corner in twenty moves to the neighbouring pixel, on
one battle pose in twenty.

A camera at the GTE's precision whose angles, translation and focus are whole therefore
folds in integers (`psx_camera::gte_view_translation`) and pulls a fraction in that last
64th back under it, so the stages' floor gives the GTE's word. The fraction is kept, not
dropped, and a fraction the stages already floor right is left alone, because the battle
ground's stage reads the whole sum. Flooring the fold moved the ground on eleven stills
of 121, and keeping it a whole 32nd under the unit moved it on
`battle_deene_ironman_strike`. `cort_guilty_cross_mid_cast` reads `.9991` exact, up from
`.9584`, and `battle_melee_hit_spark` `.9928`, up from `.9212`.

When the host takes a draw back through the view, to place it on a matrix of the GTE's
own, it uses that same adjusted fold. The backdrop's turning slot 1
(`gte::backdrop_spun_model`) once used the plain fold. On an adjusted pose it was then
short of the whole translation by the pull-back, and the floor took the unit below. The
mist ring of `battle_rikuroa2_pump_bat_strike` had a corner at column `285` instead of
retail's `286` on one frame.

The q3.12 matrix is not quite a rotation: its truncated entries shrink it by up to a
thousandth. Code that takes a point back from eye space therefore uses its inverse
(`camera_rotation_inverse`). Its transpose put a camera-locked part `22` units off at a
depth of `4752`.

## The GTE's register limits

`RTPS` / `RTPT` write a corner's screen position from saturated registers: `IR1` / `IR2`
(the eye-space X / Y in GTE units) clamp to `-0x8000..=0x7FFF`, `SZ` to `0..=0xFFFF`,
the divide's quotient at `0x1FFFF` (`H / SZ` at most `2`) and `SX` / `SY` to
`-0x400..=0x3FF`. The prim leaves link whatever is in the FIFO (`FUN_80044DC8`'s `swc2`
of `SXY0..2`), so a corner past a limit is drawn at the clamped position. On the field
the 6x camera scale brings the limits within reach of ordinary geometry: `SZ` saturates
at an eye depth of about `10 900` port units and `IR` at a screen offset of
`0x7FFF * H / SZ`.

`noaru`'s ice floor shows the effect. The ambient part keeps a bowl centred on the focus
([move-vm-overlay-ext](../move-vm-overlay-ext.md#world-position-lerp-0x24--0x2a-and-box-gates-0x06--0x07)).
It is `20 000` units across, and `noaru_field_card_walk`'s display list has it as six
`POLY_FT4`s whose corners no single projection of the mesh reproduces (a fitted pinhole
camera leaves `33` px of residual). The far rim's corners are `6 * w / 0xFFFF` times as
far from the centre as the unclamped projection puts them, the off-screen corners
nearer. Under `H = 608` with `SZ = 6 * w` every corner matches within the engine's own
pose error (`3` px). An unclamped projection mapped the floor's texture across the wrong
quads.

The overworld reaches the limits on its near hills. `map01_tree_revival_cutscene` frames
the revived tree over two mountain quads whose near corners are far past the screen's
edge; under the limits their lower edges are where retail's frame draws them (as on the
`map02` / `map03` door hops).

In battle the divide's limit is the one that shows. The battle camera's `H` is `256`, so
a corner nearer the eye than `SZ = 128` is drawn at twice its eye-space offset rather
than `H / SZ` times it. Puera's edge glow depends on that. PROT 0922's arm 12 spawns
record `0x801F939C`, a camera-locked (`+0x52 = 0x780`) additive ring at
`+0x14 = (0, 0, 16)`, black at its inner radius `0xD0`, pale yellow (`0x80FFFF`) at its
outer `0x160`, squashed by its in-plane scales `0x140` / `0x100`. At `SZ = 64` an
unclamped projection puts the inner edge past the screen's edge and the ring draws
nothing visible. Under the cap the inner edge is an ellipse about `130 x 104` pixels,
and the ring frames the screen as the yellow glow that stays through arms 13..19.

The same limits apply to a corner at or behind the eye. `SZ` saturates at `0`, the
capped divide puts the corner at `OF + 2 * IR`, and the GPU draws the primitive to that
point. A near-plane clip would trim the primitive where it crosses the eye plane instead
and draw another shape. The near reject drops most primitives that reach behind the eye,
so this corner case shows only on a large primitive whose mean `SZ` still clears the
floor.

The vertex stage puts such a corner at that screen point and at the depth the cap
implies (`w = H / 2 / sz_per_w`), with the primitive's mean depth word when the draw
links at its mean (`prim_mean_depth` read at `w = 1`), or the nearest otherwise. It does
so only for a primitive with a single owner and a corner in front of the eye
(`gte_saturate_prim`, the GLSL `primReachesFront`). A primitive wholly behind the eye,
or a vertex two primitives weld, keeps the near-plane clip and its own depth, since the
clip's crossing point depends on that depth. The battle ground grid's cells behind the
eye are the emitter's own cull
([`battle-stage-camera.md`](../battle-stage-camera/background.md#the-two-culls)).

The port applies the limits in the mesh vertex stage under PSX mode only
(`Renderer::set_psx_mode`): `prim_near_reject::gte_saturated_clip` on the
CPU, `gte_saturate_clip` in the WGSL and `gteSaturateClip` in the play page's
GLSL, ahead of the vertex snap, from one per-frame word
(`camera_frame::gte_saturation`: on the field `sz_per_w = 6` and the frame's
`H`, on the overworld `sz_per_w = 1` and the frame's `H` (its walk frame
composes the 6x as a world transform, so clip `w` is already `SZ`), in battle
`sz_per_w = 1` and `H = 256`, staged by
`Renderer::set_gte_saturation` and the play page's `setGteSat`). A corner
inside every limit passes through untouched, and `w` is kept, since the
textures interpolate affinely in screen space either way; clean rendering is
unchanged.
