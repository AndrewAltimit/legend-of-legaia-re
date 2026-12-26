# Renderer: other emitters, probes and the TMD pointer table

Part of [the renderer](../renderer.md): the other SCUS-band emitters, the billboard projector, the on-screen probes, the 2D and HUD emitters and the TMD pointer table.

## Other SCUS-band emitters

Besides the TMD renderers, the render code of `SCUS_942.54` has smaller GTE / GPU
emitters. Per-address roles are in
[`reference/functions.md` § Renderer / GPU primitives](../../reference/functions/renderer.md#renderer--gpu-primitives).
Each is either ported behind its render half, or reproduced by the wgpu path and listed
as a scope row in `scripts/ci/port-catalog-ignore.toml`:

| Routine | What it is | Port |
|---|---|---|
| `FUN_80028158` | Procedural ring / crown / fan builder: a Legaia TMD object of `GT4` packets ([`effect-vm.md`](../effect-vm.md#the-default-arms-draw)) | **Ported and drawn** - `legaia_engine_effects::effect_default_arm`, a byte-exact builder behind every default-arm node and every battle ground shadow |
| `FUN_8002A5A4` | One textured billboard quad into a caller buffer | **Ported** - `legaia_render_kernels::sprite_arm`, the dispatcher's sprite arm |
| `FUN_801CFA48` | Lightning effect-ribbon random walk ([`battle-action-helpers.md`](../battle-action-helpers.md#overlay-local-prng-fun_801d0290)) | **Ported and drawn** - `legaia_engine_effects::effect_ribbon`, the geometry and the TMD packet chain it installs as the actor's model |
| `FUN_80019D50` | CLUT-cell HSV cycler ([`field-ambient-fx.md`](../field-ambient-fx.md)) | **Ported** - `legaia_engine_field::clut_cell_fx`, live through `world::ambient` |
| `FUN_800351C0` | Full-screen `320x224` backdrop quad (tag `0x08000000`) | Scope row (`render_pipeline`) |
| `FUN_8001B73C` | On-screen visibility test, not an emitter ([probes](#on-screen-probes-two-tests-that-are-not-the-same-test)) | Scope row (`libgte`) |
| `FUN_80029DD8` | Per-primitive half of the [shatter renderer](shatter.md) | `render-kernels::shatter::ShatterObject::triangle` |

`FUN_80028158` / `FUN_8002A5A4` / `FUN_801CFA48` are the three emitters the
per-actor render dispatcher `FUN_8001ADA4` case 4 picks on `actor[+0x9e]`;
each builds the actor's model for the frame into a caller buffer from a
packed count argument.

`FUN_80019D50` emits no quads. It walks a captured VRAM rect's 15-bit texels
through `FUN_8001A78C` / `FUN_8001A6C8` (RGB to HSV and back, `jal` at
`0x80019E30` / `0x80019F2C`), repacks them, and enqueues **one** `LoadImage`
packet of the whole rect on the cursor at `_DAT_1F800314+0x8C`
(`FUN_800583C8`, `0x8001A030`).

### 2D gradient-tile primitive - `FUN_8002BDC4`

`FUN_8002BDC4` (`ghidra/scripts/funcs/8002bdc4.txt`) fills a screen rectangle
with a tiled, double-gradient textured quad strip - the primitive behind
gradient panels and bar fills. It is a pure primitive-buffer writer with no
GTE transform.

- **Arguments:** an origin `(x, y)`, a texture descriptor `param_3`
  (`[0]=u0, [1]=v0, [2]=tile_w, [3]=tile_h`), a `tpage/clut` word `param_4`,
  and optional `w` / `h` overrides (`0` takes the descriptor's tile size).
- **Walk:** `tile_h + 8` row bands by `tile_w`-wide columns, one `0x34`-byte
  gouraud-textured quad (`0x0C000000` tag) per cell written at the cursor
  `_DAT_1F8003A0` and added through `FUN_8003D2C4`.
- **Shading:** a bilinear ramp. Luminance runs from `0x40` and steps by
  `0x900 / (h + 8)` down each band and by a per-column delta across each row.
  `param_4 & 0x80` toggles the base RGB word between `0x3E800000` and
  `0x3C800000`.
## The billboard projector (`FUN_800195A8`)

Every camera-facing rectangle in the game goes through one helper. It transforms the
centre point into view space with `MVMVA`, places four corners around it with 16-bit
adds, resets the GTE rotation to identity with `TR` zeroed, and optionally composes an
in-plane `Rz` from the 12-bit-angle LUT. Then it projects the corners with `RTPT` +
`RTPS` and returns four SXY words plus `SZ3 >> 2` as the OT bucket. Its callers include
the battle move-FX afterimage streak and ribbon (`FUN_801E1AB0` / `FUN_801E1D98`), the
on-screen probe `FUN_8005126C` below, and the cutscene and world-map sprite emitters.

Two properties of the projection come from the hardware, and a port has to reproduce
them:

- The perspective divide is the GTE's **UNR reciprocal**, not an exact
  `h * x / z`, and `MAC0 >> 16` is an arithmetic shift - it floors. A
  symmetric box does not project symmetrically about the screen centre.
- `swc2` stores the **SXY FIFO** entry, already saturated to signed 11 bits
  (`[-0x400, 0x3FF]`). A corner behind the camera is not a special case: `SZ3` clamps to
  `0`, the divide returns its saturated `0x1FFFF` quotient, and the corner is drawn near
  `OFX + 2 * IR1`, which produces the familiar smear of geometry behind the lens.

Port: [`legaia_render_kernels::billboard`](../../../crates/render-kernels/src/billboard.rs),
on the same `gte_divide` / `saturate_sxy` kernels the `Camera::transform`
COP2 oracle is pinned against.

<a id="on-screen-probes-two-tests-that-are-not-the-same-test"></a>

## Visibility tests

Retail has two GTE-backed "is this thing visible" probes. Both project a box
about an actor and return a boolean, and they are not interchangeable:

| | `FUN_8001B73C` | `FUN_8005126C` |
|---|---|---|
| box | actor `+0x14` ± `(size+1)<<6` in X/Z, `<<7` in Y | seat position ± `actor[+0x58]`, square |
| projection | `RTPT` per corner triple, in-line | the billboard projector `FUN_800195A8` |
| accept | any corner inside a real rectangle | the box's horizontal **span** overlaps the screen band |
| Y tested | yes, `0 <= y < 0xF1` | **no** |

`FUN_8001B73C` is the rectangle test: it takes the first corner whose X
passes `sltiu 0x140` (unsigned, so negatives fail on the same instruction)
and whose Y is in `0 ..= 0xF0`.

`FUN_8005126C` is the battle sprite's re-anchor + horizontal test. It
resolves the sprite's owner through the 8-slot battle actor table
`&DAT_801C9370` at `actor[+0x5A]`, copies that actor's `+0x3C` `SVECTOR`
into its own `+0x14`, projects a square box of half-extent `actor[+0x58]`
about it with no in-plane spin, and reads back two halfwords: the X of
corner 0 and of corner 1. It rejects only when both are `>= 0x141` or both
are `< 0`. No Y is read, so an actor a full screen above or below the
viewport still reads as on-screen.

Port: [`legaia_render_kernels::battle_on_screen`](../../../crates/render-kernels/src/battle_on_screen.rs)
(`battle_actor_on_screen`), on
[`billboard::project_billboard`](../../../crates/render-kernels/src/billboard.rs).
It is inert in the port and in retail: `0x8005126C` has no reference of any kind on the
disc - no literal address word, `jal`, `j`, PC-relative branch or `lui`+`addiu` pair -
across `SCUS_942.54`, every based overlay image and the raw bytes of every `PROT.DAT`
entry ([`address-reference-scan.md`](../../tooling/address-reference-scan.md);
[`battle.md` § Unreferenced SCUS entry points](../../reference/functions/battle.md#unreferenced-scus-entry-points)).
Retail never uses the result, so the port matches it by culling nothing here. The port
catalogue lists the routine as a
[`REPLACED-BY`](../../tooling/port-catalog.md#replaced-by) row.
## 2D and HUD emitters

### 2D `POLY_*` packet emitters

A small family builds flat 2D `POLY_G3` / `POLY_G4` packets from an
already-projected screen-XY vertex array (no GTE transform) into the
primitive cursor `_DAT_1F8003A0`, advancing it by the packet size and linking
through `FUN_8003D2C4`. They back the HUD / menu number and panel draws:

| Addr | Packet | Bytes | Role |
|---|---|---|---|
| `FUN_8003C510` | `POLY_G3` (cmd `0x28`) | 24 | gouraud triangle; copies 3 XY pairs + inline per-vertex RGB |
| `FUN_8003C43C` | `POLY_G4` (cmd `0x38`) | 36 | gouraud quad; copies 4 XY pairs, then fills colours via `FUN_80036C4C` |
| `FUN_80036C4C` | colour writer | - | packs per-vertex RGB into a `POLY_*` packet, `a2` = 3 (tri) or 4 (quad) |

`(a2 << 1) | a3` forms the semi-transparent-bit + command byte; the leading
tag word is the packet-length code (`0x05000000` / `0x08000000`). See
`ghidra/scripts/funcs/8003c510.txt`, `8003c43c.txt`, `80036c4c.txt`.

### Numeric-glyph string emitters

`FUN_80034CC4` / `FUN_80034FA0` draw a base-10 integer as a run of font
glyphs. Both divide the value against the place-value table at `0x80073DCC`,
offset each digit by the glyph base `0x82` (ones digit `+0x4F`), assemble the
string in a stack buffer seeded from the `0x80010C10` template, and submit it
through the sprite drawer `FUN_80036888`. `FUN_80034FA0` presets the
leading-digit flag `gp+0x15C = 1` (zero-padded / fixed-width form);
`FUN_80034CC4` honours the flag as passed. See
`ghidra/scripts/funcs/80034cc4.txt`, `80034fa0.txt`.

### Arts-list panel renderer

`FUN_80034358` draws a scrollable list of the active character's learned
Arts. The active character index is `gp+0x874`; per-character state is the
`0x414`-byte block at `0x80084140 + char*0x414`. The learned-art id list
starts at block `+0x74E`, its length at block `+0x74D`, and `gp+0x140` is the
scroll top. Visible rows = `param+0x10 / 0x1C`, laid out `0x1E` apart in Y
from `param+0xC`, at base X `param+0xA`.

For each visible slot it scans the arts-name table `DAT_80075EC4` (stride
`0x14`, terminated when a record's first byte reaches `99`) for the entry
keyed on `[character, art-id]`, then draws:

- the art name via the glyph-string primitive `FUN_80036888` under text
  attribute `gp+0x13C = 7` (CLUT 7);
- the AP cost, decimal-split against the place-value table `0x80073DCC`,
  through the sprite primitive `FUN_8003C11C` - halved when the character
  block's flag word `+0x6C0` has bit `0x800` set;
- the input command as arrow sprites via `FUN_8003C310`, one per input, keyed
  on the four direction codes `DAT_80073E4D` / `4F` / `51` / `53`.

It is the SCUS-resident sibling of the overlay "Moves" submenu (same arts
table, same name / AP / command-arrow layout) in
[`field-menu/pause-and-status.md`](../field-menu/pause-and-status.md#moves-list-submenu-3); the two differ in row
pitch and host screen. See `ghidra/scripts/funcs/80034358.txt`.

Its one caller is the per-frame widget walker `FUN_80031D00`, for a kind-`0xC` text
actor. The battle arts entry registers one for its Triangle list window (`FUN_801DBB8C`,
re-registered by the panel rebuild `FUN_801D99BC`). The rules for the pen position, ink
and arrow alignment, the window's slide, and the port are in
[`minigame-muscle-dome.md`](../minigame-muscle-dome.md#the-triangle-arts-list).

## TMD pointer table

`FUN_80026B4C` writes registered TMDs to `*(int **)(idx * 4 + 0x8007C018)`.
Its retail consumers are four functions, all setup rather than render:

- `FUN_80021B04` - actor-spawn helper; builds the per-actor OBJECT pointer
  table.
- `FUN_80024D78` - per-actor OBJECT-table rebuild.
- `FUN_8001EBEC` - per-frame OBJECT[10/11] swap (pose select for player
  TMDs).
- `FUN_8001E890` - the "DATA_FIELD player loader" (name misleads; see below).

The per-actor `OBJECT[i]` is a 28-byte struct copied into
`actor[0x44][i+1]` from `tmd + 12 + i*28` (`sizeof(OBJECT) = 28`).

<a id="fun_8001e890-does-not-load-the-player-meshes"></a>

### `FUN_8001E890`

The name comes from the dev string `data\field\player.lzs`, which maps to PROT 876
(`player_data`), a streaming VAB + TIM_LIST + SEQ payload and not a TMD pack. The
`DAT_8007C018[0..4]` character TMDs come from PROT 0874 (`befect_data`) section 0; see
[`world-map-overlay.md` § Disc-side source of
`[0..4]`](../../formats/world-map-overlay.md#disc-side-source-of-04). `FUN_8001E890`
does write into `DAT_8007C018[0..2]`: the post-install group-count cap
(`entry[+0x08] = 10`) and the equipment-conditional patch dispatch into `FUN_8001EBEC`.
