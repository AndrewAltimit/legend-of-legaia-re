# The image channel

Part of the [retail comparison corpus](../retail-compare.md): how retail's displayed frame and the engine's frame are made comparable, and the pixel scores.

The image channel compares the frame that retail had on screen with the frame the
engine draws for the same state. For the score to measure accuracy, the two frames
must cover the same rows, follow the same rasteriser rules and show the same instant.

### Compared rows

Retail's drawing area is `320 x 224` at draw offset `(0, 4)` / `(0, 244)`, and the
display scans out from the same origin
([renderer](../../subsystems/renderer/frame-setup.md#the-screen-the-gte-projects-onto-is-320x224-not-320x240)).
The compared frame is therefore the top `224` rows of the display crop; the rows below
are never drawn. The port keeps a `320 x 240` logical screen whose row `y` is retail's
draw row `y` (the `OFY = 114` bias puts the GTE origin on the same row in both). A state
whose display is not `320` wide is not scored. Every seeded state in the corpus is `320`
wide.

### Drawing for the comparison

The child draws the frame the way the GPU does, with `--retail --psx-render`: PSX mode
on the [native target](../../subsystems/renderer-port/native-target.md). Every pass is
drawn at the display's own `320 x 240`, with retail's vertex snap, fill rule, texel
rounding and dither. The capture is compared pixel for pixel with the crop.

A state made in PCSX-Redux follows that emulator's rules and not the console's. Its
software GPU differs from the console in four ways ([colour rounding in
PCSX-Redux](divergence.md#a-pcsx-redux-frame-keeps-what-the-console-floors)):

- it takes the texel without the console's half-texel bias
- it [walks a flat-shaded quad along its
  outline](../../subsystems/renderer-port/native-target.md) instead of splitting it
- it starts and ends a row's span on a slanted edge a pixel further left
- it dithers on its own table

The child for such a state runs with `LEGAIA_PSX_CAPTURE_RASTER=pcsx-redux`
(`PsxTexelRule::PcsxRedux`), so the score measures the engine and not the rasteriser of
the capture. A Mednafen capture follows the console's rules.

Any other render mode is a capture at an integer scale `s` of the stage (engine row
`s * y` is retail row `y`), whose top `224 * s` rows are box-filtered down by `s`. Those
modes are the [smoke tier](#the-smoke-tier) and are never scored.

### Scores per state

| Score | Meaning |
|---|---|
| `within` (the `image` score) | the fraction of `8 x 8` blocks whose mean colour is within `24` of retail's on every channel |
| `exact` | the fraction of pixels identical to retail's, compared as the 15-bit words the framebuffer holds |
| `step` | the fraction of pixels within one 5-bit step on every channel |
| `mae` | mean absolute error per channel per pixel, 8-bit units |

An `image` of `1.000` does not mean an identical frame. It means that no block of the
picture has a visibly wrong colour. The block test shows a wrong camera, missing or extra
geometry, wrong CLUTs and wrong overlays, which are the differences a player would
notice. It does not show a texture sampled a texel off, an edge a pixel out or a limb a
pass early, and a frame can score `1.000` with half its pixels different. Only `exact`
shows that a frame is identical ([below](#the-pixel-scores)).

A retail frame whose mean luma is below `8` is a fade. It is not scored, because any dark
engine frame would match it.

### How the engine frame is made

The engine frame comes from `play-window`, run as a child in a scratch directory. Three
settings keep its frame comparable:

- The options file pins `camera_distance = "retail"`. The window's default for
  players shows the field from further away than retail, and a comparison at
  that distance would
  measure the zoom.
- Every presentation enhancement that the window defaults on is turned off: enhanced
  lighting, the volumetric ground fog, the camera-occlusion fade (it dissolves the walls
  around a hidden player that retail draws opaque), the scene-entry VDF pulse, and the
  photosensitivity slew on the ambient CLUT cyclers (`reduce_flashing = false` in the
  options file).
- A `--screenshot` child runs one world tick per redraw, independent of the wall clock,
  because the draw pass affects the simulation (the fog step). With wall-clock pacing,
  the random stream in fogged scenes would change with the load on the machine.

The report writes `retail | engine | |diff|` side by side for every scored state. Those
PNGs contain retail pixels; the report directory must stay gitignored (`captures/` is).

## The pixel scores

A frame can reach an `exact` of 1. A save state contains the ordering table and
the frame,
so retail's own packets can be drawn again under the rules of the GPU that drew them.
Where the state still has the displayed frame's table, that raster reproduces the frame
to the last pixel on both emulators (`karisto_overworld_resident` on Mednafen,
`map03_field_door_hop` on PCSX-Redux). A difference in a pixel therefore comes from one of
two sources:

- from the engine: a vertex, a texel, a colour or a draw that retail did not have
- from the timing: the state is drawn a pass early or late, so a walking NPC, a scrolling
  fog sheet or a clip is on another frame. Most battle states have a later table than the
  frame on screen, and for those the state does not show which of the two sources it is.

The two emulators follow different rules:

| | Console (Mednafen) | PCSX-Redux software GPU |
|---|---|---|
| Interpolated colour | rounded (starts half a unit up) | truncated |
| Interpolated texel | rounded | truncated, at the pixel centre along the row |
| Gradients | 12-bit quotients, truncated, stepped from one corner | 16.16 down the left edge, then along the row |
| Flat textured quad | two triangles | one polygon walked along its outline |
| Dither table | `-4..3` | `0..7` |
| What dithers | Gouraud and texture-blended polygons | Gouraud polygons only |
| A textured semi-transparent foreground | dithered to 5 bits, then blended | blended in 8 bits, then dithered |

The report's table gives both scores per class and emulator. A high `step` with a low
`exact` points to colour arithmetic or a light level one unit off. A low `step` points to
texels or geometry out of place.

A third figure, `moved`, counts the pixels more than one step off whose retail
colour is found on a neighbouring engine pixel. The loss of a still, like that
of a film, is therefore split
into colour arithmetic (`step - exact`), placement (`moved`) and the rest
(`ImageScore::loss_split`), and the report's table sums the three in pixels. [The register
of pixel reasons](../pixel-reasons.md) records which of those pixels have a known cause.

For a low `exact`, look first at the third panel of the side-by-side PNG:

| Difference | Usual cause |
|---|---|
| along outlines | a vertex a pixel off |
| speckle inside one polygon | a texel or colour rule |
| a flat region | a level or a blend |
| a doubled figure | the frame is from another pass |

Then draw retail's packets alone with `ot-raster.py --rule console` or `--rule pcsx`, to
see which part of the difference comes from the engine.

## The smoke tier

The smoke tier checks the two render modes that players use: the clean rasteriser at
the window's `3x` stage, and the same with the enhancements. They are not what retail
draws, so they do not count for the score or the ratchet. A run in either mode finds a
black frame, a render pass that stopped drawing, or a misplaced stage:

```bash
scripts/ci/retail-compare.py --all --smoke clean      # --retail
scripts/ci/retail-compare.py --all --smoke enhanced   # --retail --dynamic-lighting
```

The driver runs the image corpus in accuracy mode, or takes a finished run with
`--smoke-reference`, then runs it again with `legaia-engine retail-compare
--render <mode> --smoke-check <baseline> --smoke-reference <accuracy run>` and
writes its report to `captures/retail-compare-smoke-<mode>/`.

<a id="one-process-three-pictures"></a>

### One process, three pictures

Most of a still's time goes to seating the save state, and the seat is the same in every mode. With `--looks` the accuracy run's process draws its captured tick again as clean and as enhanced, with the world standing still, and the smoke check then reads those pictures:

```bash
scripts/ci/retail-compare.py --all --images --check --looks --out D
scripts/ci/retail-compare.py --all --smoke clean --drawn --smoke-reference D
```

The pictures go to `D/clean/` and `D/enhanced/`, and are the files that a run in that mode writes. `--drawn` refuses a directory whose `--looks` run did not finish or was drawn by another engine binary (`D/looks.txt` holds the digest of the one that drew it). Three kinds of tick draw no looks there, and get a process of their own in each mode: a cast whose frame builds on the frames before it, a minigame, and a tick the process has to take again.

Run it on a virtual display (`xvfb-run -s "-screen 0 1920x1440x24"`), as any smoke run. A desktop that cannot give the `960x720` window its height shrinks it, and the picture has another size. The `320x240` accuracy frame is the same on either display.

A change that keeps state from one draw to the next can make a second picture differ from a first one. The full gate's `looks-agree` draws every fortieth state in processes of their own and compares the files byte for byte (`--same-pictures`).

The frames are compared with the same engine's accuracy frame and not with retail's,
because these modes are meant to differ from retail. A frame counts as broken when any of
these holds (`SmokeFrame::broken`):

- `3%` of its pixels moved `96` or more in luma;
- `2%` of its pixels turned lit (luma `64` and up) where the accuracy frame is
  black (luma `8` and under), as with a halo outside the view;
- its mean luma moved `45` or more either way.

The run also fails when a seeded state produced no frame. The share of white pixels is not
one of the measures, because a summon's flash is white in every mode and a small change in
grade would cross a threshold.

The thresholds lie between the frames that were reviewed by eye as fine and the
emitter-brightness defect of enhanced lighting (normalised emitter colour lit the whole
scene). The check finds that defect in the scenes where it was strongest: `rugi`, `conc`
and the Baka Fighter scenes by the first measure, the dance hall by the second. Scenes
that it changed less (`koin4`, `korb2`, `keikoku`) stay under the thresholds, so the tier
does not find a mild excess of brightness.

The clean and enhanced frames do not run the console's polygon-size limit:
they skip an oversize primitive only when the projection garbles one of its
corners or PCSX-Redux's limit rejects it
([renderer](../../subsystems/renderer/limits.md#the-gpu-polygon-size-limit)).
A primitive the console skips and a PCSX-Redux capture draws, such as the
Genesis Tree burst's long rays in `vozz_tree_burst`, is drawn by both the
smoke frame and that state's accuracy frame.

The smoke tier never writes or checks the ratchet: `--render` with `--bless` / `--check` is
refused. Patched-disc states are left out, as they are from the ratchet.

<a id="one-binary-one-frame"></a>

## Repeatability of a frame

Two runs of one binary on one state produce the same PNG byte for byte, because a gated
child is tick-locked and every seed is an environment variable. The pixel ratchet has a
margin because another GPU can round floats differently. That can move a vertex on a pixel
boundary, and one polygon's edge with it.

If two runs differ, make these checks in order:

1. The child's `capture at tick` line. If the tick is the same, the gate is not the cause.
2. The draw census's CPU VRAM (`LEGAIA_DIAG_DRAWS`). If it is identical, the cause is not a
   texel or a CLUT animation.
3. The census's per-triangle file for one family (`LEGAIA_DIAG_DRAW_TRIS`). It shows
   whether the mesh-space corners moved or only their screen positions.

Anything ranked in hash-map iteration order, which differs per process, causes such a
difference. In `cort_evolved_pre_battle` the score moved between `1000` and `1008` blocks
with identical mesh corners, because the coplanar draw-lift pass
(`legaia_engine_scene::coplanar_draws`) ranked a mesh's planes that way. It ranks them in
key order.

## Comparing a frame draw by draw

A block score shows where a frame differs. A per-draw comparison shows which draw makes it
differ. The retail side of that comparison needs no emulator, because a state's RAM
contains the frame's packets on its ordering tables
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
count or colour differs. The census counts triangles before the shader's
winding test, so if the engine's count for a family is about twice retail's and split between the
windings, retail's `NCLIP` removes half of it. Player, NPC and effect
meshes are not in the census. With `LEGAIA_DIAG_DRAW_TRIS=<clut hex>` beside
it, the child also writes that family's triangles one per line
(`<path>.tris`: draw index, screen corners, clip `w`, mesh-space corners). Match these
against the display list's corners when a family's count differs.

### A battle frame primitive by primitive

The draw census does not include the battle's draws. A difference in a battle usually
concerns the position of one primitive or the bucket it links at, so battles have a
census per primitive. With `LEGAIA_DIAG_BATTLE_PRIMS=<path>` set, `play-window` keeps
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
`ot-raster.py` draws) and keeps the one in which more packets pair. Packets
pair inside a family (`(CLUT, tpage)`, or kind and ABR for an untextured one)
by nearest corners, after the frame's median offset; per family the report
gives both counts, the pairs' offset and bucket difference, and the packets
missing (retail only), extra (engine only) or moved past `--moved` pixels, each
with its draw and primitive index.

The state's two tables are the RAM's frame and the one before it. Neither is the frame on
screen, which is `2 * step` vsyncs older on a battle drive ([frame of a
drive](displayed-frame.md)). The census is therefore compared with the tables on the
engine's
own copies of those frames: run the kept `cmd.sh` with `LEGAIA_DIAG_CAPTURE_TICK`
moved `step` and `2 * step` ticks past the capture tick. On those frames the census gives
the same ordering-table entry as retail for every primitive. On
`battle_rugi_rogue_element_change_mid_cast`
every cone of the two frames matches the two tables, which showed that the
still's difference comes from the cones' yaw clock
([cast-module](../../subsystems/cast-module/notes-enemy-casts.md#prot-0964-element-change-rogue-wind--thunder--flame)).

Compare a battle frame with the state that the child captured, not with
the one that the headless seed scored. `LEGAIA_DIAG_CAPTURE_STATE=1` in a kept
`cmd.sh` prints it on the screenshot frame: the action state, the
`ctx[+0x243]` marker, the stage ambient and backdrop cue, each roster
member's equipment, each actor's seat, heading, mode word and tint, and every
live effect sprite. `LEGAIA_DIAG_CAPTURE_VRAM=<path>` beside it writes the
battle VRAM for a byte comparison against `mednafen-state vram-dump
--out-bin`, and `LEGAIA_DIAG_FX_ALL=1` prints every effect sprite's projected
screen centre and quad bounds each frame. Compare that output with the display list's
effect packets.

<a id="the-frames-either-side-of-a-gated-capture"></a>

## Frames around a gated capture

A gated child captures one frame, and a draw the retail frame shows may be
missing from it or only early or late. The child logs the tick it captured on
(`capture at tick N`), and `LEGAIA_DIAG_CAPTURE_TICK=<tick>` beside a kept
`cmd.sh` takes the frame at that world tick instead of on the gate, with
every seed and drive still running. Such frames around `N` showed, for example, that Tail
Fire's hit rays were drawn forty ticks ahead of the gate. The effect was not missing. Its
rays closed at the wrong end
([battle-action](../../subsystems/battle-action/inner-dispatch.md#a-monsters-cast-lands-from-its-homing-flight)).

## Case notes

<a id="a-box-on-screen-while-the-record-runs-on"></a>

### Text box during a running record

`retock_innkeeper_talk_open` shows the innkeeper's question box with no
picker, while the talk (`retock` `P1[26]`) is waiting on `AD F8 08` at
`+0xAC`, past the Yes branch's player ops, and the pager word
`_DAT_801F2734` reads `4`. State `4` is the idle state that
a `0x24` dispatch leaves. It keeps the rows and goes on drawing them, and
the stay offer's picker continues on `0x24`
([mes](../../formats/mes.md#post-page-dispatch-state-0x19)). The engine also keeps the dismissed box up until the next line loads, and
the frame scores `0.994`. Without this, the frame at the same PC would have no box.

<a id="native-frames-show-what-the-box-filter-hid"></a>

### Native size and the box filter

At the native size a one-pixel feature counts at full strength in its block. A `3x` capture
that is box-filtered down spreads it over a third of a block. A difference that the clean
mode scores as a match can therefore fail a block at the native size. There are two such
cases, one caused by timing and one by effect content:

- `cort_guilty_cross_mid_cast`: the right edge of Guilty Cross's sphere is three pixels
  short. The sphere and camera are those of three ticks after the frame that retail shows.
  With `LEGAIA_DIAG_CAPTURE_TICK` set three ticks before the drive's frame, the edge
  matches retail's to the pixel and the frame scores `0.988` (`0.965` / `0.988` / `0.974`
  / `0.947` at twelve / nine / six / three ticks before the gate tick).

  This is specific to the state and not a general display lag. Retaking every arm-gated
  capture-band state one pass further back lowers the others (`zeto_big_wave_mid_cast`
  `1.000` to `0.451`, `cort_evolved_ultra_charge_mid_cast` `0.997` to `0.966`,
  `cort_mystic_shield_mid_cast` `0.999` to `0.983`). The cause is the `0x6F` pose that
  arm 0 starts from:

  - At the gate tick the engine's camera is two vsyncs of arm 1's TR z drift past the
    RAM's (glide target `3428` against `3420`).
  - Arm 1 drifts TR z `4 * step` and drains its word `scalar * step` on every pass
    (`0x801F6CC4..0x801F6D0C`), so the two change together. The drift only has an effect
    once arm 0's shot has reached its endpoint, because the walker stores TR z back on the
    endpoint until then.
  - Retail's tween table has the shot's TR z increment at `33` (endpoint `3276`), so
    retail's arm 0 started the shot under `4333`. The replay's `0x6F` pull-in gives arm 0
    TR z `4333`, so its increment is `34` and it lands one pass sooner against the drift:
    at word `760` where retail's lands at `744`.
  - Re-running the replay's walk with retail's increment of `33` lands it on `744`.
- `zeto_call_wave_mid_cast`: the engine draws one horizontal Call Wave ray
  across the left of the frame where retail has none. The failing blocks are
  that ray's.

<a id="a-black-band-across-the-top-is-a-readback-race"></a>

### Black band from a readback race

If the top rows of an engine frame are pure black, up to fifteen rows, with a lower edge
that steps every 32 columns and every other pixel byte-identical to a clean run of the
same state, the cause is a GPU readback race. The step is the GPU's tile width, and the
same child run again does not reproduce it. It appeared on a few runs in ten under heavy
machine load. `palma_summon_mid_cast` and `jedo_summon_mid_cast`, both white flash
frames, moved `0.036` between runs on one black stage row across the forty top blocks.

The band's texels are `(0, 0, 0, 0)`, and every pass a frame encodes writes alpha `1`, so
a texel with alpha below `0xFF` is one that the frame never wrote. Two consecutive
readbacks can have the same band, so agreement alone does not detect it. Two measures
prevent it:

- `Renderer::capture_rgba` waits for the frame's own submission before it encodes the
  copy.
- Every capture that the window takes (the single shot, the sweep, the cast-sequence
  recorder) goes through `Renderer::capture_rgba_settled`, which re-reads until the next
  readback reproduces an opaque one byte for byte.

The frame is cropped from the stage rect that the window drew into
(`pause_menu::stage_transform`), and not from the capture's origin, so the comparison is
also correct when the window manager resized the surface from `960 x 720`.
