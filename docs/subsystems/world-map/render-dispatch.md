# World map: render dispatch and the ripple effect

Part of [the world map subsystem](../world-map.md): how the main executable calls the overlay to
draw a frame, and the full-screen ripple that three scenes use.

The render tick is in the main executable and calls into the overlay. The cell sweep and ground
emitter are under [terrain and geometry](terrain-load.md).

<a id="per-frame-dispatch-scus-resident"></a>

## Frame handlers

Two handlers from the 28-mode dispatch table at `0x8007078C`
([game-mode state machine](../../reference/functions/game-modes.md#game-mode-state-machine))
reach the render tick:

| Address | Mode-table role | Tick call |
|---|---|---|
| `FUN_80025EEC` | Default per-frame handler (used by 12 of the 14 per-frame modes - not world-map-specific; disc-confirmed by `legaia_game_tables::mode_table`). | `FUN_8001698C` → `FUN_80016444(1)` → `FUN_80016B6C`. |
| `FUN_80025F2C` | Mode 13 (MAPDSIP MODE) - field/world-map display per-frame handler. | `FUN_8001698C` → `func_0x801CE850` (overlay entry) → `FUN_80016444(0)`. |

`a0` controls whether `FUN_80016444` skips its early `FUN_8005FB84` block (mode 13 skips it). Both
reach the ripple branch deeper in the function, so the ripple can draw from any of the 14 modes
that route through `FUN_80016444` whenever the submode register holds `2`.

### Mode 12, entry to the map display

Mode 12 (MAPDSIP INIT), `FUN_80025DA0`, swaps the map-display module in over the field overlay's
head:

1. It saves the field overlay's slot-A head (`*0x8001038C` = `0x801CE818`, `0x4000` bytes) into a
   scratch buffer.
2. It loads PROT 981 over it (`FUN_8003EBE4(0x56)`) and calls the display module's init
   `0x801CF4AC` (file `+0xC94`).
3. The module seeds the scratchpad display-list base `0x1F800314` from world-state globals (player
   pos `0x800840B8`, scroll vec `0x80092118`) and runs its display state machine over the
   still-resident 0897 body (it reads `0x801D5334`, beyond its swap window).
4. On mode exit `FUN_80025DA0` restores 0897's head and re-enters it (`0x801CE8CC`).

See [`boot.md`](../boot.md#game-mode-state-machine).

<a id="fun_80016444---scus-world-map-render-tick-1352-bytes"></a>

## Render tick `FUN_80016444`

`FUN_80016444` (1352 bytes, entry `(submode_flag)`) runs one frame's passes: five tick walks
([`FUN_8002519c`](render-paths.md#per-frame-render-pass-iterator---fun_8002519c)), six render
walks ([`FUN_8001ADA4`](render-paths.md#per-actor-render-dispatcher---fun_8001ada4)), the cell
sweep through `FUN_8001D058`, and a gated direct call into the ripple emitter:

```mips
80016750  lui   v1, 0x8008
80016754  lw    v1, -0x43c4(v1)        ; v1 = _DAT_8007BC3C (submode register)
80016758  li    v0, 0x2
8001675c  bne   v1, v0, 0x8001676c     ; skip unless submode == 2
80016764  jal   0x801d7ea0             ; -> overlay-resident emitter
```

The register `0x8007BC3C` has six SCUS write sites, in `FUN_80016230` (a set / clear pair),
`FUN_80025980`, `FUN_80025DA0` and `FUN_8001D424`; the one that stores `2` enables the ripple
branch.

<a id="fun_801d7ea0---world-map-poly_ft4-batch-emitter-832-bytes"></a>

## Ripple emitter `FUN_801D7EA0`

`FUN_801D7EA0` (832 bytes, entry `()`) redraws the finished frame as 224 one-pixel scanline bands
whose horizontal extents follow a sine table, which bends the picture row by row. The port and
older notes call it the horizon emitter. It draws once per arming, gated by `_DAT_801F351C`:

```c
if (_DAT_801F351C != 0) {
    _DAT_801F351C = 0;                   // self-clear gate
    iVar11 = 4;
    local_30 = 0x2C808080;                // POLY_FT4 GP0 cmd + neutral grey
    uVar6 = _DAT_801F3518
          + DAT_1F800393 * _DAT_801F3524; // angle += per-frame-tick * step
    _DAT_801F3518 = uVar6;
    local_3c = _DAT_801F3520;
    local_34 = _DAT_801F3520 / 5;
    local_38 = _DAT_801F3520 - local_34;
    do {
        iVar10 = trig[(uVar6 & 0xFFF)];   // table behind _DAT_8007B81C
        // emit one scanline band - see the packet table below.
        ...
        uVar6 += 0x10;
        iVar11++;
    } while (iVar11 < 0xE4);              // 224 iterations
}
```

`_DAT_8007B81C` is a **pointer** to a `0x1000`-entry `i16` sine table
([`memory-map.md`](../../reference/memory-map.md)), indexed `(angle & 0xFFF)`; the [move
VM](../move-vm.md) and [effect VM](../effect-vm.md) also index it. `FUN_80026BE0` stores
`&DAT_80070A2C` into `_DAT_8007B81C` and that address `+0x800` (`&DAT_8007122C`) into
`_DAT_8007B7F8`. Entry `0` of the first is `0` and entry `1024` is `4096`, while entry `0` of the
second is `4096` and entry `1024` is `0`. `0x800` bytes is 1024 halfwords, a quarter turn, so
`_DAT_8007B7F8` is the cosine view of one `4096 * sin` table.

<a id="per-iteration-packets"></a>

### Packets per band

Each of the 224 iterations emits a **one-pixel-tall horizontal band** at
`y_top = i - 4`, `y_bottom = i - 3`, painting scanlines `0..=223`:

| Packet | Chain tag | Contents |
|---|---|---|
| `POLY_FT4` | `0x09000000` | Band's left half. Code+colour `0x2C808080`, tpage `0x0100`, `u` 0/0xFF, `v` 1/2. |
| `POLY_FT4` | `0x09000000` | Band's right half. Same code+colour, tpage `0x0103`, `u` 0x3F/0x7F, `v` 1/2. |
| `LINE_F2` | `0x03000000` | Full-width (`0..0x140`) near-black scanline at `y_top`; code+colour `0x40010101`. |
| `MoveImage` | 6-word `DR_MOVE` | VRAM row blit, source `(0, i + band_off)` sized `0x140 x 1`, destination `(0, 1)`. |

That is four prims per iteration, 896 per call. `band_off` is `0` normally and `0xF0` when
`_DAT_8007B74C != 0`, an alternate source band, the only thing that flag changes.

### Horizontal extents

Three x coordinates per band, from the staged scale and the per-row trig
sample `c`. Every term is truncated to `i16` individually before the adds:

```text
half = scale >> 1;  lo = scale / 5;  hi = scale - lo
x_a  = -half - ((half * c) >> 12)
x_b  = x_a + ((hi * c) >> 12) + hi + 0xFF
x_c  = x_b + lo + ((lo * c) >> 12) + 0x40
```

Quad 0 spans `x_a..x_b` and quad 1 spans `x_b..x_c`, without a gap.

The persisted angle (`_DAT_801F3518`) is stored **before** the loop, so it advances only by
`tick * step` per call; the per-row `+= 0x10` affects the loop alone.

The call comes from a direct `jal` in SCUS, so a reference sweep of the overlay alone does not
find the caller.

Port: `legaia_engine_field::world_map_horizon::emit_horizon`, driven from the
controller's gate consumer (`WorldMapController::run_horizon_emitter`).

<a id="gate-arm-chain---fun_801d1344---fun_801d8258"></a>

## Arming the ripple

| Address | Role |
|---|---|
| `FUN_801D1344` | The field overlay's **player master frame handler** (1332 bytes; function-pointer-only entry). One early leg is the gate arm: when `_DAT_8007BCD0` or `_D4` is non-zero it forwards `_DAT_8007BCD0/_D4/_D8` to `FUN_801D8258` as scale / step / OT layer (`jal` at `0x801D1470`). Every capture at this VA holds the same body. Port: the Field arm of `World::tick` (scoped `PORT: FUN_801d1344`). |
| `FUN_801D8258` | 40-byte gate setter. Writes `_DAT_801F351C = 1`, then `_DAT_801F3520 = param_2`, `_DAT_801F3524 = param_3`, `_DAT_801F3528 = param_4`. Its first argument is unused. |

The gate flag is field-overlay data (PROT 0897's image runs to `0x801F3817`), so it is reloaded
with the overlay and does not survive a swap. `FUN_801D7EA0` is the one routine that reads and
clears it.

### Scenes that use it

Three scenes use the ripple, and none of them is the overworld. The three words are field-VM op
`0x4C` nibble-4 subs `A` / `B` / `C` ([`script-vm-menuctrl.md`](../script-vm-menuctrl.md)), and a
disc-wide walk of every scene MAN's records finds them in `ropeway` `P2[31]`, `rugi` `P2[63]` /
`P2[64]` / `P2[67]` and `uru` `P2[29..36]` (`engine-scene` test `horizon_gate_op_census_disc`).
Each site sets the layer word to `2` (`4C 4C 02 00 00 00`) and ramps the scale and step words up
and back down (`rugi`: `4C 4A 96 00 3C 00`, `4C 4B 64 00 3C 00`, later the same pair to `0`).

Each band is the display row itself: the `MoveImage` copies row `i` of the frame just drawn to the
scratch row `(0, 1)`, the line clears the row near-black, and the two quads draw the copy back
stretched across `x_a .. x_c` (`u 0 .. 255`, then `255 .. 319`). The ripple therefore warps
whatever was drawn deeper than its layer.

Retail does draw the ripple. The cutscene recording `ropeway_p2_31`
(`captures/film-retail/cutscene/`, PCSX-Redux) shows the door, the stairs and the
pillars bent row by row while the record's ramp is active, and straight again once the
script has ramped the words back to `0`. The SCUS draw gate (`_DAT_8007BC3C == 2`) is
therefore open in that scene. In `uru_p2_29` the words are set only once the frame has
gone dark, so neither side shows it. A row-to-row shift count over the shots does not
separate the ripple from the scene: the port's frames of the same record score alike
with the pass on and off.

### Port of the ripple

The port keeps the three words in every field scene (`World::field_ripple`, `engine-core`
`world/field_ripple.rs`). The op writes a word, or ramps it from its live value over the op's tick
count through the ramp scheduler. Each Field or WorldMap game frame arms the emitter as
`FUN_801D1344` does when the scale or the step is non-zero, runs `emit_horizon` and keeps the
angle.

The order inside the frame follows a PCSX-Redux trace of the three words and the emitter's
`_DAT_801F3518` / `_DAT_801F3520` / `_DAT_801F3524` across `ropeway` P2[31] (`4C 4A 50 00 00 00`,
a wait `4A 0A 00`, then `4C 4A 00 00 F0 00`):

- The arming code reads the words the previous frame left. A word written on one frame
  reaches `_DAT_801F3520` on the next, and the angle steps `DAT_1F800393 * step` (`160`
  a frame at `80`).
- The ramp scheduler (`FUN_80036D80`) runs after the arming code and before the scripts,
  so a ramp keeps its start value through the op's own frame and steps from the next.
- The scheduler counts `DAT_1F800393` vsyncs a frame, so the `240`-tick ramp runs
  `80, 79, 78, 78, 77, ...` and finishes in about 120 frames, not 240.
- All of it runs once a game frame and not once a vsync.

With this order the values the port arms the emitter with match the trace frame for
frame: five frames at `80` (angle `160 .. 800`), then the ramp down.

Each band redraws its own row. Band `i` copies VRAM row `band_off + i` (the `sh` of
`0x20(sp) + s5` at `0x801D817C`) and draws its quads at `y = i - 4` (`addiu s2, s5, -0x4` at
`0x801D7F98`) under the field's draw offset `(0, 4)`
([retail-compare](../../tooling/retail-compare.md#the-image-channel)), which is VRAM row
`band_off + i` again. Draw row `r` is therefore band `r + 4`'s, and the port's row `r` takes
`rows[r]`. Against the `ropeway` shots the port's warp of its own unwarped frame, phased by the
trace's angle, fits best with no row offset (the source row moved by `4` or `8` fits worse).

The rows' extents (`World::field_ripple_rows`) go to a row-warp pass on both hosts
(`Renderer::set_field_ripple`, the page's `webgl-field-ripple.js`). The finished 3D frame is drawn
into an offscreen input, and each of the first 224 display rows is redrawn from its own copy
across `x_a .. x_c`, the rest of the row black, under the screen layers and the text, in clean and
PSX mode alike ([`renderer-port.md`](../renderer-port.md#the-field-ripple)). A frame with no rows
is unaffected.

### Addresses in mis-based dumps

Some dumps print these routines `0xE818` too low, because a PROT 0897 dump was imported at
`0x801C0000` and not `0x801CE818`: `0x801C2B2C` is `FUN_801D1344` (its `jal 0x801D8258` at
`0x801C2C58` is the call at `0x801D1470`), and `0x801C9688` is `FUN_801D7EA0`. Neither is a second
copy, because PSX overlays are not relocated
([`overlay-va-aliases.md`](../../reference/overlay-va-aliases.md)).
