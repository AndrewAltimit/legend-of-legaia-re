# Renderer: the field view matrix

Part of [the renderer](../renderer.md): where `TR` comes from, the rotation's precision and camera-relative nodes.

**`FUN_800172C0`** turns the field camera's ten globals into GTE control registers. It runs
per field frame and not per vsync, usually [two or three times in a
frame](../cutscene/timeline-model.md#what-a-build-census-actually-measures). The field per-frame controller `FUN_801D1344` calls it at the end of its tail
(`0x801D1854`), and every minigame overlay and the world-map renderer call it too. There
are four `jal` sites in `SCUS_942.54` and thirteen across the based overlay images:
field `0897` (three), fishing `0972` (four), world-map renderer `0901` (two), monster
test `0981` (two), slot machine `0975` and Baka Fighter `0976` (one each); the
monster-test siblings `0982..0987` repeat the `0981` site over the same bytes.

```mermaid
flowchart TD
    A["Light angles 0x8007B780..84"] --> B["FUN_80026988 -> 0x1F8003A8<br/>SetLightMatrix"]
    C["Camera angles 0x8007B790..94"] --> D["FUN_80026988 -> 0x1F8003C8<br/>Rot(pitch, yaw, roll)"]
    E["Base matrix 0x8007BF10<br/>per-mode scale S"] --> F["MulMatrix0<br/>S * Rot"]
    D --> F
    G["Eye trio 0x800840B8/BC/C0"] --> H["TransMatrix<br/>TR = raw trio"]
    F --> H
    I["Focus 0x80089118/1C/20<br/>negated anchor"] --> J["MVMVA, cv = TR<br/>t = S*Rot*(-focus) + eye"]
    H --> J
    J --> K["SetTransMatrix<br/>final GTE TR"]
```

It runs eight `jal`s in five steps:

1. `FUN_80026988(gp+0x468, 0x1F8003A8)` builds a rotation from the *light*
   angle trio `0x8007B780..84` (a half-turn added on X) and `FUN_8005B648`
   uploads it. This is the light matrix, not the view.
2. `FUN_80026988(0x8007B790, 0x1F8003C8)` builds `Rot(pitch, yaw, roll)` from
   the camera angle trio into a scratch `MATRIX`.
3. `FUN_8005B3A8(0x8007BF10, 0x1F8003C8)` (`MulMatrix0`) folds in the **base matrix**.
   `_DAT_8007BF10` is a per-mode uniform scale: in a live `town01` state it is
   `24576 * I`, i.e. **6x** (GTE `4096` = 1.0).
4. `FUN_8005B4B8(0x1F8003C8, 0x800840B8)` (`TransMatrix`) copies the
   eye-space translation trio `_DAT_800840B8/BC/C0` into the matrix's `t` at
   `+0x14` as three 32-bit words, and `FUN_8003D1A4` uploads all eight
   control words, so `TR` is briefly the raw trio. `FUN_8003D344(sp+0x18,
   0x1F8003DC)` then `MVMVA`s the focus trio through the scaled rotation with
   `cv = TR` and writes `MAC1..3` back into the same `t`
   (`0x1F8003C8 + 0x14 == 0x1F8003DC`).
5. `FUN_8005B6A8(0x1F8003C8)` (`SetTransMatrix`) uploads that `t` as the
   final GTE `TR`.

The field transform is therefore

```text
screen = proj(H) * (S * Rot * (v - focus) + tr_eye)
```

with `S` the base-matrix scale and `tr_eye` in **unscaled** GTE units. There is no
eye-back depth constant in the chain: the live trio is the eye-space offset. A renderer
that draws geometry at `1x` reproduces the frame by dividing the trio by `S`, since the
perspective divide is invariant under a uniform scale of the whole eye-space vector.
`engine-field::camera_frame::FIELD_CAM_DEPTH` is derived from that rule, and the offset
trio of an op-`0x45` shot goes through it too ([`cutscene.md`](../cutscene.md)).

Details that matter to a port:

- **The focus is X and Z only.** It is read as the low signed halfwords of
  `_DAT_80089118/1C/20` (three `lhu` at `0x80017358..0x80017360` into a stack
  `SVECTOR`), and those globals already contain the **negated** anchor. In the field
  only X and Z are written (`FUN_801DBE9C`'s retail leg and the focus clamp
  `FUN_801DAA50`), and the Y global measures `0` on every sampled field frame while the
  player's footing is not `0`. The camera's vertical framing comes from the composed eye
  Y. The port uses the zeroed focus wherever a zone camera is active
  (`engine-world-views::camera_view`) and falls back to the player's sampled floor only
  in a world with no terrain to compose an eye trio from.
- **The roll is always the third camera angle.** Step 2 reads `0x8007B794` beside pitch
  and yaw. The field-entry reset `FUN_80025C24` zeroes it and the follow ease has no
  roll entry, so a plain follow frame is level. An op-`0x45` shot's slot `2` writes the
  roll, and the port's view applies it in every camera mode that frames through the
  globals, the follow camera included (`engine-world-views::camera_view`). `edstati3`'s
  Karisto vignette stages roll `10`, about `0.9` degrees or `3` px across the frame,
  which a follow camera fixed at roll `0` drew level
  (`credits_edstati3_fullscreen_pcsx`).
- **The staging descriptor at `0x801F3580` is not in this chain.** The composer's
  staging focus at `+0x1A/+0x1E/+0x22` does include the footing, but the view build
  reads the live globals only.
- **The d-pad remap depends on the framing.** Retail remaps the pad heading in 45-degree
  steps (`func_0x800467E8`); the port's version is `World::remap_pad_direction`, driven
  by `World::field_pad_ring_rotation`. With a heading of only four cardinals, the
  measured framing tilts the screen path of a held `Up` past the `|dx| < 0.5 * |dy|`
  threshold of the compass rule.
- **`FUN_80026F50` is a different mode's build.** It has one caller (`0x80026DE0`),
  builds the same shape from the ROM-constant base matrix at `0x80010B84` (`16384 * I`,
  4x) and copies the trio's low halfwords sign-extended, with no focus `MVMVA`. It never
  runs in the field.
- **The field-entry reset `FUN_80025C24` writes three different values**:
  `0x800840B8 = 0`, `0x800840BC = -0x100`, `0x800840C0 = 0x4024`, plus the
  angle trio `(0x1B8, 0x64, 0)`. The `addiu v0, v0, 0x40b8` after its first
  store (`sw zero` at `0x80025C28`) re-bases the next two.

The field-camera `TR` probe (`scripts/pcsx-redux/autorun_field_camera_tr.lua`)
confirms the formula on every sampled frame across three field states,
including frames where the staging trio differs from the live one;
`0x8007BF10` reads `0x6000` throughout. See
`ghidra/scripts/funcs/800172c0.txt`, `80026988.txt`, `8005b3a8.txt`,
`8005b4b8.txt`, `8005b6a8.txt`, `8003d344.txt`, `8003d1a4.txt`.

<a id="the-rotations-precision-q312-against-the-ports-f32"></a>

## Rotation precision

`FUN_80026988` forms the camera rotation in q3.12 from the truncating sin
LUT, with every product shifted down on its own. Both play hosts build the camera
from the shared `engine-camera::psx_camera::camera_rotation`. In PSX mode that is
retail's matrix (`camera_rotation_q12`, switched by `set_fixed_point`; see [whole
units inside the limits](limits.md#whole-units-inside-the-limits)). Otherwise it is the same
`Rx * Ry * Rz` product in `f32`. The two differ by at most about 2.4/4096 in any
element over the camera angle trios of the 98 catalogued mednafen states.

Projecting a uniform sample of the view volume through both rotations (4000 points per
state over the 320x240 screen and eye depths 1000 to 20000, each state's own `H` and eye
trio) moves 0.8% of points by half a pixel or more. The median per-state worst case is
0.18 px; the worst is 3.0 px on `ending_vignette_fullscreen`, whose eye trio is 25,888
units back. The sample gives a bound on the effect; it does not count changed pixels.

The clean picture keeps the `f32` product because the fixed-point one is visible in
motion. At a 960x720 window the battle's opening orbit moves the backdrop `2.04..2.09`
pixels a tick under exact sines and `1.98..2.18` under the q3.12 matrix. The 320x240
vertex snap hides that unevenness, and a clean window does not.

## Camera-relative nodes: `FUN_8001CF50`

A render node whose `+0x52` has any bit of `0x780` set is not drawn with the
camera matrix. The render dispatcher `FUN_8001ADA4` (`andi v0,v0,0x780` at
`0x8001B374`, `jal` at `0x8001B3A0`) and the animated mesh renderer
`FUN_8001B964` (`0x8001BA0C` / `0x8001BA24`) send such a node through
`FUN_8001CF50`, the camera build's per-node variant (the camera matrix
itself is the chain above). It rebuilds the camera rotation from the same
angle trio with the flagged axes left out and multiplies the node's own
matrix, scaled six-fold, onto it. Every other node takes `FUN_8005B3A8`
against the camera matrix at `0x1F8003C8`.

| Bit | Effect |
|---|---|
| `0x80` | skip pitch |
| `0x100` | skip yaw |
| `0x200` | skip roll |
| `0x400` | replace the rotation with the base matrix and `MVMVA` the node's position through it: the node is placed in view space, locked to the camera. Tested first (`0x8001CF7C`), so it takes priority over any skip bit |

What each case leaves in the node's matrix slot (`0x1F8002D4`), from the
disassembly (`FUN_8005B3A8` is `MulMatrix2`, writing `a0 * a1` back into
`a1`; `FUN_8005B4E8` scales the matrix by a vector):

| `+0x52 & 0x780` | Matrix | Translation `TR` |
|---|---|---|
| clear | `S_b * R * N` (camera matrix `0x1F8003C8`, which carries the base) | `+0x2C`, the full-camera view position |
| skip bits only | `P * 6 * N` - `P` the camera rotation minus the flagged factors; `6` is the literal `0x6000` at `0x8001CFFC`, not the base | `+0x2C`, unchanged |
| `0x400` | `S_b * N` (`FUN_8003D1A4` loads the base block `0x8007BF10`, zero translation) | `+0x2C = S_b * (+0x14)`, written by `FUN_8003D344` |

`N` is the node's own Euler matrix (`FUN_80026988` over `+0x24`, scaled by
`+0x72`) and `S_b` the base scale - `6x` in the field and on the overworld,
`4x` in battle - so a camera-relative part in battle draws at one and a half
times a plain part's size.

<a id="the-node-matrix-lives-on-halfword-lanes"></a>

### Halfword overflow in the node matrix

Every stage that builds the node matrix stores `4096 = 1.0` in a signed halfword.
`ScaleMatrix` (`FUN_8005B4E8`) shifts each product down 12 and keeps its low halfword,
so an element past `8.0` wraps to its negative; `MulMatrix` (`FUN_8005B3A8`, an `MVMVA`
with `lm = 0`) saturates it at `0x7FFF`. A `+0x72` past `0x7FFF` therefore turns the
node inside out before the camera stage, and the `* 6` of the skip case wraps any
element past `0x1555` (`8 / 6`).

For example, arm 17 of Mule's module places its spray at the TR z global `9830` (`2.4`).
The product is `14.4`, which wraps to `-1.6`, so the spray draws at a ninth of the size
and reflected through the node. In the clear and `0x400` cases the camera or base
matrix's `MulMatrix` saturates an element past `8.0` instead (`S_b * s` above `8` with
the node's rotation lined up on an axis).

The draw-kind-4 case continues into the same model draw (`case 4` runs its emitter and
falls through into `case 5`), so a ring-builder node goes through the same halfwords.
Port: `gte::wrapped_node_basis`, applied by both hosts through
`effect_draws::effect_model_draws` only when an element leaves the halfword, so every
other node draws as it would without it. Grade `disassembly` + `capture` (`s9B` arm 18,
the sphere at retail's size).

<a id="who-carries-the-flags"></a>

### Nodes that carry the flags

Across the 98 mednafen states, 334 of the 3956 nodes on the actor lists have one of
these flags. Nearly all are move-VM parts (`FUN_80021DF4`, written by move-VM op
`0x15`): `0x380` (a screen-aligned billboard) on battle-effect parts, `0x100` / `0x180`
on field and overworld parts, and `0x400` on summon casts. On the overworld walk the
camera yaw is `0`, so `map01`'s `0x100` kind-4 column draws the same either way.

Over every op-`0x15` site in the scenes' stager records and the slot-B spawn records the
words are `0x20`, `0x80`, `0x100`, `0x180`, `0x300`, `0x380`, `0x400`, `0x500`, `0x580`
and `0x780` (`crates/engine-scene-host/tests/move_ctrl52_census_disc.rs`). The lone
`0x80` (pitch skipped, yaw and roll kept) is `urudre1` stager record 14's. It comes
after an ext `0x37` branch that jumps the record's first `HALT`, so a scan that stops at
the first `HALT` misses it. The game does use it. `urudre1` is Vahn's dream at Uru Mais.
Its walk-on band at tile `(97, 10)` starts cutscene record `P2[1]`, whose `34 30 05`
installs stager record 6, whose op `0x25` spawns record 14 as a run of `0x4000`
sprite-arm quads (`crates/web-play/tests/dream_yaw_part_page_ladder.rs` plays it).

<a id="a-0x400-nodes-0x14-is-an-eye-space-offset"></a>

### Position of a `0x400` node

The position in `+0x14` of a `0x400` node is an eye-space offset. It comes from the
part's own op `0x07` WORLD_SET, moved on by the part tick's motion block (`FUN_80021DF4`
`0x800228A0..0x80022B90`, which integrates `+0x3C..+0x40` as velocities). The retail
camera-locked parts are at `(0, -192, 1536)` in `cort_mystic_circle_mid_cast` (PROT
0938), `(0, 0, 256)` in `cort_evolved_ultra_charge_mid_cast` (0962) and on the
`z = 2048` plane in `horn_summon_mid_cast` (0930), with `+0x2C` equal to `S_b` times
each. None of them is near the cast target.

**The field decoration pass has its own copy of the skip code**, keyed on the cell
record's flags. In `FUN_801F7088`, `+0x12 & 0x380` (`0x801F770C..0x801F7718`) loads the
base matrix and post-multiplies `RotMatrixX(pitch)` unless `0x80`, `RotMatrixY(yaw)`
unless `0x100`, `RotMatrixZ(roll)` unless `0x200` (the angles `_DAT_8007B790..94`), then
the record's own `+0x08 / +0x0A / +0x0C` rotations. With no flag set, those rotations go
on the full camera matrix. There is no `0x400` case and no `6 / S_b` factor.
<a id="a-placed-object-carries-its-records-bits"></a>

**A placed object has the flags in its actor's `+0x52`.** `FUN_80020F88` copies the
record's `+0x12 & 0x3E8` into the actor (`0x80021004..0x80021010`), and the dispatcher's
static-object case sends an actor with a `0x780` bit to `FUN_8001CF50`
(`0x8001B36C..0x8001B3A4`). An object on a building or a table therefore turns to the
camera as a part does, with the `6 / S_b` factor. `vell`, `concnow`, `doman`, `eddoman`,
`uru`, `koin1b`, `koin3`, `koin6` and `conc2` place such records, none bound to a clip:
the light in the laboratory's glass tube (two records, `0x180`), `koin6`'s lanterns
(`0x100`).

Port: `gte::placed_object_facing_model`, applied per frame by both hosts. In PSX mode
`GteDrawCamera::draw_registers` reads the skip case's whole `RT` back off the eye rows.
The test is `crates/engine-scene-host/tests/placed_facing_disc.rs`. With it
`credits_eddoman_fullscreen_pcsx_displayed` reads `1.000` and `koin6_field_route_walk`
is exact.

About a third of the field maps have such cells: `rugi`'s candle glows (`0x80`, a
vertical quad that stays square to the lens), the `vell` / `vozz` forest trees
(`0x180`), the `0x380` billboards of `deene` and `retona`.

<a id="a-cells-own-tilt-is-authored-and-it-rests-on-the-floor"></a>

### Rotation of decoration cells

The record
rotations are applied whatever the flags (`0x801F779C..0x801F77E4`:
`RotMatrixX(+0x08)`, `RotMatrixY(+0x0A)`, `RotMatrixZ(+0x0C)`, each skipped
when zero), after the cell's world Y is set to the corner-average floor plus
`+0x02`. `dolk`'s toppled jars are such cells: pack mesh 24, a jar 128 units
long and 32 in radius, placed at `y_off = -32` with a roll of `0x400` (cells
`(91, 74)` and `(91, 79)` of the chest room) or a near-quarter roll and a
yaw. The roll lays the jar on its side, so its radius is the lift, and the
lowest vertex sits on the floor. Because the camera is high and there is no
contact shadow, a jar lying against the wall can look as if it hangs in the
air. The port places them
from the same record, through the same `Rx * Ry * Rz` composition.

### Port

Both hosts implement the skip bits and the `0x400` case.

- *Move-VM parts.* Every part draw record has the node's `+0x52` word as
  `flags_52` (`SummonPartDraw`, `RibbonDraw`). Each host's part pass - the
  native window's `build_summon_and_move_fx_part_draws` /
  `build_field_fx_part_draws`, the play page's `build_battle_fx` /
  `build_field_fx` - composes the part with
  `render-kernels::gte::camera_relative_model_prefix` in place of its translation,
  through the one placement kernel `gte::part_model_place`. The hosts always
  apply their view matrix, so the kernel computes a matrix that gives the
  retail result once the view matrix is applied:
  the skip arm is the basis `(6 / S_b) * R^T * P` (`P` from the
  port `camera_view_rotation`), the `0x400` arm is `R^T` at the world point
  that the full camera maps to the locked eye offset.
- *Battle Y.* The hosts' battle view-projection ends in the `scale(1,-1,1)`
  that cancels the per-model Y-flip, so a node at retail `+0x14 = p` is
  placed at `(x, -y, z)` on both the plain and the skip arm. Placed at `p`,
  an off-floor effect draws mirrored through the floor
  (`vera_summon_mid_cast`'s glows over the target's raised hand).
- *Rotation.* The dispatcher builds a node's rotation from its trio
  `+0x24 / +0x26 / +0x28` with `FUN_80026988` (`0x8001B2A4..0x8001B2CC` in
  `FUN_8001ADA4`), `Rx * Ry * Rz` in retail's frame. Both hosts take it from
  `gte::part_rotation`, which conjugates it by the battle frame's flip
  (`Rx(-x) * Ry(y) * Rz(-z)`) and gives the field frame the product unchanged.
  With a yaw-first, unflipped product, a part turned about two axes (Gimard's
  fire tunnel in `gimard_burning_attack`) draws at the wrong angle.
- *No prefix.* A part with no `0x780` bit does not get a prefix. Neither does a part
  drawn from a host's own camera (the debug orbits, the overworld top view), because
  there is no retail rotation to undo.
- *Summons.* `engine-effects::summon` runs a camera-locked part through the
  motion block and lets the part's program set its position; its translation
  glide, which snaps a part to `origin + anim bank`, is kept for world-space
  parts only (`summon_camera_locked_retail_capture` pins the three states
  above). The Baka Fighter cameo is the same `0x400` shape written as its own
  placement ([`minigame-baka-fighter.md`](../minigame-baka-fighter.md)).
- *Decoration cells.* Both hosts rebuild a flagged cell per frame as
  `T(pos) * K * R_record` with `K = R^T * P` (`gte::decoration_cell_basis`;
  the native terrain draws, the play page's `field_terrain_facing`).

### Capture evidence

Across the mednafen library every flagged part-tick
node's `+0x2C` is the scratchpad camera matrix `0x1F8003C8` applied to
`+0x14` on the skip arm, and `S_b * (+0x14)` under `0x400`. Two kinds of node
do not match, both because of timing. A part spawned this frame still has the
`+0x2C` of whatever used its slot before, and in one state the camera moved
between the node's update and the view build.

The drawn frame was checked on the hit spark in `battle_melee_hit_spark`: twelve `0x380`
parts, each one `±16` quad, under a camera yawed `2925`. Retail draws them as
axis-aligned squares of `7` and `14` px for `+0x72` `0x800` and `0x1000` at
depth about `3500` - the size the `0x6000` literal gives, where the `4x`
battle base would give about `5` and `9`. Projecting each quad through the
hosts' composition (`T(pos) * K * N` under the full camera, `H`, `OFX = 160`,
`OFY = 114`) puts every corner within 1.5 px of a packet in retail's primitive
pool, and does the same for `opdeene`'s two camera-locked quads. Overworld parts are
left out of the packet compare, because the curvature table bends their `SY`
after projection. Test `engine-ui/tests/camera_relative_retail_oracle.rs`
(save-library gated).
