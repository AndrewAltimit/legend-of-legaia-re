# Renderer: the GTE math module

Part of [the renderer](../renderer.md): the port's GTE math, the retail libgte residue and the register-state emulator.

`crates/render-kernels/src/gte.rs` (`render-kernels::gte`) is a
fixed-point GTE math module in the retail accumulator shape: q3.12 rotation
matrices, q19.12 translation vectors, i64-widened multiply-add. It exposes:

- a `Camera` bundle that runs `RTPT` end to end with PSX-correct saturation
  on behind-camera vertices;
- `nclip` for back-face rejection, `avsz3` / `avsz4` for OT-bucket selection;
- a small CPU rasteriser (`raster::rasterize_triangle`, top-left fill rule,
  integer-pixel bounding-box iterator) for validating captured traces.

On-screen rendering projects through `f32` wgpu math (the field's
`perspective_rh`, the battle GTE projection, `project_billboard`'s effect
quads all use the exact divide). This module is the citation point for code
that must reproduce per-vertex GTE behaviour: effect spawners, hit detection,
animation re-targeting, the parity oracles.

## Perspective divide (UNR reciprocal)

The projection is not an exact
`OFX + (H * IR1) / SZ3`. The GTE approximates `1 / SZ3` with an Unsigned
Newton-Raphson step seeded from a 257-entry table, then applies
`OFX + (IR1 * (H / SZ3)) >> 16` with an arithmetic (floor) shift.
`gte_divide` (`legaia_render_kernels::gte::divide`, re-exported as
`gte::gte_divide` so the simulation's own screen points - the fishing rod
tip - divide the same way) reproduces two hardware quirks, and is used by
`Gte::rtps` and its `Camera::transform` RTPT shim:

- Near or behind the camera (`2 * SZ3 <= H`, including `SZ3 == 0`) the
  quotient saturates to `0x1FFFF` and the divide-overflow FLAG bit (17) is
  set instead of dividing.
- Elsewhere the reciprocal diverges from an exact divide by ±1 (up to a
  couple of units for extreme numerators near the overflow boundary).

The seed table is computed from the published algorithm (no$psx "GTE
Division Inaccuracy"), not copied Sony data. These sites hold MAC/IR in
q19.12 (4096x the hardware IR/SZ scale) and reduce with a `>>12` before the
divide.

A behind-camera vertex flows through the same path: `SZ3` clamps to `0`
(raising the SZ3/OTZ FLAG bit on the FIFO push), `gte_divide(H, 0)` overflows
to `0x1FFFF`, and `DIVIDE_OVERFLOW` is set - never the MAC3-negative-overflow
bit, which is reserved for a genuine 44-bit MAC3 overflow.

The port adds `OFX` / `OFY` as an integer pixel value after the `>>16` shift,
where hardware adds the fixed-point control word before it. The two are
bit-identical because retail writes the offsets via `SetGeomOffset`
(`FUN_8005B7F8`: `sll a0,a0,0x10` then `ctc2` to cop2 control 24 / 25,
`OFX = (width/2) << 16`), so the low 16 bits are always zero.

**Oracles.**

- `Gte::rtps` is cross-checked against an independent second implementation
  of `gte_rtps_internal` (hardware register scale, OFX-before-shift ordering)
  over a wide input sweep at zero tolerance. Because `Gte` keeps MAC/IR in
  q19.12, only the hardware-scale outputs are register-comparable: the
  **SXY** FIFO, the **SZ** FIFO, and the FLAG bits independent of the MAC/IR
  scale (`DIVIDE_OVERFLOW`, `SZ3_OTZ`, `SX2` / `SY2` saturation). The
  IR/MAC-saturation bits and the `ANY_ERROR` roll-up diverge by that scale
  convention.
- The same subset is checked against a **real cop2 register file** by the
  env-gated `rtpt_matches_recomp_cop2_capture`, which replays RTPT input
  tuples captured from a Beetle-validated static recompilation through
  `Gte::rtpt` and asserts bit-exact SXY / SZ / flag subset. The capture holds
  game-derived bytes, so it is supplied out of tree via
  `LEGAIA_RECOMP_GTE_CAPTURE` and skip-passes when unset.
- That capture pins the SXY-FIFO saturation bound: the GTE clamps the stored
  screen coordinate to signed 11 bits `[-0x400, 0x3FF]` (raising `SX2` /
  `SY2`), the GPU's drawing range - **not** the i16 IR-numerator range. The
  difference shows only off-screen.

## Statically-linked libgte residue (retail side)

Retail's render paths issue their COP2 ops **inline**: the TMD renderer
(`FUN_8002735C`), the per-prim dispatcher (`FUN_80043390`) and the world-map
handlers embed raw `cop2` instructions rather than calling per-op wrappers.
The libgte wrapper family the link carries anyway (`MulMatrix0`,
`Square12/0`, `AverageZ3/4`, `OuterProduct12/0`, `DpqColorLight` /
`DpqColor3` / `Intpl`, the `RotTransPers3`-shaped RTPT projector, and the
staging loaders) has no static caller in `SCUS_942.54` and no hit in any
runtime hot profile. The per-address table is in
[`reference/functions.md` § libgte primitives](../../reference/functions/runtime-libs.md#libgte-primitives);
the family is ignore-listed in the port catalog.

## GTE register-state emulator

`Gte` is a register-level cop2 emulator beside the math module, mirroring the
hardware register file:

- **Data:** V0..V2 input vectors, MAC0..MAC3 wide accumulators (i64),
  IR0..IR3 saturating shorts, the SXY (3-deep) / SZ (4-deep) / RGB (3-deep)
  FIFOs, OTZ, and the FLAG sticky-saturation register with hardware bit
  positions exposed via `gte::flag_bits`.
- **Control:** the rotation matrix, translation, focal length `H`, screen
  offset `OFX/OFY`, the average-Z scale factors `ZSF3` / `ZSF4`, the
  depth-cue slope / intercept `DQA` / `DQB`, the light source matrix `L`,
  the light colour matrix, and the `back_color` / `far_color` triplets.

| Mnemonic | Purpose |
|---|---|
| `RTPS` / `RTPT` | Rotate-translate-perspective (single / triple vertex). |
| `NCLIP` | Signed area of the SXY-FIFO triangle (back-face cull). |
| `AVSZ3` / `AVSZ4` | OT-bucket selection from the SZ FIFO. |
| `MVMVA` | Generic matrix x vector + translation, with shift-frac and lower-clamp flags. |
| `NCDS` / `NCDT` | Normal-color depth shading (single / triple vertex). |
| `DCPL` | Depth-cued primary-color blend. |
| `DPCS` / `DPCT` | Depth-cued color blend (single / triple). |
| `INTPL` | Far-color interpolation primitive (used internally by DCPL / DPCS). |
| `SQR` | Squares IR1..IR3 in place. |
| `OP` | Cross product of the rotation-matrix diagonal with IR. |
| `GPF` / `GPL` | General-purpose IR x IR0 multiply / accumulate (alpha-blend kernel). |

The `NCCS` / `NCCT` kernels the light-source rows use are in
`gte::lighting`. Each instruction sets MAC1..MAC3 / IR1..IR3 / FLAG with the
hardware's saturation semantics; the `Camera::transform` shim and the cop2
`RTPT` produce identical SXY output (`gte_rtpt_matches_camera_transform`).

## GTE register-transfer + memory ops

The module also exposes the four MIPS register-transfer ops (`MFC2` /
`MTC2` / `CFC2` / `CTC2`) and the two memory ops (`LWC2` / `SWC2`), so a
captured GTE trace replays without re-deriving the register layout.

`read_data(idx)` / `write_data(idx, val)` map the 32 cop2 data registers:

| Index | Register |
|---|---|
| 0..5 | V0..V2 (xy packed pairs + sign-extended z) |
| 6 | RGBC |
| 7 | OTZ |
| 8..11 | IR0..IR3 |
| 12..14 | SXY0..SXY2 |
| 15 | SXYP (push-only write) |
| 16..19 | SZ0..SZ3 |
| 20..22 | RGB0..RGB2 |
| 23 | RES1 (reserved) |
| 24..27 | MAC0..MAC3 |
| 28..29 | packed `IRGB` / `ORGB` (BGR555) |
| 30 / 31 | LZCS / LZCR (count leading zeros / ones of LZCS) |

`read_ctrl(idx)` / `write_ctrl(idx, val)` map the 32 control registers:

| Index | Register |
|---|---|
| 0..4 | rotation matrix, two i16 per word (RT11RT12, RT13RT21, RT22RT23, RT31RT32, RT33 sign-extended); the light and light-colour matrices use the same packing |
| 5..7 | translation |
| 13..15 | back colour |
| 21..23 | far colour |
| 24..26 | `OFX` / `OFY` / `H` |
| 27..28 | `DQA` / `DQB` |
| 29..30 | `ZSF3` / `ZSF4` |
| 31 | `FLAG` (writable, so a trace can replay the post-instruction state) |

`LWC2 rd, addr` / `SWC2 rd, addr` load / store data register `rd` through the
`Cop2Mem` trait. `VecMem` replays against captured RAM snapshots; `NullMem`
serves tests that touch no memory. `load_vertices(mem, addr)` is a 24-byte
bulk-load helper for the canonical retail 3-vertex emit (`LWC2 0..5` covering
V0.xy / V0.z / V1.xy / V1.z / V2.xy / V2.z at 8-byte stride).

Each transfer op charges one cycle into `Gte::cycles` (the un-pipelined
hardware budget). FLAG and cycle bookkeeping is identical between the
instruction methods and the bare register-transfer path.

The per-mode descriptor table is also a typed lookup at
`crates/tmd/src/descriptor.rs`: `Descriptor::for_flags(flags)` returns the
resolved `PacketShape` (`F3` / `FT3` / `G3` / `GT3` / `F4` / `FT4` / `G4` /
`GT4`) and the per-prim vertex-index offset - the same bytes as the
`legaia_prims::vertex_offset_bytes` free function.
