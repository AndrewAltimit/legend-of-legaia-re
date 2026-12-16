# The image channel

Part of the [retail comparison corpus](../retail-compare.md): how retail's displayed frame and the engine's frame are made comparable, and the pixel scores.

Retail's drawing area is `320 x 224` at draw offset `(0, 4)` / `(0, 244)`,
and the display scans out from the same origin
([renderer](../../subsystems/renderer/frame-setup.md#the-screen-the-gte-projects-onto-is-320x224-not-320x240)),
so the compared frame is the top `224` rows of the display crop - the rows
below are never drawn. A state whose display is not `320` wide is not
scored; every seeded corpus state's is. The port keeps a
`320 x 240` logical screen whose row `y` is retail's draw row `y` (the
`OFY = 114` bias puts the GTE origin on the same row in both).

The channel is the accuracy metric, so the child draws the frame the way the
GPU does: `--retail --psx-render`, PSX mode on the
[native target](../../subsystems/renderer-port/native-target.md) - every
pass at the display's own `320 x 240`, with retail's vertex snap, fill rule,
texel rounding and dither. Its capture is the native frame, compared pixel
for pixel with the crop. A state made in PCSX-Redux is the one exception to
the console's rules: that emulator's software GPU takes the texel without the
console's half-texel bias, [walks a flat-shaded quad along its outline](../../subsystems/renderer-port/native-target.md)
instead of splitting it, starts and ends a row's span on a slanted edge a
pixel further left, and dithers on its own table
([a PCSX-Redux frame keeps what the console floors](divergence.md#a-pcsx-redux-frame-keeps-what-the-console-floors)), so its child runs with
`LEGAIA_PSX_CAPTURE_RASTER=pcsx-redux` (`PsxTexelRule::PcsxRedux`) and the
score measures the engine, not the capture's rasteriser. A Mednafen capture
matches the console's rule. Any other render mode is a capture at an integer
scale `s` of the stage (engine row `s * y` is retail row `y`), whose top
`224 * s` rows are box-filtered down by `s`; those modes are the
[smoke tier](#the-smoke-tier), never the score.

Four numbers per state:

- `within` - the fraction of `8 x 8` blocks whose mean colour is within
  `24` of retail's on every channel. This is the `image` score;
- `exact` - the fraction of pixels identical to retail's, compared as the 15-bit
  words the framebuffer holds;
- `step` - the fraction of pixels within one 5-bit step on every channel;
- `mae` - mean absolute error per channel per pixel, 8-bit units.

An `image` of `1.000` is not an identical frame. It says that no block of the
picture is visibly the wrong colour. A block test moves on wrong camera, missing
or extra geometry, wrong CLUTs and wrong overlays, which is what it is for:
ranking states by what a player would notice. It does not move on a texture
sampled a texel off, an edge a pixel out or a limb a pass early, and a frame can
score `1.000` with half its pixels different. `exact` is the number that says
identical ([below](#the-pixel-scores)). A retail frame whose mean luma is below
`8` - a fade - is not scored: a dark engine frame would match it and say nothing
about the scene.

The engine frame comes from `play-window` run as a child in a scratch
directory whose options file pins `camera_distance = "retail"`. The window's
interactive default frames the field further out than retail, and a frame
compared at that distance scores the zoom rather than the scene.

Every presentation enhancement the window defaults on is turned off in the
child: enhanced lighting, the volumetric ground fog, the camera-occlusion
fade (it dissolves the walls around a hidden player that retail draws
opaque), the scene-entry VDF pulse, and the photosensitivity slew on the
ambient CLUT cyclers (`reduce_flashing = false` in the options file).

A `--screenshot` child is tick-locked - exactly one world tick per redraw,
whatever the wall clock did - because the draw pass feeds the simulation (the
fog step above). A wall-paced capture ran fogged scenes on a stream that
moved with machine load, which is what made image runs load-sensitive.

The report writes `retail | engine | |diff|` side by side for every scored
state. Those PNGs are retail pixels; the report directory must stay
gitignored (`captures/` is).

## The pixel scores

`exact` and `step` ask the stricter question, and for them the floor is zero
loss. A save state holds the ordering table and the frame, so retail's own
packets can be drawn again under the rules of the GPU that drew them. Where the
state still holds the displayed frame's table, that raster reproduces the
frame to the last pixel on both emulators (`karisto_overworld_resident` on
Mednafen, `map03_field_door_hop` on PCSX-Redux). So there is no rasteriser noise
to forgive, and a pixel that differs is one of two things:

- **the engine's**: a vertex, a texel, a colour or a draw retail did not have;
- **the seat's**: the state is drawn a pass early or late, so a walking NPC, a
  scrolling fog sheet or a clip stands on another frame. Most battle states
  hold a later table than the frame on screen, and there this share cannot be
  told from the first by the state alone.

The two emulators need their own rules, since each departs from the other by
more than a pixel of noise:

| | Console (Mednafen) | PCSX-Redux software GPU |
|---|---|---|
| Interpolated colour | rounded (starts half a unit up) | truncated |
| Interpolated texel | rounded | truncated, at the pixel centre along the row |
| Gradients | 12-bit quotients, truncated, stepped from one corner | 16.16 down the left edge, then along the row |
| Flat textured quad | two triangles | one polygon walked along its outline |
| Dither table | `-4..3` | `0..7` |
| What dithers | Gouraud and texture-blended polygons | Gouraud polygons only |
| A textured semi-transparent foreground | dithered to 5 bits, then blended | blended in 8 bits, then dithered |

The report's table gives both scores per class and emulator. Read the two
together: a high `step` under a low `exact` is colour arithmetic or a light
level one unit off; a low `step` is texels or geometry out of place.

`moved` divides the second: the pixels past one step whose retail colour stands
on a neighbouring engine pixel. So a still's loss splits as a film's does, into
colour arithmetic (`step - exact`), placement (`moved`) and the rest
(`ImageScore::loss_split`), and the report's table sums the three in pixels. Which
of those pixels has a known cause is kept in
[the register of pixel reasons](../pixel-reasons.md).

A reading order for a low `exact`: the third panel of the side-by-side PNG. A
difference along outlines is a vertex a pixel off, speckle inside one polygon is
a texel or colour rule, a flat region is a level or a blend, a doubled figure is
the seat's pass. `ot-raster.py --rule console` or `--rule pcsx` then draws
retail's packets alone, to say which side of the difference is the engine's.

## The smoke tier

The clean rasteriser at the window's `3x` stage, and the enhancements over
it, are not what retail draws, so they never feed the score or the ratchet.
They are still drawn by every player, so a run in either mode guards them
against a break outright - a black frame, a pass that stopped drawing, a
misplaced stage:

```bash
scripts/ci/retail-compare.py --smoke clean      # --retail
scripts/ci/retail-compare.py --smoke enhanced   # --retail --dynamic-lighting
```

The driver runs the image corpus in accuracy mode, or takes a finished run with
`--smoke-reference`, then runs it again with `legaia-engine retail-compare
--render <mode> --smoke-check <baseline> --smoke-reference <accuracy run>` and
writes its report to `captures/retail-compare-smoke-<mode>/`.

The frames are measured against the same engine's accuracy frame, not
retail's. These modes are meant to differ from retail, and closeness to retail
is the wrong question: an even brightness grade fails nearly every pixel of the
image channel while the frame looks fine, and a state's own accuracy gap has
nothing to do with the mode. A frame reads as broken when any of these holds
(`SmokeFrame::broken`):

- `3%` of its pixels moved `96` or more in luma;
- `2%` of its pixels turned lit (luma `64` and up) where the accuracy frame is
  black (luma `8` and under), the shape of a halo outside the view;
- its mean luma moved `45` or more either way.

The same run fails a state it seeded that scored no frame. A white-pixel share
is deliberately not one of the measures: a summon's flash is white in every
mode, and a hair of grade tips it over a threshold. The thresholds sit between
the frames reviewed by eye as fine and enhanced lighting's emitter-brightness
defect (normalised emitter colour lit the whole scene), which the check catches
on the worst of its scenes: `rugi` and `conc` on big change, the dance hall on
light from black, the Baka Fighter scenes on big change. Scenes that defect
touched more mildly (`koin4`, `korb2`, `keikoku`) stay under them, so the tier
catches a flood and not a mild over-brightness.

The clean and enhanced frames do not run the console's polygon-size limit:
they skip an oversize primitive only when the projection garbles one of its
corners or PCSX-Redux's limit rejects it
([renderer](../../subsystems/renderer/limits.md#the-gpu-polygon-size-limit)).
A primitive the console skips and a PCSX-Redux capture draws, such as the
Genesis Tree burst's long rays in `vozz_tree_burst`, is drawn by both the
smoke frame and that state's accuracy frame.

It never writes or checks the ratchet: `--render` with `--bless` / `--check` is
refused. Patched-disc states are left out, as they are of the ratchet.

<a id="a-box-on-screen-while-the-record-runs-on"></a>

## Text box during a running record

`retock_innkeeper_talk_open` shows the innkeeper's question box with no
picker, while the talk (`retock` `P1[26]`) is parked on `AD F8 08` at
`+0xAC`, past the Yes branch's player ops, and the pager word
`_DAT_801F2734` reads `4`. State `4` is not a free box: it is the idle state
a `0x24` dispatch leaves, which keeps the rows and goes on drawing them, and
the stay offer's picker continues on `0x24`
([mes](../../formats/mes.md#post-page-dispatch-state-0x19)). The engine keeps the dismissed box up until the next line loads, as retail does, and the frame reads `0.994`;
dropped on the commit, the panel would leave the frame at the same PC with no box at all.

<a id="native-frames-show-what-the-box-filter-hid"></a>

## Native size and the box filter

At the native size a one-pixel feature counts at full strength in its block,
where a `3x` capture box-filtered down spread it over a third of one, so a
residual the clean child scored as a match can fail a block. Two such cases
are timing and effect content, not rasterisation:

- `cort_guilty_cross_mid_cast`: Guilty Cross's sphere draws three pixels
  narrow on its right edge, which is the sphere and camera three ticks after
  the frame retail shows. Taken at `LEGAIA_DIAG_CAPTURE_TICK` three ticks
  before the drive's frame, the edge matches retail's to the pixel and the
  frame scores `0.988` (`0.965` / `0.988` / `0.974` / `0.947` at twelve / nine
  / six / three ticks before the gate tick). It is not a display-lag law: retaking
  every arm-gated capture-band state one pass further back costs the rest
  (`zeto_big_wave_mid_cast` `1.000` to `0.451`,
  `cort_evolved_ultra_charge_mid_cast` `0.997` to `0.966`,
  `cort_mystic_shield_mid_cast` `0.999` to `0.983`). It is this state's own
  clock: at the gate tick the engine's camera already stands two vsyncs of
  arm 1's TR z drift past the RAM's (glide target `3428` against `3420`). The
  drift is not early; arm 0's shot lands early. Arm 1 drifts TR z `4 * step`
  and drains its word `scalar * step` on every pass (`0x801F6CC4..0x801F6D0C`),
  so the two stay locked, and the drift only stays put once the shot has
  landed (the walker stores TR z back on its endpoint until then). Retail's
  tween table holds the shot's TR z increment at `33` (endpoint `3276`), so
  retail's arm 0 started the shot under `4333`. The replay's `0x6F` pull-in
  hands arm 0 TR z `4333`, so its increment is `34` and it lands one pass
  sooner against the drift: at word `760` where retail's lands at `744`.
  Re-running the replay's walk with retail's increment of `33` lands it on
  `744`, so the whole residual is the `0x6F` pose arm 0 starts from, not
  arm 1's own clocks.
- `zeto_call_wave_mid_cast`: the engine draws one Call Wave ray horizontal
  across the left of the frame where retail has none; the failing blocks are
  that ray's.

<a id="a-black-band-across-the-top-is-a-readback-race"></a>

## Black band from a readback race

An engine frame whose top rows came back pure black - up to fifteen rows,
the lower edge stepping every 32 columns, every other pixel byte-identical
to a clean run of the same state - is a GPU readback race, not a frame the
scene drew: the step is the GPU's tile width, and the same child re-run
never reproduces it. It showed on a few runs in ten under heavy machine
load, and two consecutive readbacks can carry the same band, so agreement
alone does not catch it: `palma_summon_mid_cast` and `jedo_summon_mid_cast`,
both white flash frames, swung `0.036` between runs on one black stage row
across the forty top blocks. The band's texels are `(0, 0, 0, 0)`, and every
pass a frame encodes writes alpha `1`, so a texel with alpha below `0xFF` is
one the frame never wrote. `Renderer::capture_rgba` waits for the frame's own
submission before it encodes the copy, and every capture the window takes
(the single shot, the sweep, the cast-sequence recorder) goes through
`Renderer::capture_rgba_settled`: it re-reads until an opaque readback is
reproduced byte for byte by the next one. The frame is also cropped from the stage rect the window drew
into (`pause_menu::stage_transform`), not from the capture's origin, so a
surface the window manager resized off `960 x 720` still compares the
picture.

<a id="one-binary-one-frame"></a>

## Repeatability of a frame

The pixel ratchet's margin is not for noise between runs, which is nil on one
machine. It covers another GPU's float rounding, which can move a vertex that
lands on a pixel boundary and with it one polygon's edge.

A gated child is tick-locked and every seed is an environment variable, so
two runs of one binary on one state produce the same PNG byte for byte. When
they do not, the split is found in three reads, cheapest first: the child's
`capture at tick` line (the same tick rules out the gate), the draw census's
CPU VRAM (`LEGAIA_DIAG_DRAWS`; identical VRAM rules out every texel and CLUT
clock), then the census's per-triangle file for one family
(`LEGAIA_DIAG_DRAW_TRIS`), which says whether the mesh-space corners or only
their screen positions moved. `cort_evolved_pre_battle` drifted `1000` to
`1008` scored blocks that way with identical mesh corners: one placed draw's
translation moved a unit, because the coplanar draw-lift pass
(`legaia_engine_scene::coplanar_draws`) ranked a mesh's planes in hash-map
iteration order, which is per process. The planes come out in key order now.

## Comparing a frame draw by draw

A block score says where a frame differs, not which draw makes it differ.
The retail side of a per-draw comparison needs no emulator: a state's RAM
holds the frame's packets on its ordering tables
(`mednafen-state display-list --json`, `scripts/mednafen/display-list.py`
for a PCSX-Redux state), each with its CLUT, tpage, screen corners and
colour. The engine side is the draw census (`legaia_engine_system::draw_census`):
with `LEGAIA_DIAG_DRAWS=<path>` set, `play-window` keeps a census beside every
uploaded field mesh (scene meshes, the lit-row and morph copies, the ground
crop) and writes each frame's textured draws, folded through the draw's own
view-projection, as one JSON line per texture family `(CLUT, tpage & 0x1FF)`:
on-stage triangle count, how many of those wind clockwise and how many are
semi-transparent, clip-space depth range, screen bounds and mean colour word
(the VDF morph rebuilds are counted as drawn, not as authored), with the CPU
VRAM the pass samples beside it
(`<path>.vram`). Add the variable to a child's `cmd.sh`
(`LEGAIA_RC_CHILD_LOG=1`) and run

```
scripts/ci/draw-family-diff.py RETAIL.json ENGINE.jsonl
```

which prints the families one side draws and the other does not, or whose
count or colour parts. The census counts triangles before the shader's
winding test, so a family whose engine count is about twice retail's, split
between the windings, is one retail's `NCLIP` halves. Player, NPC and effect
meshes are not in the census. With `LEGAIA_DIAG_DRAW_TRIS=<clut hex>` beside
it, the child also writes that family's triangles one per line
(`<path>.tris`: draw index, screen corners, clip `w`, mesh-space corners), the per-packet level
to match against the display list's corners when a family's count parts.

### A battle frame primitive by primitive

The draw census leaves the battle's draws out; a battle residual usually lives
one level below a family anyway, in where one primitive lands or which bucket
it links at. With `LEGAIA_DIAG_BATTLE_PRIMS=<path>` set, `play-window` keeps
the CPU copy of every upload (`Renderer::set_keep_cpu_meshes`) and writes each
battle frame as one JSON line per primitive (`legaia_engine_system::prim_census`):
every mesh draw of the frame (the backdrop, tagged `stage`; the ground grid,
bodies and ghosts, `scene`; effect parts and pool billboards, `fx`) through its
own view-projection and NCLIP word, a split quad folded back into one
four-corner packet, then every screen primitive (weapon-trail bands, ribbons,
the Theeder fan). A line gives the packet kind (`GT4s` is a semi-transparent
Gouraud textured quad), CLUT, tpage, screen corners, first colour, the draw and
primitive index, and the entry it links at: `AVSZ3` / `AVSZ4` put a battle
primitive at its corners' mean `SZ / 16`, which the census takes as clip `w`
(each corner saturated at `0`), with the draw's `DRAW_ORDER_*` word beside it
for a draw linked by another rule. The first line is the tick. The variable
reaches the child from the parent's environment, so a run is

```
LEGAIA_RC_CHILD_LOG=1 LEGAIA_DIAG_BATTLE_PRIMS=/tmp/f.jsonl \
    scripts/ci/retail-compare.py --images --filter =LABEL --jobs 1
scripts/ci/battle-prim-diff.py STATE.sstate /tmp/f.jsonl --list
```

and a kept `cmd.sh` re-runs with the variable on its line. The script walks
both double-buffer records of the state's RAM (`0x8007BF30`, the walk
`ot-raster.py` draws) and keeps the one more of whose packets pair. Packets
pair inside a family (`(CLUT, tpage)`, or kind and ABR for an untextured one)
by nearest corners, after the frame's median offset; per family the report
gives both counts, the pairs' offset and bucket difference, and the packets
missing (retail only), extra (engine only) or moved past `--moved` pixels, each
with its draw and primitive index.

The state's two tables are the RAM's frame and the one before it, not the
frame on screen: a drive's displayed frame is `2 * step` vsyncs older
([a drive's frame is the one the display showed](displayed-frame.md)), and neither table
holds it any more. So the census is read against the tables on the engine's
own copies of those frames - the kept `cmd.sh` with `LEGAIA_DIAG_CAPTURE_TICK`
moved `step` and `2 * step` ticks past the capture tick. On those frames the
census's bucket is retail's to the entry. On `battle_rugi_rogue_element_change_mid_cast`
the two frames match the two tables cone for cone, which is what put the
still's residual in the cones' yaw clock
([cast-module](../../subsystems/cast-module/notes-enemy-casts.md#prot-0964-element-change-rogue-wind--thunder--flame)).

A battle frame's residual is read against the state the child captured, not
the one the headless seed scored. `LEGAIA_DIAG_CAPTURE_STATE=1` in a kept
`cmd.sh` prints it on the screenshot frame: the action state, the
`ctx[+0x243]` marker, the stage ambient and backdrop cue, each roster
member's equipment, each actor's seat, heading, mode word and tint, and every
live effect sprite. `LEGAIA_DIAG_CAPTURE_VRAM=<path>` beside it writes the
battle VRAM for a byte comparison against `mednafen-state vram-dump
--out-bin`, and `LEGAIA_DIAG_FX_ALL=1` prints every effect sprite's projected
screen centre and quad bounds each frame, the engine side of the display
list's effect packets.

<a id="the-frames-either-side-of-a-gated-capture"></a>

## Frames around a gated capture

A gated child captures one frame, and a draw the retail frame shows may be
missing from it or only early or late. The child logs the tick it captured on
(`capture at tick N`), and `LEGAIA_DIAG_CAPTURE_TICK=<tick>` beside a kept
`cmd.sh` takes the frame at that world tick instead of on the gate, with
every seed and drive still running. A strip of such frames around `N` is what
showed Tail Fire's hit rays forty ticks ahead of the gate - the fold on the
wrong edge, not a missing effect
([battle-action](../../subsystems/battle-action/inner-dispatch.md#a-monsters-cast-lands-from-its-homing-flight)).
