# Cutscene: the timeline execution model

Part of [cutscenes](../cutscene.md): how retail runs a timeline: camera configure, the smooth camera, build census and roll.

A cutscene timeline runs on the **same field/event VM** (`FUN_801DE840`) as every other field
script. Three things set it apart:

- **Record header.** Partition-2 records are **named records**, without the partition-1
  `[u8 N][N*2 locals][4-byte header]` shape. Layout: `[u8 name_len][name_len*2 SJIS name][u8
  C0][C0 bytes][u8 C1][C1*u16][u8 C2][C2*u16]<script>`. The name length is in characters; C1 / C2
  are the story-flag gates [record spawn mechanisms](opening.md#record-spawn-mechanisms-live-probe-pinned) (block 0 is skipped).
  The script entry offset is `1 + name_len*2 + (1+C0) + (1+C1*2) + (1+C2*2)`. For `opdeene`'s
  record 18 (`name_len=6` "Opening", all blocks empty) that is `0x10` - the `0x34` EFFECT op (an
  instant colour reset to neutral) that opens the prologue, followed by `GFLAG_SET 26` at `+0x17`.
  Decoder:
  [`man_field_scripts::partition_record_span`](../../../crates/engine-field/src/man_field_scripts.rs).
- **Dispatch.** `FUN_8003BDE0` resolves a partition record by index, walks the header, and
  **spawns a VM context** (`ctx[+0x90]` = record base, `ctx[+0x9e]` = entry PC,
  `ctx[+0x10] |= 0x100` "run me"); the per-frame runner `FUN_80039B7C` then loops `FUN_801DE840`
  on it until a yield.
- **Cross-context target `0xF8`.** Nearly every op in the timeline carries the extended-target
  byte `0xF8` (`A3 F8 …` = MoveTo, `CC F8 …` = MenuCtrl). `FUN_8003C83C(0xF8)` resolves to
  `_DAT_8007C364`, the **player / camera-anchor actor**, so the timeline drives the camera and
  lead actor.

## Camera Configure (op `0x45`)

Op `0x45` writes any subset of ten camera parameters. The CONFIGURE sub-path (`op0 & 0xC0 == 0`)
reads a big-endian 10-bit field mask `(op0<<8)|op1`; bit `(9−i)` selects param `i`, each a
signed-16 LE word written into the camera staging struct at `0x801C6EA8 + 0x02 + i*4`, followed by
the commit `FUN_801DE084(struct, apply, curve)`. The commit
(`overlay_cutscene_dialogue_801de084.txt`) maps every param to a camera global:

| param | struct off | global | role |
|---|---|---|---|
| 0 | `+0x02` | `_DAT_8007b790` | **pitch** |
| 1 | `+0x06` | `_DAT_8007b792` | **yaw** (heading) |
| 2 | `+0x0a` | `_DAT_8007b794` | **roll** - see [Camera roll](#camera-roll-slot-2) |
| 3 / 4 / 5 | `+0x0e/12/16` | `_DAT_800840b8/bc/c0` | **eye-space translation trio** (post-rotation `(dx, dy, depth)`; the analog of the battle camera's `(0, 1280, 7680)` - slot 5 is the eye-back depth) |
| 6 / 7 / 8 | `+0x1a/1e/22` | `_DAT_80089118/1c/20` | **camera focus**, stored negated on X and Z |
| 9 | `+0x26` | `_DAT_8007b6f4` | **GTE H** projection register (focal length / zoom) via `func_0x8003d254` = `setCopControlWord(2, …)` |

Param 0 is the camera pitch; the zoom is param 9, H.

### Focus

The focus globals store the *negated* world focus on X and Z, so the world focus is
`(-param6, param7, -param8)` (Y is stored un-negated, per the camera-param builder
`FUN_801DAB90`). Three independent consumers show it: the follow-cam `FUN_801DBE9C` sets
`_DAT_80089118 = -(anchor+0x14)` / `_DAT_80089120 = -(anchor+0x18)`; the culling test
`FUN_80021DF4` reads `-_DAT_80089118` as the world focus X; the smooth-scroll in
`overlay_0896_801ca998` targets `tile*-0x80 - _DAT_80089118`.

An absent slot keeps its prior value. The Configure arm snapshots the live globals into the
staging block (`FUN_801DDFE4` -> `FUN_801DE004`, the low halfword of each) and overwrites only the
slots its mask sets.

Focus Y is always cleared. The commit `FUN_801DE084` clears the block's focus Y and the focus-Y
global (`sh zero,0x1e(s0)` in the `apply` branch's delay slot, `sw zero` to `0x8008911C`) before
it copies the block, on the snap leg and the glide leg alike, so a staged slot 7 never reaches the
camera. No beat the [field-op census](../../tooling/field-op-census.md) decodes cleanly stages
one; the few `45 00` decodes that do all follow a decode failure in an event-script carrier.
`opdeene`'s opening beats supply focus X/Z (slots 6/8) and pan horizontally. Port:
`RetailCamGlobals::stage` / `commit_staged`, held to both routines by the retail-exec
differential.

### View transform

The full transform is `screen = H · (R·(v − focus) + tr_eye) / Ze`. The view builder
`FUN_800172c0` assembles it:

1. build `R = Rx(pitch) * Ry(yaw) * Rz(roll)` from the angle globals `0x8007B790` via the Euler
   kernel `FUN_80026988`, inline from the sin LUT at `0x80070A2C` (each angle masked to 12 bits,
   `4096 = 360°`);
2. left-multiply the constant base matrix `DAT_8007BF10` (a uniform `24576·I` = **6x world
   scale**);
3. copy the eye-space translation trio `_DAT_800840B8/BC/C0` into the view struct's `.t`;
4. MVMVA the negated focus through `R` and add `.t`, giving the uploaded GTE translation
   `TR = R·(−focus) + tr_eye`.

The eye therefore sits behind the focus by `tr_eye` (in the 6x-scaled space), and the eye-back
depth is `tr_eye.z` (slot 5). See
[`renderer.md`](../renderer.md#the-field-view-matrix-where-tr-comes-from).

`FUN_8001CF50`, which calls `RotMatrixX` / `RotMatrixY` / `RotMatrixZ` (`0x800461A4` /
`0x8004629C` / `0x8004638C`) over the same globals, is the per-node camera-relative variant,
reached only for a node whose `+0x52` carries a bit of `0x780`
([`renderer.md`](../renderer/view-matrix.md#camera-relative-nodes-fun_8001cf50)).

### Snap or glide

A Configure either cuts to the new shot or glides to it, depending on its `apply` word. The field
VM calls `FUN_801DE084(0x801C6EA8, apply, op0 >> 2 & 0xF)`, reading `apply` as the u16 at operand
`+2` (`overlay_0897_801de840.txt`, case `0x45` sub-`0x00`):

- **`apply == 0`: snap.** The ten params go straight into the camera globals and every live mover
  actor is marked dead, cancelling a glide in flight.
- **`apply != 0`: glide.** It tail-calls `FUN_801DD310`, which finds (or allocates) the **one**
  camera-mover actor - the node in list `_DAT_8007C34C` whose tick fn is `FUN_801DC0BC` - and
  hands it a 40-byte block of ten `(start, end)` u16 pairs. `start` comes from the live globals,
  `end` from the staging struct. It then sets `actor[+0x9C] = 0` (progress),
  `actor[+0x9E] = apply` (duration) and `actor[+0x50] = curve`.

<a id="apply-and-the-zone-arms-write-in-the-op"></a>
### Immediate composition (APPLY and the snap arms)

An APPLY op composes the follow shot once, at that op. `45 C0 00 00` (`FUN_801DAB90`,
`FUN_801DAA50`, `FUN_801DE084`) reads the player's position and the region box `0x1F800384..87` as
they stand then, and a shot staged behind it in the same slice holds. The snap arms `4C 39` and
`4C 3E` (`FUN_801DB8EC`) are the same.

A walk the same slice arms after the op has not moved the player yet. The walk kernel runs from
the actor tick, `FUN_8003BC08`, so the compose reads him on the tile he leaves.

The port drains the op's event behind the tick, so it composes from a position latched at the op:
`CameraRig::apply_players` for APPLY and `CameraRig::zone_request_players` for the snap arms,
which the world queues beside each arm. An unpaired or parked arm keeps the live player. Examples
are in the [case notes](case-notes.md#apply-and-snap-positions).

<a id="a-record-can-hand-the-camera-back-while-it-holds-the-player"></a>
### Follow ease under a script

A record can give the camera back to the follow ease while it still holds the player. Scratchpad
bit `0x10000` (`2E 10`, cleared by `2F 10`) makes an engaged player's tick pin the focus on him
and run the follow ease (`0x801D1704..0x801D1740`). The ease still runs only on a pass the carried
player's footing moved, read against his own pass copy.

The port's settle pair is a reading of its own, so a shot handed back this way takes it fresh
(`Camera::tick`); a reading from before the shot would ease the walk's first pass. Examples are in
the [case notes](case-notes.md#follow-ease-under-a-script).

### Mover behaviour

- The mover is a **separate actor**, dispatched by the per-frame actor-list walk `FUN_8002519C`.
  The record that staged the beat does **not** block on it, and a record whose `WaitFrames` run
  out first moves on while the camera keeps travelling. A long `apply` sets the speed of a dolly,
  and the camera need not arrive: `opurud` stages an `apply 2300` eye glide whose next beat lands
  about a quarter of the way through.
- A beat landing mid-glide re-seeds every axis' `start` from the current interpolated globals and
  resets the shared progress to `0`. There is one progress counter, one duration and one curve for
  all ten axes.
- The tick stores nine of the ten axes. It has no block for the focus Y pair (`+0x1C` / `+0x1E`),
  so `0x8008911C` holds through a glide (`0x801DCC88..0x801DD044` step from the focus X block to
  the focus Z one). Its tail re-rolls the shake jitter about the mover's own pose,
  `FUN_801D9D30`'s arithmetic inline (`0x801DD264..0x801DD2F8`). The arming routine `FUN_801DD310`
  copies the live globals' low halves into the block and stores the duration as a halfword the
  tick reads signed. Port: `CameraMover::store_frame` and `arm`, held to both routines by the
  retail-exec differential.

Each frame the mover (`FUN_801DC0BC`, body `0x801DC104..0x801DD220`) computes:

```text
t = min(t + DAT_1F800393, d)
per axis (start s, end e):  s if e == s;  e if t >= d;  else s + curve_offset(e - s, t, d, curve)
```

`DAT_1F800393` is the adaptive frame-skip factor, so `t` counts **display frames** and `apply` is
a duration in display frames 1:1 (live-confirmed: `opurud`'s `apply 2300` beat advances its
progress exactly 30 per 30 display frames while the factor reads `3`). Arrival is exact, and on
`t >= d` the mover sets its own dead bit and frees the pair block.

| `curve` | shape | `curve_offset(k, t, d, ·)` |
|---|---|---|
| `2` | quadratic ease-**out** | `n = k*t; (n + (n/d)*(d - t)) / d` |
| `3` | quadratic ease-**in** | `((k*t)/d * t) / d` |
| `4` | ease-in-out | quad-in over `h = d>>1` to the midpoint `k>>1`, then curve `2` from there over `h` |
| `1`, and any other value | linear | `(k*t) / d` |

The double truncating divisions matter: `(k*t/d)*t/d` is not `k*t*t/(d*d)` in integer arithmetic.
Every axis uses the **same** curve, the three angles included (the mover re-reads the same
`actor[+0x50]` once per axis). The angles are lerped as plain integers over their raw 12-bit
values, with no shortest-arc handling. Mode 4 is the two-half integer curve, not smoothstep.
`FUN_801DB510` is not the mover: it is the **follow / scroll** camera (a `srav` lerp toward
`_DAT_801F2798`-table targets), a different mode of the same globals.

### Mover port and validation

[`legaia_engine_camera::camera_mover`](../../../crates/engine-camera/src/camera_mover.rs) is the
integer law verbatim, and both hosts draw a scripted shot from the globals it writes
([`frame_step::scripted_view`](../../../crates/engine-field/src/frame_step.rs)).

- Against a live headless capture of the retail mover, 2471 of 2480 sampled
  `(axis, start, end, t, d, curve) -> global` tuples reproduce exactly; the rest resolve under a
  1-6 display-frame read skew, except the two frames on which a new beat re-armed the block
  mid-read.
- The env-gated oracle
  [`camera_mover_recomp_oracle`](../../../crates/engine-camera/tests/camera_mover_recomp_oracle.rs)
  (`LEGAIA_RECOMP_TRACE_DIR`; see [recomp differential](../../tooling/recomp-differential.md))
  replays whole staged beats against per-display-frame captures of the opening chain and
  reproduces the snap, mode-1, mode-2 and mode-4 beats **bit-exact** per frame within the
  mover's 2-3-frame tick quantisation. Mode 1 measures linear on pitch/yaw across three
  independent beats.
- The `town01` arrival H glide (`P2[3] +0x00C4`, `op0 0x13`, `apply` 600, H 412 → 512) decodes
  and measures as **mode 4** - the H slot glides like every other slot. The disc-gated pin
  `town01_arrival_camera` holds the three arrival beats' decoded `(apply, mode)` staging.
- The `new_game_cutscene_intro_a` save state reads focus `(8640, 0, 10304)` (mode byte `0x10` =
  anchor-follow), pitch `180` (≈15.8°), yaw `-2967`, roll `0`, H `792`,
  `tr_eye = (260, 1293, 17145)`; the focus projects to screen
  `(792·260/17145 + 160, 792·1293/17145 + 120) = (172, 180)`, matching the party position in that
  frame. The captured RAM is a pose between two op-`0x45` keyframes (`opdeene` beat 0
  `tr_eye = (−740, 512, 16384)`, focus `(10816, ?, 12224)`; a later beat
  `tr_eye = (118, 2241, 20795)`, focus `(5824, ?, 1984)`).

A save state's GTE rotation matrix does not give `R`: it is the last-rendered object's composed
transform (row norms ≈ 6.0, the base-matrix world scale). Recover `R` from the angle globals.

<a id="the-smooth-camera-enhancement"></a>
## Smooth camera (enhancement)

The port draws the camera between retail's steps, so a glide moves on every vsync. Retail's mover
steps once a game frame, so a glide moves a whole frame step at a time and stands still on the
vsyncs between. `izumi`'s arrival glide (`apply 120`, linear) runs at step `4` and draws 15 poses
a second, each four vsyncs apart. The smooth camera is the default (`WorldToggles::smooth_camera`,
off under `pin_retail` / `--retail`):

- Each draw falls `phase` of the way through its game frame (`FrameClock::frame_vsync` over the
  frame's wait). The camera it draws is the stored pose plus `phase` of the move to the pose the
  next frame will store, that is, the mover advanced by the next frame's credit
  (`Camera::led_delta`). That pose is fixed in advance unless a beat re-arms the mover, and a beat
  that does re-arms from the stored pose, so the draw never feeds back.
- The stored poses are retail's integers; the draws between land on fractions of a unit, so a
  slow pan whose yaw moves a unit or two a frame does not stutter on the integer grid. Angles
  move on the mover's own linear 12-bit line, with no short arc, as retail's glide sweeps.
- A cut is a snap (`apply == 0`) or a scene change. Neither leaves a mover in flight, so the frame
  after it draws the snapped pose. A battle's camera has no fixed next pose, so its draw runs a
  battle frame behind instead ([the smooth battle
  camera](../battle-stage-camera/camera-shake-smooth.md#the-smooth-battle-camera-enhancement)).
- It is presentation-only. Both hosts lead only their draw-side camera resolve
  (`HostView::presented`, `scripted_view_led`); the camera globals, every simulation read of the
  view (the fog pool's shot and depth view among them) and the vsync a game frame opens on keep
  the stored pose. Under `pin_retail` the lead is always zero and the frame is the stored pose,
  bit for bit.

The follow arm draws a script's glide from the globals even before the zone camera has composed
the shot. Retail's view builder `FUN_800172C0` reads the globals on every build, so a shot staged
while the scene's arrival actor still counts down for an engaged player (`izumi`'s opening) is on
screen from its first frame (`ZoneFollow::script_view`).

### Stepped moves

Moves without a known next pose are drawn one frame step behind. The follow ease `FUN_801DB510`
steps the globals once a game pass toward the composed shot, and a record that re-applies or
re-stages its shot every frame (op `0x45` APPLY, or an `apply == 0` Configure in a loop) and the
camera-register ramps feeding the composer do the same, so each lands a whole step on one vsync
and holds on the vsyncs after it: a `town01` walk's follow pan holds on half its vsyncs. The
smooth camera draws such a move (`Camera::observe_present`, the `lag` of `DrawLead`) from where
the draw stood to the new stored pose, over the frame step after the move landed, as the battle
draw does. A new move picks up the share of the last one not yet shown, so the drawn pose never
jumps.

- The follow ease's step is `(gap >> s) + sign(gap)`, and the shift rounds down: a gap of `-1`
  steps `-2`, and the next pass steps back `+1`. While a steady walk drifts the shot down by a unit
  every few frames, the stored yaw reads `115, 113, 114, 112, 113`. One unit is about half a pixel
  on retail's 320 columns, which hide it, and two and a half at 1080 lines, where the picture rocks
  ten times a second. The draw therefore leaves out the part of a step that lands past the shot
  (`PresentLag::over`) and spreads each ease step over eight vsyncs (`EASE_SPAN`), so a drift of
  single units reads as an even turn.
- The focus a free-roam follow camera pins onto the player every vsync (`0x801DB820`) stays live.
  Under the smooth walk the figure moves every vsync, and a lagged focus would shake it on screen.
  A mode-5 fixed shot's focus ease and a script's focus are stepped moves.
- The shake jitter pair and focus Y stay live. A move made by a glide in flight is drawn by the
  lead above.
- A cut draws at once: a scene entry or a battle's return to the field, the follow camera's snap
  (`FUN_801DB8EC`), or any step past `480` angle units, `1800` eye-space units of the eye trio,
  `480` units of focus or `256` of `H` (the battle draw's cut rules,
  [`present.rs`](../../../crates/engine-field/src/camera/present.rs)).
- Presentation-only, as the lead is: nothing the simulation reads takes it, and the
  `smooth_follow_camera_disc` walk holds the stored globals, the player and the `rand()` stream
  identical vsync for vsync with the smooth camera on and off.

### Fog sheets

Under the smooth camera, fog sheets are projected again through the camera of each draw. The fog
pool walks once a game pass and projects its sheets through the pass's camera ([field ambient
FX](../field-ambient-fx.md)), while the frame draws the scene through the camera of its vsync.
Under the smooth camera and the smooth walk the two part between passes and the sheets stood on
the screen while the scene slid under them, by up to `7` px on a `vell` walk. Each sheet keeps the
inputs its half was emitted from (`FogQuad::source`), and under the smooth camera a draw through a
moved camera projects it again through that camera (`World::fog_reprojection`,
`FogQuad::reproject`, the same `FUN_8003F86C` port). Through the pass's own camera the sheets are
the pass's, bit for bit.

<a id="the-izumi-arrival"></a>
### `izumi` arrival glide

The port's `izumi` entry stages the glide above (`apply 120`, curve `1`, from pitch `275`, yaw
`-120` and eye `(675, 1474, 14790)` to `155`, `-40`, `(275, 934, 7110)`) and runs it at step `4`.
No retail state holds a first visit yet, so the glide's start, end and per-frame poses on a first
visit stay unmeasured. The film of a revisit is in the [case notes](case-notes.md#izumi-revisit).

<a id="what-a-build-census-actually-measures"></a>
## View builds per frame

Retail usually builds the view matrix two or three times in a field frame, not once.
`FUN_800172c0` has seventeen `jal` sites: four in `SCUS_942.54`, eleven in slot-A overlay images
and two in the slot-B image PROT 0901. A field frame usually runs three of them, in this order:

| Build | Site | Where |
|---|---|---|
| A | `0x801D0F90` | field overlay 0897, inside `FUN_801D0D38` |
| B | `0x801D1854` | field overlay 0897, where the branches of the player tick `FUN_801D1344`'s camera update join |
| C | `0x80016670` | SCUS, the frame driver `FUN_80016444`, once a pass |

(A probe that reports `0x801D0F98` / `0x801D185C` / `0x80016678` is printing `ra`, the `jal`
address plus eight.) A capture that taps the builder's entry, the `TR` it leaves and the OT link
helper `FUN_8003D2C4`
([`autorun_view_build_attribution.lua`](../../../scripts/pcsx-redux/autorun_view_build_attribution.lua),
`capture`) attributes prims to whichever build's matrix was live:

- The count is per field frame, not per vsync, and site A is optional. Over a world-map-to-town
  entry, 749 of 1800 vsyncs carried any build; 389 ran `A -> B -> C` and 313 ran only `B -> C`. A
  static town scene split 504 / 396. The order, when a site runs, is fixed. On a settled state the
  [eye-seed
  probe](../../tooling/pcsx-redux-automation/probe-details-2.md#autorun_scene_entry_eye_seedlua)
  finds all three on each vsync that has any.
- The scene draws under A and B; no geometry is drawn under C. The link helper's `$a1` is the
  prim, and a linked PsyQ prim's GPU command code is the byte at `a1 + 7`, so links split into
  polygons (`0x20..0x3F`, the scene) and rects / sprites (`0x60..0x7F`, the UI layer). Over three
  runs (two static towns and a `map01` -> `town0c` crossing) 4289 polygons were linked: 3861 (90%)
  with A's matrix live, 428 with B's, **zero** after C. C's whole share is attribute packets and
  2D rects (14 of 31046 links in the town-entry run; 16810 followed A, 3562 B, and 10472 landed
  before the vsync's first build, inheriting the previous one's matrix).
- Two builds of one vsync rarely differ. Across the 749 build-carrying vsyncs, exactly one had two
  builds read different camera words - B against C, the build the frame does not draw under.
- The two slot-B sites draw the overworld sky band and are not a camera. The capture recorded
  builds returning to `0x801F7428` and `0x801F761C` (sites `0x801F7420` / `0x801F7614`), always
  last and always together (47 of each). The image is **PROT 0901**, the world-map render module,
  resident on the `map01` run. Both sites are in `FUN_801F73E4` (608 bytes,
  `0x801F73E4..0x801F7644`): it saves the yaw word `_DAT_8007B792`, **zeroes it in the first
  `jal`'s delay slot** and rebuilds; draws the overworld sky band - up to five clipped `SPRT`s and
  a draw-mode packet, linked through `FUN_8003D2C4` off the scratchpad prim cursor `0x1F8003A0`,
  colour chosen by story flag `0x14C` through `FUN_8003CE64`; then restores the yaw and rebuilds
  again. No polygon follows either slot-B build.

Two further readings come from the same runs. The TMD renderer `FUN_8002735C` was entered **zero**
times, so a town's polygons on these frames come from the per-prim path, not the mesh path; and
links that land before a vsync's first build are bucketed apart and are 2D in every run but one.

## Camera roll (slot 2)

Retail authors camera roll, and the engine composes it. Slot `2` is the third angle
`FUN_80026988` reads when `FUN_800172C0` builds the camera matrix - the third factor of
`Rx * Ry * Rz`. (The per-node variant `FUN_8001CF50` hands the same global to `RotMatrixZ` at
`0x8004638C` unless the node's `+0x52` bit `0x200` is set, `0x8001CFD0..0x8001CFE8`.) Nothing in
the field-camera build path zeroes it: `FUN_801DAB90`, `FUN_801DB8EC` and `FUN_801DBE9C` never
touch `_DAT_8007B794`, and the only write that clears it is the scene-entry reset
`FUN_80025C24`. On the world map the same global is the top-view **azimuth** - the same Z
rotation seen from a top-down camera ([`world-map.md`](../world-map.md)).

Eight scenes stage a non-zero roll, from a `10`-unit (0.9 deg) lean to `-660` (-58 deg):
`edstati3` (an ending cutscene), `station3`, `map03`, `nilboa`, `taiku`, `korout`, and the two
Ra-Seru scenes `juui1` / `juui2`, which carry the two steepest tilts. Each such beat
carries the full nine-slot mask and holds the same tilt across the beats of its shot. Per-scene
values are on
[`re-settled-threads.md`](../../reference/re-settled-threads/rendering-camera.md#does-any-retail-shot-author-a-non-zero-camera-roll);
the executing oracle is `crates/engine-core/tests/thread_camera_roll_execution.rs`.

Engine side: `Camera::roll`, the shared op-`0x45` decode `camera_view::cutscene_view`, the
shared projection `psx_camera::psx_camera_vp` (rotation `Rx * Ry * Rz`), and the mover's third
axis, so a roll glides on the beat's own curve. Both
hosts frame the shot from that one decode and that one matrix.
