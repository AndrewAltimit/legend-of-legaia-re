# Cutscene: the retail STR playback engine

Part of [cutscenes](../cutscene.md): the STR overlay's dispatch and play loop, the St library's demux, the ring and the bitstream feed, with their ports.

Retail plays movies from a dedicated overlay, PROT 0970 (base `0x801CE818`), on top of the
SCUS-resident PsyQ-libpress-shape "St" streaming library. Both are read statically from the disc.
The disc image is byte-identical to the FMV-resident RAM capture (`overlay_str_fmv.bin`), so dumps
from either agree address-for-address.

## Master dispatch - `FUN_801CEA3C` (overlay)

The master dispatch is the entry for modes 26 and 27. It prepares a movie, runs the play loop and
hands control back to the game. Before play, per `_DAT_8007BA78` (the `fmv_id`), it:

- selects the bitstream decoder: `DAT_801E09FC = 1` (**Iki**) by default; dev slots 9/10
  (`MV1A.STR` / `MOV15.STR`) clear it to select the STRv2/v3 VLC-table decoder;
- clears four bands via `ClearImage` (fmv 3 opens on a white flash instead). The four rects
  bracket the tops and bottoms of **both** decode buffers rather than forming a letterbox - the
  middle pair straddles the seam between the two frame rects and overlaps by four scanlines;
- calls the play loop on the dispatch slot: `FUN_801CF098(wide_flag, 0x801D0A6C + fmv_id * 0x20)`.
  The stride is **32 bytes** (`sll v0,v0,0x5` at `0x801CEC9C`); see
  [`str-fmv-table.md`](../../formats/str-fmv-table.md#fmv-dispatch-table-0x801d0a6c-23--32-b).

After play it hands control back per `fmv_id`:

| `fmv_id` | Hand-off |
|---|---|
| 1..4, 6..8 | copy a **return-scene label** from the table at `0x801CE8AC` into the next-scene name global `0x80084548`, write a spawn/door word to `0x80084540`, set game mode 2 |
| 0 (intro), 9 (dev) | game mode `0x16` (22 = CARD init), `_DAT_8007BB00` = 2 / 1 |
| 5 | game mode 2 with `_DAT_8007B8B8 = 2`, no scene-name write (stay in the current scene) |

The return labels are `town0b` / `map01` / `chitei2` / `map02` / `jou` / `uru2` / `town0e`. Full
table in [`str-fmv-table.md`](../../formats/str-fmv-table.md#authoritative-runtime-mapping).
`see ghidra/scripts/funcs/overlay_cutscene_str_0970_801cea3c.txt` (`0x801CECA0` is a body address
inside this function, not a sibling entry point).

### Port

Both `switch`es are in `legaia_engine_system::movie::cutscene` (defined in
`crates/engine-system/src/movie/cutscene.rs`): `fmv_post_play_handoff` returns the control
transfer as an `FmvHandoff` (field scene + spawn word / resume-in-place / card init / mode 0), and
`fmv_bitstream`, `fmv_is_skippable` and `fmv_clear_rects` carry the three pre-play decisions.

Every host uses one kernel to perform the transfer. `World::finish_cutscene` ends playback and
parks the finished id; `SceneHost::apply_pending_fmv_handoff` reads `fmv_post_play_handoff` and
enters the named scene (as the overworld when it names a kingdom map: movies `2` and `4` end on
`map01` and `map02`), returning an `FmvHandoffOutcome` the host only formats. The source is a
drained edge (`World::take_finished_fmv`), so a host can poll it more than once per frame without
transferring control twice.

A skipped movie still hands control on, because retail's dispatch writes the scene globals whether
or not the picture played. A cut slot, an undecodable STR, and a browser page that never installed
the segment (the play page's `play_fmv` lane auto-finishes after its install timeout) all
transfer.

## Play loop - `FUN_801CF098` (overlay)

The play loop takes `(wide_flag, &dispatch_slot)` and runs one movie from file lookup to teardown:

1. `CdSearchFile` (`FUN_8005DBB4`) resolves the slot's path string; the result populates the
   libcd `CdlFILE` directory cache at `0x801CAE08` (see
   [Directory-record cache](../cutscene.md#directory-record-cache)).
2. Ring + stream setup (below), then seek `(start_frame - 1) * 10` sectors past the file start
   (`CdIntToPos` / `CdPosToInt` + `CdControl(CdlSetloc)`) - the 15 fps cadence.
3. Opens the SPU CD input for the interleaved XA audio: `FUN_800643C4(0, 0x7F, 0x7F)`
   (`SpuSetCommonAttr` CD-volume L/R) + `FUN_80062A0C(0, 0, 1)` (CD-mix enable).
4. Per frame: poll a complete demuxed frame (`FUN_801CFA14`, up to 2000 spins), VLC-decode it
   into the MDEC-code double buffer, kick MDEC, build the display rect (24-bit slots draw at
   `width * 3/2` 16-bit pixels), `LoadImage` / swap. A stall re-seeks via the timeout handler
   `FUN_801CFB94` (re-`Setloc` + re-read, `time out in strNext` debug print).
5. Loop exit: the end-frame latch `DAT_801E09F8`, or a pad press (`_DAT_8007B850 & 0x1F0`) when
   `fmv_id == 0` only. The intro/attract movie is skippable; mid-game FMVs are not.
6. Teardown: CD-mix mute (`FUN_800643C4(0,0,0)`), MDEC reset, `CdControl(CdlPause)`.

`see ghidra/scripts/funcs/str0970_801cf098.txt`.

## Frame-demux state machine (SCUS St library)

The overlay primes a **sector ring** in the streaming asset buffer (`_DAT_8007B85C + 0x10000`,
end `+0x38000`) and registers the demuxer:

- `FUN_801CF8B0` - ring / VRAM-rect init: stores the per-slot frame rects (double-buffered at
  `(fb_x, fb_y)` and `(fb_x, fb_y + height)`).
- `FUN_801CF988` - `StSetRing` (`FUN_8005BBF8(ring, 0x20)` - 32 sectors) + `StSetStream`
  (`FUN_8005EDC4(color_flag, start_frame, -1, 0, 0)`) + MDEC reset + `DecDCToutCallback`
  (`FUN_801CFEBC` -> `FUN_801CF56C`) + first seek/read.
- `FUN_801CFB94` - seek + read start: `CdControlF(CdlSetloc)`, `CdControlF(CdlSetmode, 0x80)`
  (double speed for the seek), then `FUN_8005EB68(0x1E0)`: Setmode **`0xE0`**
  (`CdlModeSpeed | CdlModeRT | CdlModeSize1` - XA-ADPCM realtime play ON, **sector filter OFF**),
  install the CD data-ready callback (`CdReadyCallback(FUN_8005ECD4)`), issue **`CdlReadS`**
  (`0x1B`). See [XA channel selection](decoders.md#xa-channel-selection) for why no filter is set.

The demuxer proper is the data-ready pair `FUN_8005ECD4` / `FUN_8005F024` (SCUS). Per delivered
sector it DMAs the 32-byte STR header out of the CD FIFO and steps the assembler state:

```mermaid
flowchart TD
    S["sector delivered"] --> G{"magic 0x160 and<br/>stream number matches?"}
    G -->|no| D["drop"]
    G -->|yes| K{"seek armed?"}
    K -->|"yes, frame != start_frame"| D
    K -->|"no, or start reached"| Q{"chunk_number ==<br/>running counter?"}
    Q -->|no| D
    Q -->|"chunk 0"| E{"end_frame reached?"}
    Q -->|"chunk n"| F{"target slot free?"}
    E -->|yes| R["rewind partial frame,<br/>re-arm seek, end callback"]
    E -->|no| W{"frame fits before<br/>ring end?"}
    W -->|no| M["leave wrap marker,<br/>restart at slot 0"]
    W -->|yes| F
    M --> F
    F -->|"held by decoder"| D
    F -->|free| P["DMA payload into slot;<br/>last chunk sets status 2"]
```

- **Video gate**: magic `0x160` at `+0x00` and the type field's stream number
  (`(type >> 10) & 0x1F`) matching `_DAT_801CADB0` (0 for every retail movie). XA audio sectors
  never reach this path - the drive's RT mode consumes them in hardware.
- **Seek-to-start** (`_DAT_801CADD0 = 1`, armed by `StSetStream`): skip sectors until
  `frame_number == start_frame`, so a mid-file segment starts exactly on its first frame.
- **Sequence check**: `chunk_number` must equal the running counter `_DAT_801CAD94` within the
  current `frame_number` (`_DAT_801CAD90`); chunk 0 latches a new frame.
- **End check**: on chunk 0, `end_frame` reached -> rewind the partial frame, re-arm the seek,
  fire the optional end callback.
- **Wrap**: a frame that no longer fits before the ring end leaves a wrap marker (status 1) in
  the slot and restarts the write cursor at slot 0.
- **Ring-full**: the target slot is still held by the decoder -> the sector is dropped rather
  than overrunning it.
- Payloads DMA into per-frame ring slots (2016 bytes per sector); status 2 = frame complete.

The overlay consumes frames via `StGetNext` (`FUN_8005EF40`: status 2 -> 4 "in use") and returns
slots with `StFreeRing` (`FUN_8005EE4C`).

<a id="the-frame-window-comes-from-stsetstream"></a>
### Frame window (`StSetStream`)

`StSetStream` (`FUN_8005EDC4`) sets the first and last frame to play, as its PsyQ prototype
implies. Its first act is

```
8005ede4  jal 0x8005f004
8005ede8  _li a0,0x1        <- the delay slot writes a0 and nothing else
```

`a1` and `a2` are never written before that call (only `a3` is saved into `s1`), so
`StSetStream`'s own `start_frame` / `end_frame` arguments fall through into the callee. Retail is
`FUN_8005F004(1, start_frame, end_frame)`, which stores them to `_DAT_801CADD0` (seek arm, forced
to 1), `_DAT_801CADAC` (`start_frame`) and `_DAT_801CADCC` (`end_frame`). `FUN_8005F004` has no
other caller in any dump - it is `StSetStream`'s helper, not a separate entry point.

Ghidra's decompiler prints the call as `FUN_8005f004(1)`, without the two arguments. That is a
decompiler artifact: a port built on the C never seeks, so every mid-file segment starts on the
file's first frame.

The St library's end-frame stop is unused in retail. The one call site, `FUN_801CF988`, is
`StSetStream(slot[+0x04], slot[+0x08], -1, 0, 0)`: mode and `start_frame` come from the dispatch
slot, but `end_frame` is a literal `-1`. The segment end is enforced one level up, by the play
loop comparing the demuxed frame number against the slot's `+0x0C` (`801cf384 lw v0,0xc(s3)` /
`801cf38c slt v0,v0,s0`).

## Ring layout + slot status

`StSetRing(base, slots)` hands the library one flat buffer holding two parallel arrays: `slots`
32-byte slot headers at `base`, then `slots` 2016-byte payload areas at `base + slots * 32`. One
slot holds one sector - its STR sector header (the `u16` at `+0x00` overwritten in place by the
slot status once inspected) and its payload.

A frame occupies `chunks_per_frame` **consecutive** slots, so an assembled frame is a contiguous
run the decoder reads without copying. A frame that does not fit before the ring end therefore has
to wrap.

| Status | Meaning |
|---:|---|
| 0 | free |
| 1 | wrap marker - the reader restarts at slot 0 on landing here |
| 2 | frame complete, ready for `StGetNext` |
| 3 | filling (sectors of this frame still arriving) |
| 4 | handed to the decoder; released by `StFreeRing` |

## Engine port - `psx_mdec::st_ring`

[`StRing`](../../../crates/mdec/src/st_ring.rs) is the port of the ring and its per-sector state
machine, minus the CD/DMA register pokes: `set_ring` / `set_stream` / `set_mask` /
`deliver_sector` / `get_next` / `free_ring`, with the demuxer's trace codes surfaced as
`StStatus` (ring full, sequence break, end frame, wrap-stop, wrap-blocked, accepted).

`set_stream(mode, start_frame, end_frame)` mirrors retail's argument list and installs the window
itself; `set_mask` stays exposed because the demuxer re-arms the same three globals on its
end-frame path. Only bit 0 of `mode` is kept (`_DAT_801CAD98`), readable as `mode_flag()`. Retail
uses it for the sector-lost check and the DMA attribute word, both hardware-side, so the port only
records it.

Who uses which demuxer:

| Demuxer | Used by | Why |
|---|---|---|
| `StRing` | [`str_player::StrPlayer`](#engine-port---psx_mdecstr_player), and through it `mdec decode-str` | back-pressure-aware; makes a *segment* of a movie playable off the CLI |
| [`StrFrameAssembler`](../../../crates/mdec/src/str_sector.rs) | the play hosts (via `cutscene_av` / `StrAvDemuxer`), `legaia-engine play-str`, offline extraction | no ring exists to overrun |

The disc-gated `st_ring_real_str` test streams a real `MV1.STR` through both and asserts they
agree frame-for-frame and byte-for-byte, and that the armed seek lands exactly on `MV3.STR`'s
`0xE2` segment boundary.

## Engine port - `psx_mdec::str_player`

[`str_player`](../../../crates/mdec/src/str_player.rs) is the layer between the ring and the
bitstream decoder: the retail play loop without its CD, DMA and GPU register pokes.

| Retail | Port |
|---|---|
| `FUN_801CF098` play loop | `StrPlayer` + `seek_sector_offset` + `vram_units` + `display_rect` |
| `FUN_801CF8B0` decode-env init | `DecodeEnv::init` |
| `FUN_801CF988` ring + stream setup | `StrPlayer::open` |
| `FUN_801CFA14` frame pump | `StrPlayer::next_frame` |
| `FUN_801CFD84` MDEC output control word | `mdec_output_control` |
| `FUN_801CFEBC` slice-callback (un)install | `DecodeEnv::set_slice_callback` |
| `FUN_801CF56C` MDEC-out slice callback | `DecodeEnv::advance_slice` |
| `FUN_801CF740` frame poll | `end_of_stream` + `DecodeEnv::apply_frame_dimensions` |

The port also pins four details:

- The end frame is inclusive. The latch is set inside the `StGetNext` wrapper `FUN_801CF740`
  (`801cf788`) on the frame whose number *reaches* the slot's `+0x0C`, so that frame is decoded
  and displayed before the loop exits.
- The code-buffer toggle runs before use (`FUN_801CFA14` computes `ctx[8] = (ctx[8] == 0)` and
  then indexes with the new value), so a movie's first frame decodes into buffer **1**.
- Signed MDEC output is unconditional. The one `FUN_801CFD84` call site passes flags `3` for a
  colour slot and `2` otherwise; bit 1 - the `0x02000000` signed-output bit - is set either way,
  and only the `0x08000000` depth bit tracks the slot. That is the register-level counterpart of
  the `+128` luma offset in
  [`MdecDecoder`](decoders.md#6-420-upsampling--bt601-colour-conversion).
- The decode geometry follows the bitstream and not the dispatch table. `FUN_801CF740` reads the
  frame's width and height out of the **sector header** (`+0x10` / `+0x12`), caches them in
  `DAT_801D0D50` / `DAT_801D0D54`, and every frame writes them into five halfwords of the decode
  context: both frame rects' width (`+0x1C` / `+0x24`, through the same `* 3 / 2` 24-bit scale)
  and height (`+0x1E` / `+0x26`), plus the slice rect's height (`+0x32`). The slice rect's *width*
  at `+0x30` is left alone - it is the fixed macroblock-column stride. The slot's `+0x18` /
  `+0x1C` only seed `FUN_801CF8B0`, so a table that disagrees with the movie is overridden from
  the first frame onward. Every retail slot does disagree: the slots say 320x240 and all six
  `MV*.STR` are 320x224. The port's ring slot keeps the header's dimensions,
  `StrPlayer::next_frame` applies them and hands them over on `PumpedFrame::width` / `height`, and
  a consumer decodes at that size - an Iki frame decoded at the slot's 240 lines still fills a
  full-length buffer, with its column-major macroblocks skewed across the picture.

Three double buffers alternate at different rates: the **MDEC code buffers** (`ctx+0x00` /
`+0x04`) flip once per frame, the **frame rects** (`ctx+0x18` / `+0x20`) once per frame buffer,
and the **slice staging buffers** (`ctx+0x0C` / `+0x10`) once per 16-pixel column.

`ctx` is the `0x50`-byte structure at **`0x801D19A0`**, a fixed address in the overlay's own
uninitialised data region (`801cf10c addiu a0,v0,0x19a0` materialises it as `FUN_801CF8B0`'s
first argument; every helper takes the same pointer). The MDEC code buffers are
`_DAT_8007B85C + 0x10000` and `+ 0x38000`, in the shared streaming asset buffer; the two slice
staging buffers are `0x801D19F0` and `0x801D91F0`, `0x7800` bytes each, inside the overlay
image. That region is zero on the disc and reaches RAM only because the overlay loader's
transfer length is the PROT entry's own sector extent; its map is in
[`byte-accounting.md`](../../tooling/byte-accounting.md#the-str-overlays-hole-region-by-region).

The slice cursor is a small state machine: each MDEC-out completion advances `ctx+0x2C` by one
column (`0x18` VRAM cells at 24bpp, `0x10` at 16bpp), and when the cursor passes the active
rect's right edge the two frame rects flip and the cursor restarts on the new origin. A buffer
whose width is not a whole number of columns takes its remainder as the *leading* step, so the
last column of every row lands flush on the right edge.

## Bitstream decode + MDEC feed (overlay)

`FUN_801CFA14` VLC-decodes each demuxed frame into an MDEC-code list, double-buffered; the
decoder is selected by `DAT_801E09FC`:

- **Iki** (`FUN_801D0378`, every retail movie): decompresses the per-block qscale/DC table with
  the LZSS decoder `FUN_801D0604` (the retail original of `psx_mdec::iki_lzss_decompress` -
  control-byte LSB-first, length `+3`, 1/2-byte offsets) and converts the AC-only bitstream
  using the GTE leading-zero-count register as the VLC prefix scanner.
- **STRv2/v3** (`FUN_801D070C`, dev slots 9/10 only): standard VLC with per-block DC deltas,
  through a lookup table unpacked at runtime by `FUN_801F1A00` into `DAT_801E0A00`. The play
  loop calls the unpacker **unconditionally**, once per FMV (`801cf210`), even for Iki slots
  that never read the table.

### STRv2 VLC lookup table (`FUN_801F1A00`)

The table is `0x8800` `u16` entries (`0x11000` bytes) at `0x801E0A00`, ending flush against
`FUN_801F1A00` itself - the abutment pins the size, and it matches the `0x87FF` loop bound at
`801f1ab8`. It is unpacked in two passes from a compressed blob at `0x801F1AE8`, the bytes
immediately after the unpacker:

1. **Mode-switched LZ77.** A control byte `< 0xF0` emits `n + 1` bytes; `0xF0` selects literal
   mode; `0xF1..=0xFF` reads one more byte and sets the match distance to
   `((b << 8) | next) - 0xF0FF`. The distance is *sticky* - it survives across control bytes
   until the next escape - and copies are byte-at-a-time, so they may overlap. `0xFF 0xFF` ends
   the stream (distance `0xF00`).
2. **XOR de-delta at a four-entry stride**: `out[i] ^= out[i - 4]` for every `u16` index
   `4..=0x87FF`. The eight-byte lag is the table's own record width.

It is not a run/level table - it stores the **pre-baked MDEC output codes** (one to three per
hit, plus a per-entry bit length), carved into four regions:

| Region | Offset | Index |
|---|---|---|
| luma DC | `+0x0000` | `acc >> 24` |
| chroma DC | `+0x0400` | `acc >> 24` |
| AC primary (8-byte entries) | `+0x0800` | `acc >> 19` |
| AC secondary | `+0x10800` | `acc >> 23` |

So `FUN_801D070C` is a bit-prefix lookup: only the DC coefficients (raw 10-bit in v2,
size-prefixed predicted differences chained per channel in v3), the `0x7C1F`-escape raw codes
and the 65-code `0xFE00` end padding are computed.

Ports: [`psx_mdec::strv2_table`](../../../crates/mdec/src/strv2_table.rs) (the unpacker,
reachable as `mdec strv2-table <overlay>`) and its consumer
[`psx_mdec::strv2_decode::decode_frame`](../../../crates/mdec/src/strv2_decode.rs). The path is
dead in retail (no released movie uses it), so the port has no golden decode to check against;
the tests pin the distinct code paths against the disassembly.

<a id="the-mdec-feed-and-the-port-boundary"></a>
### MDEC feed and the port boundary

The MDEC feed is register-level in the overlay:

| Function | Role |
|---|---|
| `FUN_801CFD84` | sets the 24bpp/16bpp control bits and starts the DMA-0 code upload (`FUN_801CFFDC`) |
| `FUN_801CF56C` | MDEC-out slice callback: `LoadImage`s each decoded 32-pixel-wide strip into the slot's VRAM frame rect, alternating the double-buffered rects |
| `FUN_801D0100` / `FUN_801D0198` | in / out sync waiters: spin on the MDEC status register (`0x100000`-iteration budget) |
| `FUN_801D0248` | timeout dump of the DMA/FIFO state (the `MDEC_in_sync` / `MDEC_out_sync` strings) |
| `FUN_801CFEE0` | reset (`MDEC_rest:bad option(%d)`) |
| `FUN_801CFFDC` / `FUN_801D0070` | DMA kick routines; each calls its waiter (`FUN_801D0100` / `FUN_801D0198`) before starting its transfer |

The port stops at the MDEC registers. `FUN_801CFFDC` / `FUN_801CFEE0` / `FUN_801D0100` /
`FUN_801D0198` / `FUN_801D0248` are MDEC command/status register writes, DMA-0/DMA-1 channel
kicks, busy spins and a printf of the FIFO bits. They describe a chip the software decoder does
not model, so they carry no port site and are listed in `scripts/ci/port-catalog-ignore.toml`.
Everything above them - the play loop, ring and stream setup, frame pump, slice callback, output
control word - has a [`crates/mdec`](../../../crates/mdec/README.md) counterpart, because each is
a decision about the bitstream. The two spin waiters also share their VA with the fishing
overlay's own resident, so the bare address is not one function.

Four more overlay helpers sit on the same boundary and carry no port site:

- `FUN_801CFAD4` - MDEC-decode watchdog: spins up to `0x800000` iterations on the decode-done
  flag `ctx+0x34` and, on timeout, prints `time out in decoding` and force-flips the code buffer
  (`ctx+0x28`).
- `FUN_801CFE00` - 8-instruction thunk to the DMA-0 code upload `FUN_801D0070`.
- `FUN_801CFC18` - wraps the MDEC reset `FUN_801CFEE0`, adding a DMA reset (`func_0x8005FD88`)
  when its argument is `0`.
- `FUN_801CFCDC` - MDEC table upload. It copies the caller's 128-byte quant table pair - luma
  `a0[0..0x40]` into `0x801D0D5C`, chroma `a0[0x40..0x80]` into `0x801D0D9C`, sixteen words each -
  into the body of the command packet whose header `0x4000_0001` (MDEC command 2, set quant
  table, colour bit) sits at `0x801D0D58`, then hands that packet and the static IDCT scale-table
  packet (header `0x6000_0000`, command 3, at `0x801D0DDC`) to `FUN_801CFFDC` with `a1 = 0x20`.
  `FUN_801CFFDC` writes the header word to the MDEC command register (the pointer at
  `0x801D0E90` holds `0x1F801820`) and DMA-0s the `0x20`-word body (`MADR = pkt + 4`,
  `BCR = 0x20 | (len >> 5) << 16`, `CHCR = 0x01000201`). `0x801D0D5C` / `0x801D0D9C` are the
  quant packet's two matrix halves, not output rects.

The frame-poll wrapper `FUN_801CF740` is inside the port. It loops `StGetNext` (up to 2000 spins),
sets the inclusive end-frame latch `DAT_801E09F8`, and re-programs the decode rects from the
sector header's dimensions - both ported in [`str_player`](#engine-port---psx_mdecstr_player). It
also builds a stack `RECT` of `(0, 0, slot_width * 3/2, slot_height * 2)` whenever the cached
dimensions change; nothing in the body consumes it, so the port does not reproduce it.
`see ghidra/scripts/funcs/overlay_str_fmv_0x801CFAD4.txt` / `overlay_str_fmv_0x801CF740.txt`.

<a id="linked-but-never-called"></a>
### Unused routines

Four routines in this overlay are linked but never called. They are the unused entries of the
libpress `DecDCT*` surface, linked in as a unit with the ones the overlay does call. A five-form
reference scan ([`address-reference-scan.md`](../../tooling/address-reference-scan.md)) over
`SCUS_942.54`, every based overlay and the raw bytes of every extracted PROT entry finds nothing
that reaches them.

| Address | What it is | Evidence |
|---|---|---|
| `FUN_801CFE20`, `FUN_801CFE5C` | `mode`-selecting wrappers over the two sync waiters (argument `0` blocking, else poll the busy bit - the `DecDCTinSync` / `DecDCToutSync` shape) | `0x801CFE5C` has no hit; `0x801CFE20`'s one hit is a PC-relative branch inside the *field* image, a different function at that VA |
| `FUN_801CFE98` | nine-instruction wrapper forwarding its argument to the PsyQ `DMACallback` entry `FUN_8005FDE8` with channel **0** (MDECin, the CPU->MDEC feed) | zero hits in any form; one apparent branch hit at `0x801CFE84` is in the slot-machine overlay, which does not hold the routine |
| `0x801CFD78` | halfword-load leaf (`lhu v0,0(a0); jr ra; nop`) | no reference of any form (`overlay_cutscene_str_0970_801cfd78.txt`) |

Retail drives MDEC-in synchronously and only hooks the out-channel: `FUN_801CFE98`'s twin at
`0x801CFEBC` (the same nine instructions with channel `1`, MDEC**out**) is called twice by the
overlay, at `0x801CF524` (`a0 = 0`, clearing the callback) and `0x801CF9C4` (installing one), and
the reset `0x801CFEE0` is called from `0x801CFC34`. `FUN_801CFE98` is the FMV path's sibling of
the SPU callback registration `FUN_8006A0E0`, which calls the same PsyQ entry with channel `4`.
It is byte-identical, at the same VA, in PROT 0970 and PROT 0971 (`debug_menu`; file offset
`0x1680`, inside 0971's own `0x1800` bytes).

The two sync wrappers are ported for shape in `legaia_engine_system::movie::mdec_dma_sync`, which
records them as retail-unreachable, since no host call could correspond to something the game
does. Sweep commands:
[`find-address-word-refs.py`](../../../scripts/ghidra-analysis/find-address-word-refs.py)
`801cfe98 --prot --home cutscene_str` and
[`find-gp-relative-refs.py`](../../../scripts/ghidra-analysis/find-gp-relative-refs.py)
`--va 0x801cfe98 --prot`; the set is catalogued in
[`address-reference-scan.md`](../../tooling/address-reference-scan.md#the-retail-unreachable-set).
