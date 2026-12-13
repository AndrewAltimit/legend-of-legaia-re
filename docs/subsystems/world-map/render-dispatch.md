# World map: render dispatch and the gate-arm chain

Part of [the world map subsystem](../world-map.md): the per-frame dispatch, the render tick, the POLY_FT4 batch emitter and the gate-arm chain.

The per-frame render dispatches from the SCUS-resident game loop into the
overlay code. This section covers the frame handlers, the horizon emitter and
its gate, the per-prim dispatch tables, and the actor tick / render passes.
The cell sweep and ground emitter are under
[terrain and geometry](terrain-load.md).

## Per-frame dispatch (SCUS-resident)

Two handlers from the 28-mode dispatch table at `0x8007078C`
([game-mode state machine](../../reference/functions/game-modes.md#game-mode-state-machine))
reach the render tick:

| Address | Mode-table role | Tick call |
|---|---|---|
| `FUN_80025EEC` | Default per-frame handler (used by 12 of the 14 per-frame modes - not world-map-specific; disc-confirmed by `legaia_game_tables::mode_table`). | `FUN_8001698C` → `FUN_80016444(1)` → `FUN_80016B6C`. |
| `FUN_80025F2C` | Mode 13 (MAPDSIP MODE) - field/world-map display per-frame handler. | `FUN_8001698C` → `func_0x801CE850` (overlay entry) → `FUN_80016444(0)`. |

`a0` controls whether `FUN_80016444` skips its early `FUN_8005FB84` block
(mode 13 skips it). Both reach the horizon branch deeper in the function, so
the horizon emitter can fire from any of the 14 modes that route through
`FUN_80016444` whenever the submode register holds `2`.

**Mode 12 (MAPDSIP INIT), `FUN_80025DA0`**, is a transient sub-overlay swap.
It saves the field overlay's slot-A head (`*0x8001038C` = `0x801CE818`,
`0x4000` bytes) into a scratch buffer, loads PROT 981 over it
(`FUN_8003EBE4(0x56)`), and calls the display module's init `0x801CF4AC`
(file `+0xC94`). The module seeds the scratchpad display-list base
`0x1F800314` from world-state globals (player pos `0x800840B8`, scroll vec
`0x80092118`) and runs its display state machine over the still-resident 0897
body (it reads `0x801D5334`, beyond its swap window). On mode exit
`FUN_80025DA0` restores 0897's head and re-enters it (`0x801CE8CC`). See
[`boot.md`](../boot.md#game-mode-state-machine).

## `FUN_80016444` - SCUS world-map render tick (1352 bytes)

Entry: `(submode_flag)`. Runs one frame's passes: five tick walks
([`FUN_8002519c`](render-paths.md#per-frame-render-pass-iterator---fun_8002519c)), six render
walks ([`FUN_8001ADA4`](render-paths.md#per-actor-render-dispatcher---fun_8001ada4)), the
cell sweep through `FUN_8001D058`, and a gated direct call into the horizon
emitter:

```mips
80016750  lui   v1, 0x8008
80016754  lw    v1, -0x43c4(v1)        ; v1 = _DAT_8007BC3C (submode register)
80016758  li    v0, 0x2
8001675c  bne   v1, v0, 0x8001676c     ; skip unless submode == 2
80016764  jal   0x801d7ea0             ; -> overlay-resident emitter
```

The register `0x8007BC3C` has six SCUS write sites, in `FUN_80016230` (a
set / clear pair), `FUN_80025980`, `FUN_80025DA0` and `FUN_8001D424`; the one
that stores `2` enables the horizon branch.

## `FUN_801D7EA0` - world-map POLY_FT4 batch emitter (832 bytes)

Entry: `()`. A horizon / sky / background plane drawn as 224 one-pixel
scanline bands whose horizontal extents follow a trig sample, so the plane
appears to rotate with the angle. One-shot, gated by `_DAT_801F351C`:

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

`_DAT_8007B81C` is a **pointer** to a `0x1000`-entry `i16` trig table
([`memory-map.md`](../../reference/memory-map.md)), indexed `(angle & 0xFFF)` -
the pointer the [move VM](../move-vm.md) and [effect VM](../effect-vm.md) also
index. It is the **sine** view: `FUN_80026BE0` stores `&DAT_80070A2C` into
`_DAT_8007B81C` and that address `+0x800` (`&DAT_8007122C`) into
`_DAT_8007B7F8`; entry `0` of the first is `0` and entry `1024` is `4096`,
while entry `0` of the second is `4096` and entry `1024` is `0`. `0x800` bytes
is 1024 halfwords, a quarter turn, so `_DAT_8007B7F8` is the cosine view of
one `4096 * sin` table.

### Per-iteration packets

Each of the 224 iterations emits a **one-pixel-tall horizontal band** at
`y_top = i - 4`, `y_bottom = i - 3`, painting scanlines `0..=223`:

| Packet | Chain tag | Contents |
|---|---|---|
| `POLY_FT4` | `0x09000000` | Band's left half. Code+colour `0x2C808080`, tpage `0x0100`, `u` 0/0xFF, `v` 1/2. |
| `POLY_FT4` | `0x09000000` | Band's right half. Same code+colour, tpage `0x0103`, `u` 0x3F/0x7F, `v` 1/2. |
| `LINE_F2` | `0x03000000` | Full-width (`0..0x140`) near-black scanline at `y_top`; code+colour `0x40010101`. |
| `MoveImage` | 6-word `DR_MOVE` | VRAM row blit, source `(0, i + band_off)` sized `0x140 x 1`, destination `(0, 1)`. |

Four prims per iteration, 896 per call. `band_off` is `0` normally and `0xF0`
when `_DAT_8007B74C != 0` - an alternate source band, the only thing that flag
changes.

### Horizontal extents

Three x coordinates per band, from the staged scale and the per-row trig
sample `c`. Every term is truncated to `i16` individually before the adds:

```text
half = scale >> 1;  lo = scale / 5;  hi = scale - lo
x_a  = -half - ((half * c) >> 12)
x_b  = x_a + ((hi * c) >> 12) + hi + 0xFF
x_c  = x_b + lo + ((lo * c) >> 12) + 0x40
```

Quad 0 spans `x_a..x_b`, quad 1 spans `x_b..x_c`; they tile without a gap.

The persisted angle (`_DAT_801F3518`) is stored **before** the loop, so it
advances only by `tick * step` per call; the per-row `+= 0x10` is loop scratch.

The emitter is called by a direct `jal` from SCUS. A reference sweep of the
overlay alone misses the cross-program call; sweep SCUS to find the caller.

Port: `legaia_engine_field::world_map_horizon::emit_horizon`, driven from the
controller's gate consumer (`WorldMapController::run_horizon_emitter`).

## Gate-arm chain - `FUN_801D1344` -> `FUN_801D8258`

| Address | Role |
|---|---|
| `FUN_801D1344` | The field overlay's **player master frame handler** (1332 bytes; function-pointer-only entry). One early leg is the gate arm: when `_DAT_8007BCD0` or `_D4` is non-zero it forwards `_DAT_8007BCD0/_D4/_D8` to `FUN_801D8258` as scale / step / OT layer (`jal` at `0x801D1470`). Every capture at this VA holds the same body. Port: the Field arm of `World::tick` (scoped `PORT: FUN_801d1344`). |
| `FUN_801D8258` | 40-byte gate setter. Writes `_DAT_801F351C = 1`, then `_DAT_801F3520 = param_2`, `_DAT_801F3524 = param_3`, `_DAT_801F3528 = param_4`. Its first argument is unused. |

The gate flag is field-overlay data (PROT 0897's image runs to `0x801F3817`),
so it is reloaded with the overlay rather than surviving a swap.
`FUN_801D7EA0` is the one routine that reads and clears it.

**Who arms it.** The three words are field-VM op `0x4C` nibble-4 subs `A` / `B`
/ `C` ([`script-vm-menuctrl.md`](../script-vm-menuctrl.md)), and a disc-wide walk
of every scene MAN's records finds them in three scenes only, none of them the
overworld: `ropeway` `P2[31]`, `rugi` `P2[63]` / `P2[64]` / `P2[67]` and `uru`
`P2[29..36]` (`engine-scene` test `horizon_gate_op_census_disc`). Each site sets
the layer word to `2` (`4C 4C 02 00 00 00`) and ramps the scale and step words
up and back down (`rugi`: `4C 4A 96 00 3C 00`, `4C 4B 64 00 3C 00`, later the
same pair to `0`), so the "horizon" is a scene effect of those three places: 224
one-row bands whose extents follow the sine table, a full-screen ripple.

The port keeps the three words in every field scene (`World::field_ripple`,
`engine-core` `world/field_ripple.rs`): the op writes a word, or ramps it from
its live value over the op's tick count through the ramp scheduler, and each
Field or WorldMap game frame arms the emitter as `FUN_801D1344` does when the
scale or the step is non-zero, runs `emit_horizon` and keeps the angle.

The frame's order is retail's, and a PCSX-Redux trace of the three words and
the emitter's `_DAT_801F3518` / `_DAT_801F3520` / `_DAT_801F3524` across
`ropeway` P2[31] pins it (`4C 4A 50 00 00 00`, a wait `4A 0A 00`, then
`4C 4A 00 00 F0 00`):

- the arm reads the words the previous frame left: a word written on one frame
  reaches `_DAT_801F3520` on the next, and the angle steps `DAT_1F800393 *
  step` (`160` a frame at `80`);
- the ramp scheduler (`FUN_80036D80`) runs after the arm and before the
  scripts, so a ramp holds its start through the op's own frame and steps from
  the next;
- the scheduler counts `DAT_1F800393` vsyncs a frame, so the `240`-tick ramp
  runs `80, 79, 78, 78, 77, ...` and is gone in about 120 frames, not 240;
- all of it runs once a game frame, not once a vsync.

With the three in place the port's arms match the trace frame for frame: five
frames at `80` (angle `160 .. 800`), then the ramp down.

Each band redraws its own row. Band `i` copies VRAM row `band_off + i` (the
`sh` of `0x20(sp) + s5` at `0x801D817C`) and draws its quads at `y = i - 4`
(`addiu s2, s5, -0x4` at `0x801D7F98`) under the field's draw offset
`(0, 4)` ([retail-compare](../../tooling/retail-compare.md#the-image-channel)),
which is VRAM row `band_off + i` again, so draw row `r` is band `r + 4`'s
and the port's row `r` takes `rows[r]`. Against the `ropeway` shots the
port's warp of its own unwarped frame, phased by the trace's angle, fits
best with no row offset (the source row moved by `4` or `8` fits worse). The rows'
extents (`World::field_ripple_rows`) go to a row-warp pass on both hosts
(`Renderer::set_field_ripple`, the page's `webgl-field-ripple.js`): the
finished 3D frame lands in an offscreen input and each of the first 224
display rows is redrawn from its own copy across `x_a .. x_c`, the rest of the
row black, under the screen layers and the text, in clean and PSX mode alike
([`renderer-port.md`](../renderer-port.md#the-field-ripple)). A frame with no
rows draws as it always did.

Retail draws it. The cutscene recording `ropeway_p2_31`
(`captures/film-retail/cutscene/`, PCSX-Redux) shows the door, the stairs and
the pillars bent row by row while the record's ramp is up, and straight again
once the script has ramped the words back to `0`, so the SCUS draw gate
(`_DAT_8007BC3C == 2`) is up in that scene. A row-to-row shift count over the
shots does not separate the ripple from the scene: the port's frames of the
same record score alike with the pass on and off. In `uru_p2_29` the words
come up only once the frame has gone dark, so neither side shows it. Each band is the display row
itself: the `MoveImage` copies row `i` of the frame just drawn to the scratch
row `(0, 1)`, the line clears the row near-black, and the two quads draw the
copy back stretched across `x_a .. x_c` (`u 0 .. 255`, then `255 .. 319`), so
the ripple warps whatever was drawn deeper than its layer.

Two phantom VAs print these routines `0xE818` low (a PROT 0897 dump imported
at `0x801C0000` rather than `0x801CE818`): `0x801C2B2C` is `FUN_801D1344`
(its `jal 0x801D8258` at `0x801C2C58` is the call at `0x801D1470`), and
`0x801C9688` is `FUN_801D7EA0`. Neither is a second copy; PSX overlays are not
relocated ([`overlay-va-aliases.md`](../../reference/overlay-va-aliases.md)).
