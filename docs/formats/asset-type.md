# Asset type dispatcher

Every asset the game loads is tagged with a one-byte **type** that says what it is - a texture, a mesh, dialog text, an animation bank. `FUN_8001F05C` is the one routine that turns that byte into an action: allocate a buffer, decompress or copy the bytes, and register the result with the right subsystem. Both containers on the disc ([asset descriptor tables](asset-descriptor.md) and [DATA_FIELD streams](data-field.md)) store the byte the same way, packed into a `type_size` word, and both reach this dispatcher.

Implementation: `legaia_container_formats::AssetType` in [`crates/container-formats/src/lib.rs`](../../crates/container-formats/src/lib.rs). Source: `ghidra/scripts/funcs/8001f05c.txt`.

## The `type_size` word

```
 31        24 23                               0
+------------+----------------------------------+
| type byte  |  size in bytes (24 bits)         |
+------------+----------------------------------+
```

In a descriptor table the size is the asset's **decompressed** length. In a DATA_FIELD stream it is the chunk's raw length.

## Calling convention

```c
result = FUN_8001f05c(byte *src_data, u32 type_and_size, int param3, int copy_only);
```

| `copy_only` | Meaning | Callee |
|---|---|---|
| non-zero | Asset is stored uncompressed | `FUN_8001A8B0` (memcpy) |
| zero | Asset is LZS-compressed | `FUN_8001A55C` (the [LZS decoder](lzs.md)) |

## Type table

| Type byte | Name (from malloc-error string) | Notes |
|---|---|---|
| `0x00` | `TIM` | Single PSX texture, 0x11800-byte buffer |
| `0x01` | `TIM_LIST` (`Tim_Malloc_Err`) | Pack of multiple TIMs, 0x70800-byte buffer |
| `0x02` | `TMD` | Pack of meshes; calls `FUN_80026B4C` per submesh |
| `0x03` | `MAN` | Raw load |
| `0x04` | `MES` | Named for dialog text, but [empty on the disc](mes.md#storage): dialog lives in the MAN |
| `0x05` | `MOVE` | Raw load. Carries the **scene's ANM clip bank** (the clips its NPC and scene actors play) despite the "MOVE" label - see [`anm.md` § Disc source](anm.md#disc-source---per-scene-anm-bundle); content is a canonical ANM container with `marker_1 = 0x080C` records. Its arm allocates with the `move_malloc_err` string into `_DAT_8007B888` (store at `0x8001F3A8`), the buffer the clip driver `FUN_800204F8` binds clips from (`0x8002055C`). The `anm_malloc_err` string belongs to case 6, below. |
| `0x06` | `ANM` | Reserved by the asset-type enum but **not the clip-bank source** on disc - clip banks are stored under type `0x05` (above). The type-`0x06` slot carries the **CLUT-walk `MoveImage` walker table** (case 6 installs it at `DAT_8007B7C8`; `FUN_8001ADA4` case 0xB steps it): populated in 12 bundles - the 3 kingdoms plus 9 water/waterfall field scenes - and a 4-byte `count = 0` placeholder everywhere else. See [`subsystems/field-ambient-fx.md`](../subsystems/field-ambient-fx.md); parser `legaia_scene_formats::clut_walk::from_scene_bundle`. |
| `0x07` | `VDF` | Vertex-deformation (morph-delta) pack, installed at `DAT_8007B7DC` and post-processed via `FUN_8001FBCC` per sub-entry (pointer table `0x80083E58`). Populated in 61 scene bundles; parser `legaia_scene_formats::scene_vdf`. |
| `0x08` | `SIN` | Raw load |
| `0x09` | `TMD2` | Single bare TMD blob (no pack header). Hands directly to `FUN_80026B4C`; same on-disc format as a single member of the TMD-pack used by case 2. Parse with `crates/tmd::parse` directly. |
| `0x0A` | `FLAG` (implicit) | Returns sentinel `0xA00` - no malloc, no decompress, no register |
| `0x0B` | `MOVE2` | Raw load with cleanup of prior buffer |
| `0x0F` | `FLAG` | Returns sentinel `0xF00` |
| `0x14` | `FLAG` | Returns sentinel `0x1400` |

Names come from the dev's malloc-error strings literally embedded in the binary (`s_Tim_Malloc_Err_800104E8`, `s_tmd_malloc_err_80010504`, etc).

## Return-value bitfield

Every return is a small bitfield:

| Type | Return |
|---|---|
| 0x00 TIM | 0 (its case never changes the accumulator; only `TIM_LIST` sets bit 0) |
| 0x01 TIM_LIST | 0x01 |
| 0x02 TMD | 0x02 |
| 0x03 MAN | 0x04 |
| 0x04 MES | 0x08 |
| 0x05 MOVE | 0x10 |
| 0x06 ANM | 0x20 |
| 0x07 VDF | 0x40 |
| 0x08 SIN | 0 (`0x80` is the bit a failed allocation sets in the error word `_DAT_8007B828`, not a return) |
| 0x09 TMD2 | 0 (success) or asset-error bit |
| 0x0B MOVE2 | 0x10 (same bit as MOVE) |
| 0x0A | `0xA00` (`type << 8`) - pure flag |
| 0x0F | `0xF00` (`type << 8`) - pure flag |
| 0x14 | `0x1400` (`type << 8`) - pure flag |

The two SCUS call sites (`FUN_8002541C` streaming-walker and `FUN_80020224` descriptor walker) **OR all returns into one accumulator** and return that union, so the FLAG sentinels become high bits in the streaming-walker's "what was in this stream" summary value:

```
return_value & 0x00FF  = bit per data-bearing asset type seen
return_value & 0xFF00  = bit per FLAG-type marker seen
```

The `asset_dispatch` differential checks every row above against the routine, in both storage modes.

The `VDF` record table at `0x80083E58` is not reset by an install: its counter `_DAT_8007B7EC` keeps increasing, so a scene
that stages two `VDF` buffers (`edbalden`: a bundle slot, then a stream chunk) ends with both buffers' records in the
table. A reader indexes the buffer at `DAT_8007B7DC`, which is the last one installed.

## Why FLAG types exist

The FLAG cases let the dispatcher accept chunks whose `type_byte` falls outside the data-bearing range without aborting the streaming walk. The data bytes are still skipped by the walker (`advance = 4 + (size & ~3)`), but the dispatcher never reads them. So FLAG chunks act as **stream-level out-of-band markers** - any code that calls `FUN_8002541C` and looks at the returned bitfield can detect that "this stream contained a `0x14`-typed marker chunk" even though the marker contains no asset to parse.

The descriptor walker's markers are consumed by the field init: it shifts the status word right by 8 and hands the result to `FUN_8002541C` as its stream mode (`801d6bf8`: `sra s1, s4, 0x8`, then `jal 0x8002541c`), so a `0x14` marker means "stream `<scene>.pac`" and `0x0A` means "stream `tim.dat`" ([`field-pack.md`](field-pack.md#the-bundles-flag-descriptor-is-the-mode-argument)). Nothing reads past a stream's terminator: the [DATA_FIELD trailer](data-field.md#trailer-data) is sector fill.

## `AssetType` Rust enum

```rust
pub enum AssetType {
    Tim,        // 0
    TimList,    // 1
    Tmd,        // 2
    Man,        // 3
    Mes,        // 4
    Move,       // 5
    Anm,        // 6
    Vdf,        // 7
    Sin,        // 8
    Tmd2,       // 9
    Move2,      // 0xB
    Flag(u8),   // 0xA, 0xF, 0x14
    Unknown(u8),
}
```

<a id="what-an-unknown-type-byte-does"></a>

## Unknown type bytes

`AssetType::Unknown(u8)` covers 242 of the 256 values: the seven in-range
gaps `0x0C`, `0x0D`, `0x0E`, `0x10`, `0x11`, `0x12`, `0x13`, and everything
from `0x15` upward. Both routes end at the same address:

```text
8001F0B4  sltiu $v0, $v1, 0x15      ; type < 0x15 ?
8001F0B8  beqz  $v0, 0x8001f660     ; no  -> 0x8001F660
8001F0C0  addiu $v0, $v0, 0x638     ; jump table @ 0x80010638, 21 entries
8001F0D4  jr    $v0
```

and the jump table's entries for the seven in-range gaps are all
`0x8001F660` as well.

`0x8001F660` is not a default handler - it is the function's return tail.
`$s4` is zeroed at `0x8001F084` and nothing on an unknown path writes it, so an
unknown type byte returns 0 having done nothing: no allocation, no
`jal 0x8001A55C` (LZS), no `jal 0x8001A8B0` (copy), no registration. It also raises no
error, whereas the allocation-failure paths set the error word and print a message. (The three FLAG cases differ only in writing
`$s4` before falling into the same tail - `0xA00` at `0x8001F574`, `0xF00` at
`0x8001F60C`, `0x1400` at `0x8001F658`, so their return values are `type << 8`.)

The table is never patched: a reference sweep over `[0x80010638, 0x8001068C)`
across 84 images returns one hit, the `lui` at `0x8001F0BC` that indexes it.
There is no store into it and no second index site, so no handler is installed
into the empty slots at runtime.

<a id="where-the-dispatcher-is-called-from"></a>

## Callers

Three `jal 0x8001F05C` sites exist on the disc (1234 images: SCUS and the 1233 PROT entries, 121.4 MB).
Two are in SCUS: `FUN_8002541C` at `0x80025564`, reached only from its `0x14`
(DATA_FIELD) branch, and `FUN_80020224` at `0x800202B4`, the descriptor-pair
walker with zero static xrefs in SCUS, called at runtime from the town/field
overlay (`FUN_801D6704` → `0x801D6B0C` with `a0 = 0`); see
[asset descriptor](asset-descriptor.md).

The third is **overlay-resident**: `0x801D4DA8` in PROT 0976
(`baka_fighter`), an in-overlay re-implementation of the same DATA_FIELD walk
with the same `advance = 4 + (size & ~3)` step. It passes `copy_only = 1` and
discards the return value rather than folding it into an accumulator, so
the FLAG bitfield above is a two-caller property, not a three-caller one. The `jal` can be
read directly from the bytes (the target is encoded absolutely). It is at file offset
`0x6590`, inside 0976's own `content_bytes`; the printed VA depends on that
image's `static`-graded base.

## See also

- [Asset descriptor](asset-descriptor.md) - the descriptor-pair layout the dispatcher consumes.
- [DATA_FIELD streaming](data-field.md) - the streaming container whose `0x14` branch reaches the dispatcher.
- [container-formats::pack](pack.md) - the in-DATA_FIELD pack the type bytes resolve to.
- [LZS compression](lzs.md) - the decode path taken when `copy_only` is zero.
