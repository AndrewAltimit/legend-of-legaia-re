# Cutscene

Legend of Legaia tells its story three ways, and this page covers all of them:

1. **Pre-rendered movies (FMV).** PSX STR video decoded by the MDEC chip, with XA-ADPCM audio
   interleaved in the same CD sectors. Retail runs them in game modes 26 and 27 (`StrInit` /
   `StrMode`); the port maps both to `SceneMode::Cutscene`.
2. **In-engine scripted scenes.** The New Game opening, the ending vignettes and door beats are
   ordinary field scenes whose scripts drive the camera, the actors and on-screen narration.
   There is no dedicated cutscene executor - they run on the field VM.
3. **The field-to-battle transition.** The full-screen shatter / swirl between an encounter
   trigger and the battle scene, in its own overlay.

The port plays all three on both hosts (native `play-window` and the browser play page): movies
decode through the from-scratch `crates/mdec` + `crates/xa` decoders with the audio cursor as the
master clock, and the scripted scenes execute their retail bytecode.

**The two things that catch people out:**

- **Legaia movies are not STRv2.** They are the **Iki** bitstream - an LZSS-compressed per-block
  qscale/DC table plus an AC-only entropy stream. A standard STRv2 decoder rejects them. See
  [MDEC decoder (Iki bitstream)](#mdec-decoder-iki-bitstream).
- **"The opening cutscene" is mostly not a movie.** The five-scene New Game opening is rendered
  **in-engine in 3D**; `MV1.STR` is the title-attract movie. See
  [In-engine 3D opening](#in-engine-3d-opening-the-five-scene-new-game-chain).

## At a glance

| Piece | Retail home | Port home |
|---|---|---|
| FMV dispatch + play loop | STR overlay, PROT 0970 (`FUN_801CEA3C`, `FUN_801CF098`) | `legaia_engine_system::movie::cutscene`, `psx_mdec::str_player` |
| Sector demux (ring) | SCUS `St` library (`FUN_8005ECD4` / `FUN_8005F024`) | `psx_mdec::st_ring`, `str_sector::StrFrameAssembler`, `str_av::StrAvDemuxer` |
| Bitstream decode | `FUN_801D0378` (Iki), `FUN_801D070C` (STRv2/v3, dev slots only) | `psx_mdec::MdecDecoder`, `strv2_decode` |
| IDCT + colour conversion | MDEC hardware | `psx_mdec::MdecDecoder` (software) |
| Movie audio | drive plays XA sectors in hardware into the SPU CD input | `crates/xa` decode into `AudioOut::play_xa` |
| FMV trigger | field-VM op `4C E2`, title attract countdown | `legaia_engine_vm::field`, `World::cutscene.pending_fmv_trigger` |
| Dispatch table | `0x801D0A6C`, 23 slots of 32 bytes | `legaia_game_tables::fmv_dispatch` |
| Scripted scenes | field VM `FUN_801DE840` + record dispatcher `FUN_8003BDE0` | `engine-core` `world/narration.rs`, `engine-dialog` `cutscene_timeline` |
| Narration crawl | roller actor `FUN_80037174` | `engine-field` `cutscene_narration` |
| Battle-intro transition | PROT 0979 (`FUN_801CF5BC` + five style emitters) | `engine-vm` `battle_intro_*`, `render-kernels::battle_intro` |

### Movie pipeline

```mermaid
flowchart TD
    CD["CD sectors, 2352 B raw"] --> SPLIT{"sector kind"}
    SPLIT -->|"Form 2, XA audio (1, 0)"| XA["XA-ADPCM decode<br/>stereo 37.8 kHz"]
    SPLIT -->|"Form 1, magic 0x0160"| DEMUX["frame demux<br/>ring or assembler"]
    SPLIT -->|"anything else"| DROP["dropped"]
    DEMUX --> FRAME["demuxed Iki frame"]
    FRAME --> HDR["10-byte header"]
    HDR --> LZSS["LZSS table:<br/>qscale + DC per block"]
    HDR --> AC["AC bitstream:<br/>VLC run/level"]
    LZSS --> DEQ["dequantize"]
    AC --> DEQ
    DEQ --> IDCT["8x8 IDCT"]
    IDCT --> YUV["4:2:0 upsample<br/>BT.601 to RGBA"]
    XA --> OUT["audio output"]
    OUT -->|"audio cursor = master clock"| DUE["frame due =<br/>position / frame period"]
    YUV --> DUE
    DUE --> SHOW["displayed frame"]
```

In retail the left branch never reaches the CPU: the drive plays XA sectors in hardware, and the
right branch ends at the MDEC chip, whose output strips are `LoadImage`d into VRAM. The port
replaces both with software and locks the picture to the audio cursor.

### Mode flow

```mermaid
flowchart LR
    F["field, mode 3"] -->|"op 4C E2: fmv_id,<br/>next mode 0x1A"| I["StrInit, mode 26"]
    T["title overlay"] -->|"attract countdown<br/>underflow, fmv_id 0"| I
    I --> M["StrMode, mode 27<br/>one frame per pass"]
    M -->|"ids 1..4, 6..8"| R["return scene, mode 2"]
    M -->|"ids 0, 9"| C["CARD init, mode 0x16"]
    M -->|"id 5"| S["mode 2, same scene"]
```

## Contents

- **Movies:** [Game modes](#game-modes) · [STR sector format](#str-sector-format) · [Retail playback engine](#retail-playback-engine-str-overlay--scus-st-streaming-library) · [XA channel selection](#xa-channel-selection) · [MDEC decoder](#mdec-decoder-iki-bitstream) · [XA audio + A/V sync](#xa-audio) · [`play-str`](#playback-loop-play-str) · [overlay residency](#strmdec-fmv-overlay-residency) · [FMV-trigger op](#field-vm-fmv-trigger-op)
- **Scripted scenes:** [In-engine 3D opening](#in-engine-3d-opening-the-five-scene-new-game-chain) · [narration](#inline-narration-format) · [crawl roller](#narration-playback---the-crawl-roller-fun_80037174) · [timeline execution](#timeline-execution-model-ghidra-traced) · [pacing](#record-pacing---the-60-hz-sub-clock) · [engine port](#timeline-execution-engine-port) · [actor channels](#per-actor-channels---the-vignette-actors) · [tint + effect colour](#the-op-0x4c-0x12-tint-op-0x4c-0x12--the-effect-colour-op-0x34-sub-0) · [sepia grade](#full-scene-sepia-grade-the-gold-prologue-look) · [script helpers](#script-cutscene-helpers-overlay_cutscene_dialogue) · [Rim Elm's day](#rim-elms-day-before-the-hunt)
- **Battle intro:** [Field-to-battle transition](#field-to-battle-transition-the-battle-intro-overlay)
- [Open items](#open-items) · [Provenance](#provenance)

## Game modes

| Index | Name | param | next |
|---|---|---|---|
| 26 | `STR` (`StrInit`) | `0x80A` | - |
| 27 | `STR MODE` (`StrMode`) | `0x000` | `ConfigInit` |

`StrInit` opens the STR stream, initialises the MDEC and starts the XA audio. `StrMode` runs the
per-frame loop: read the next batch of sectors, decode a frame, blit it full-screen. Both map to
`SceneMode::Cutscene` in the port (`crates/engine-mode/src/mode.rs`). The mode table lists
`ConfigInit` (index 1) as mode 27's `next`; the hand-off a movie takes is written by the master
dispatch per `fmv_id` ([below](#master-dispatch---fun_801cea3c-overlay)).

The handlers live in a dedicated overlay, **PROT 0970** (`cutscene_str`, slot-A base
`0x801CE818`). It is identified statically from the disc by its leading `MV*.STR` movie paths and
the MDEC strings (`MDEC_in_sync` / `MDEC_out_sync` / `MDEC_rest:bad option`), and is
Ghidra-importable straight from the disc (`asset overlay ghidra`; see
[`static-overlay-pipeline.md`](../tooling/static-overlay-pipeline.md)). Dump script:
`ghidra/scripts/dump/dump_str_fmv_overlay.py`.

The two script-cutscene captures in the Ghidra project (`overlay_cutscene_dialogue.bin`,
`overlay_cutscene_mapview.bin`) are a different overlay: they cover the actor-scripted `op*` /
`ed*` scenes and share the town field-VM binary, not the FMV decoder.

## STR sector format

STR video is carried in 2048-byte Mode 2 Form 1 sectors. Each sector's user data starts with a
32-byte header; the remaining 2016 bytes are payload. Concatenating the payloads of a frame's
sectors in arrival order reconstructs the demuxed frame, which begins with the
[Iki frame header](#1-frame-header-10-bytes).

```text
Offset  Bytes  Field
0x000   2      magic            - 0x0160 = video sector; any other value = non-video, skip silently
0x002   2      type             - 0x8001
0x004   2      chunk_number     - 0-indexed position of this sector within the frame
0x006   2      chunks_per_frame - total sectors needed to complete this frame
0x008   4      frame_number     - sequential, wraps at 0xFFFF
0x00C   4      frame_size_bytes - total demuxed bytes across all chunks for this frame
0x010   2      width            - frame width in pixels (multiple of 16)
0x012   2      height           - frame height in pixels (multiple of 16)
0x014   12     replicated frame-header copy + zero padding (not used by the decoder)
0x020   2016   demux payload chunk
```

`StrFrameAssembler` (`crates/mdec/src/str_sector.rs`) accumulates payloads in arrival order and
returns the frame, truncated to `frame_size_bytes`, when `chunk_number + 1 == chunks_per_frame`.

## Retail playback engine (STR overlay + SCUS St streaming library)

Statically decompiled from PROT 0970 at base `0x801CE818`, plus the SCUS-resident
PsyQ-libpress-shape "St" streaming library it calls. The disc image is byte-identical to the
FMV-resident RAM capture (`overlay_str_fmv.bin`), so dumps from either agree address-for-address.

### Master dispatch - `FUN_801CEA3C` (overlay)

The mode-26/27 entry. Before play, per `_DAT_8007BA78` (the `fmv_id`), it:

- selects the bitstream decoder: `DAT_801E09FC = 1` (**Iki**) by default; dev slots 9/10
  (`MV1A.STR` / `MOV15.STR`) clear it to select the STRv2/v3 VLC-table decoder;
- clears four bands via `ClearImage` (fmv 3 opens on a white flash instead). The four rects
  bracket the tops and bottoms of **both** decode buffers rather than forming a letterbox - the
  middle pair straddles the seam between the two frame rects and overlaps by four scanlines;
- calls the play loop on the dispatch slot: `FUN_801CF098(wide_flag, 0x801D0A6C + fmv_id * 0x20)`.
  The stride is **32 bytes** (`sll v0,v0,0x5` at `0x801CEC9C`); see
  [`str-fmv-table.md`](../formats/str-fmv-table.md#fmv-dispatch-table-0x801d0a6c-23--32-b).

After play it hands control back per `fmv_id`:

| `fmv_id` | Hand-off |
|---|---|
| 1..4, 6..8 | copy a **return-scene label** from the table at `0x801CE8AC` into the next-scene name global `0x80084548`, write a spawn/door word to `0x80084540`, set game mode 2 |
| 0 (intro), 9 (dev) | game mode `0x16` (22 = CARD init), `_DAT_8007BB00` = 2 / 1 |
| 5 | game mode 2 with `_DAT_8007B8B8 = 2`, no scene-name write (stay in the current scene) |

The return labels are `town0b` / `map01` / `chitei2` / `map02` / `jou` / `uru2` / `town0e`. Full
table in [`str-fmv-table.md`](../formats/str-fmv-table.md#authoritative-runtime-mapping).
`see ghidra/scripts/funcs/overlay_cutscene_str_0970_801cea3c.txt` (`0x801CECA0` is a body address
inside this function, not a sibling entry point).

**Port.** Both `switch`es live in `legaia_engine_system::movie::cutscene` (defined in
`crates/engine-system/src/movie/cutscene.rs`): `fmv_post_play_handoff` returns the control transfer as
an `FmvHandoff` (field scene + spawn word / resume-in-place / card init / mode 0), and
`fmv_bitstream`, `fmv_is_skippable` and `fmv_clear_rects` carry the three pre-play decisions.

Performing the transfer is one kernel shared by every host. `World::finish_cutscene` ends
playback and parks the finished id; `SceneHost::apply_pending_fmv_handoff` reads
`fmv_post_play_handoff` and enters the named scene, returning an `FmvHandoffOutcome` the host
only formats. The source is a drained edge (`World::take_finished_fmv`), so a host can poll it
more than once per frame without transferring control twice. Skipping the *movie* is not skipping
the *hand-off*: a cut slot, an undecodable STR, and a browser page that never installed the
segment (the play page's `play_fmv` lane auto-finishes after its install timeout) all still
transfer, because retail's dispatch writes the scene globals whether or not the picture played.

### Play loop - `FUN_801CF098` (overlay)

`(wide_flag, &dispatch_slot)`:

1. `CdSearchFile` (`FUN_8005DBB4`) resolves the slot's path string; the result populates the
   libcd `CdlFILE` directory cache at `0x801CAE08` (see
   [Directory-record cache](#directory-record-cache)).
2. Ring + stream setup (below), then seek `(start_frame - 1) * 10` sectors past the file start
   (`CdIntToPos` / `CdPosToInt` + `CdControl(CdlSetloc)`) - the 15 fps cadence.
3. Opens the SPU CD input for the interleaved XA audio: `FUN_800643C4(0, 0x7F, 0x7F)`
   (`SpuSetCommonAttr` CD-volume L/R) + `FUN_80062A0C(0, 0, 1)` (CD-mix enable).
4. Per frame: poll a complete demuxed frame (`FUN_801CFA14`, up to 2000 spins), VLC-decode it
   into the MDEC-code double buffer, kick MDEC, build the display rect (24-bit slots draw at
   `width * 3/2` 16-bit pixels), `LoadImage` / swap. A stall re-seeks via the timeout handler
   `FUN_801CFB94` (re-`Setloc` + re-read, `time out in strNext` debug print).
5. Loop exit: the end-frame latch `DAT_801E09F8` - or a pad press (`_DAT_8007B850 & 0x1F0`)
   **only when `fmv_id == 0`**. The intro/attract movie is skippable; mid-game FMVs are not.
6. Teardown: CD-mix mute (`FUN_800643C4(0,0,0)`), MDEC reset, `CdControl(CdlPause)`.

`see ghidra/scripts/funcs/str0970_801cf098.txt`.

### Frame-demux state machine (SCUS St library)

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
  (`0x1B`). See [XA channel selection](#xa-channel-selection) for why no filter is set.

The demuxer proper is the data-ready pair `FUN_8005ECD4` / `FUN_8005F024` (SCUS). Per delivered
sector it DMAs the 32-byte STR header out of the CD FIFO and walks the assembler state:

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

#### The frame window comes from `StSetStream`

`FUN_8005EDC4` installs the window as its PsyQ prototype implies. Its first act is

```
8005ede4  jal 0x8005f004
8005ede8  _li a0,0x1        <- the delay slot writes a0 and nothing else
```

`a1` and `a2` are never written before that call (only `a3` is saved into `s1`), so
`StSetStream`'s own `start_frame` / `end_frame` arguments fall through into the callee. Retail is
`FUN_8005F004(1, start_frame, end_frame)`, which stores them to `_DAT_801CADD0` (seek arm, forced
to 1), `_DAT_801CADAC` (`start_frame`) and `_DAT_801CADCC` (`end_frame`). `FUN_8005F004` has no
other caller in any dump - it is `StSetStream`'s helper, not a separate entry point.

Ghidra's decompiler prints the call as `FUN_8005f004(1)`. **The dropped arguments are a
decompiler artifact**: a port built on the C never seeks, so every mid-file segment starts on the
file's first frame.

The St library's end-frame stop is unused in retail. The one call site, `FUN_801CF988`, is
`StSetStream(slot[+0x04], slot[+0x08], -1, 0, 0)`: mode and `start_frame` come from the dispatch
slot, but `end_frame` is a literal `-1`. The segment end is enforced one level up, by the play
loop comparing the demuxed frame number against the slot's `+0x0C` (`801cf384 lw v0,0xc(s3)` /
`801cf38c slt v0,v0,s0`).

### Ring layout + slot status

`StSetRing(base, slots)` hands the library one flat buffer holding two parallel arrays: `slots`
32-byte slot headers at `base`, then `slots` 2016-byte payload areas at `base + slots * 32`. One
slot holds one sector - its STR sector header (the `u16` at `+0x00` overwritten in place by the
slot status once inspected) and its payload. A frame occupies `chunks_per_frame` **consecutive**
slots, so an assembled frame is a contiguous run the decoder reads without copying - which is
what forces the wrap handling when a frame does not fit before the ring end.

| Status | Meaning |
|---:|---|
| 0 | free |
| 1 | wrap marker - the reader restarts at slot 0 on landing here |
| 2 | frame complete, ready for `StGetNext` |
| 3 | filling (sectors of this frame still arriving) |
| 4 | handed to the decoder; released by `StFreeRing` |

### Engine port - `psx_mdec::st_ring`

[`StRing`](../../crates/mdec/src/st_ring.rs) is the port of the ring and its per-sector state
machine, minus the CD/DMA register pokes: `set_ring` / `set_stream` / `set_mask` /
`deliver_sector` / `get_next` / `free_ring`, with the demuxer's trace codes surfaced as
`StStatus` (ring full, sequence break, end frame, wrap-stop, wrap-blocked, accepted).

`set_stream(mode, start_frame, end_frame)` mirrors retail's argument list and installs the window
itself; `set_mask` stays exposed because the demuxer re-arms the same three globals on its
end-frame path. Only bit 0 of `mode` is kept (`_DAT_801CAD98`), readable as `mode_flag()` -
retail uses it for the sector-lost check and the DMA attribute word, both hardware-side, so the
port only records it.

Who uses which demuxer:

| Demuxer | Used by | Why |
|---|---|---|
| `StRing` | [`str_player::StrPlayer`](#engine-port---psx_mdecstr_player), and through it `mdec decode-str` | back-pressure-aware; makes a *segment* of a movie playable off the CLI |
| [`StrFrameAssembler`](../../crates/mdec/src/str_sector.rs) | the play hosts (via `cutscene_av` / `StrAvDemuxer`), `legaia-engine play-str`, offline extraction | no ring exists to overrun |

The disc-gated `st_ring_real_str` test streams a real `MV1.STR` through both and asserts they
agree frame-for-frame and byte-for-byte, and that the armed seek lands exactly on `MV3.STR`'s
`0xE2` segment boundary.

### Engine port - `psx_mdec::str_player`

[`str_player`](../../crates/mdec/src/str_player.rs) is the layer between the ring and the
bitstream decoder - the retail play loop minus its CD, DMA and GPU register pokes:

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

Four details the port pins that the loop's shape alone does not show:

- **The end frame is inclusive.** The latch is set inside the `StGetNext` wrapper `FUN_801CF740`
  (`801cf788`) on the frame whose number *reaches* the slot's `+0x0C`, so that frame is decoded
  and displayed before the loop exits.
- **The code-buffer toggle runs before use** (`FUN_801CFA14` computes `ctx[8] = (ctx[8] == 0)`
  and then indexes with the new value), so a movie's first frame decodes into buffer **1**.
- **Signed MDEC output is unconditional.** The one `FUN_801CFD84` call site passes flags `3` for
  a colour slot and `2` otherwise; bit 1 - the `0x02000000` signed-output bit - is set either
  way, and only the `0x08000000` depth bit tracks the slot. That is the register-level
  counterpart of the `+128` luma offset in
  [`MdecDecoder`](#6-420-upsampling--bt601-colour-conversion).
- **The decode geometry follows the bitstream, not the dispatch table.** `FUN_801CF740` reads
  the frame's width and height out of the **sector header** (`+0x10` / `+0x12`), caches them in
  `DAT_801D0D50` / `DAT_801D0D54`, and every frame writes them into five halfwords of the decode
  context: both frame rects' width (`+0x1C` / `+0x24`, through the same `* 3 / 2` 24-bit scale)
  and height (`+0x1E` / `+0x26`), plus the slice rect's height (`+0x32`). The slice rect's
  *width* at `+0x30` is left alone - it is the fixed macroblock-column stride. The slot's `+0x18`
  / `+0x1C` only seed `FUN_801CF8B0`, so a table that disagrees with the movie loses from the
  first frame onward. Every retail slot does disagree: the slots say 320x240 and all six
  `MV*.STR` are 320x224. The port's ring slot keeps the header's dimensions, `StrPlayer::next_frame`
  applies them and hands them over on `PumpedFrame::width` / `height`, and a consumer decodes at
  that size - an Iki frame decoded at the slot's 240 lines still fills a full-length buffer, with
  its column-major macroblocks skewed across the picture.

Three ping-pongs run at different rates: the **MDEC code buffers** (`ctx+0x00` / `+0x04`) flip
once per frame, the **frame rects** (`ctx+0x18` / `+0x20`) once per frame buffer, and the
**slice staging buffers** (`ctx+0x0C` / `+0x10`) once per 16-pixel column.

`ctx` is the `0x50`-byte structure at **`0x801D19A0`**, a fixed address in the overlay's own
uninitialised data region (`801cf10c addiu a0,v0,0x19a0` materialises it as `FUN_801CF8B0`'s
first argument; every helper takes the same pointer). The MDEC code buffers are
`_DAT_8007B85C + 0x10000` and `+ 0x38000`, in the shared streaming asset buffer; the two slice
staging buffers are `0x801D19F0` and `0x801D91F0`, `0x7800` bytes each, inside the overlay
image. That region is zero on the disc and reaches RAM only because the overlay loader's
transfer length is the PROT entry's own sector extent; its map is in
[`byte-accounting.md`](../tooling/byte-accounting.md#the-str-overlays-hole-region-by-region).

The slice cursor is a small state machine: each MDEC-out completion advances `ctx+0x2C` by one
column (`0x18` VRAM cells at 24bpp, `0x10` at 16bpp), and when the cursor passes the active
rect's right edge the two frame rects flip and the cursor restarts on the new origin. A buffer
whose width is not a whole number of columns takes its remainder as the *leading* step, so the
last column of every row lands flush on the right edge.

### Bitstream decode + MDEC feed (overlay)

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

#### STRv2 VLC lookup table (`FUN_801F1A00`)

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

Ports: [`psx_mdec::strv2_table`](../../crates/mdec/src/strv2_table.rs) (the unpacker,
reachable as `mdec strv2-table <overlay>`) and its consumer
[`psx_mdec::strv2_decode::decode_frame`](../../crates/mdec/src/strv2_decode.rs). The path is
dead in retail (no released movie uses it), so the port has no golden decode to check against;
the tests pin the distinct code paths against the disassembly.

#### The MDEC feed and the port boundary

The MDEC feed is register-level in the overlay:

| Function | Role |
|---|---|
| `FUN_801CFD84` | sets the 24bpp/16bpp control bits and starts the DMA-0 code upload (`FUN_801CFFDC`) |
| `FUN_801CF56C` | MDEC-out slice callback: `LoadImage`s each decoded 32-pixel-wide strip into the slot's VRAM frame rect, alternating the double-buffered rects |
| `FUN_801D0100` / `FUN_801D0198` | in / out sync waiters: spin on the MDEC status register (`0x100000`-iteration budget) |
| `FUN_801D0248` | timeout dump of the DMA/FIFO state (the `MDEC_in_sync` / `MDEC_out_sync` strings) |
| `FUN_801CFEE0` | reset (`MDEC_rest:bad option(%d)`) |
| `FUN_801CFFDC` / `FUN_801D0070` | DMA kick routines; each calls its waiter (`FUN_801D0100` / `FUN_801D0198`) before starting its transfer |

`FUN_801CFFDC` / `FUN_801CFEE0` / `FUN_801D0100` / `FUN_801D0198` / `FUN_801D0248` are the **port
boundary**: MDEC command/status register writes, DMA-0/DMA-1 channel kicks, busy spins and a
printf of the FIFO bits. They describe a chip the software decoder does not model, so they carry
no port site and are listed in `scripts/ci/port-catalog-ignore.toml`. Everything above them - the
play loop, ring and stream setup, frame pump, slice callback, output control word - has a
[`crates/mdec`](../../crates/mdec/README.md) counterpart, because each is a decision about the
bitstream. The two spin waiters also share their VA with the fishing overlay's own resident, so
the bare address is not one function.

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

The frame-poll wrapper `FUN_801CF740` is the logic sibling that stays *inside* the port: it loops
`StGetNext` (up to 2000 spins), sets the inclusive end-frame latch `DAT_801E09F8`, and
re-programs the decode rects from the sector header's dimensions - both ported in
[`str_player`](#engine-port---psx_mdecstr_player). It also builds a stack `RECT` of
`(0, 0, slot_width * 3/2, slot_height * 2)` whenever the cached dimensions change; nothing in the
body consumes it, so the port does not reproduce it.
`see ghidra/scripts/funcs/overlay_str_fmv_0x801CFAD4.txt` / `overlay_str_fmv_0x801CF740.txt`.

#### Linked but never called

A five-form reference scan ([`address-reference-scan.md`](../tooling/address-reference-scan.md))
over `SCUS_942.54`, every based overlay and the raw bytes of every extracted PROT entry finds
four routines in this overlay that nothing reaches. They are the unused entries of the libpress
`DecDCT*` surface, linked in as a unit with the ones the overlay does call.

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
records them as retail-unreachable rather than as a wiring gap: no host call could make them
correspond to something the game does. Sweep commands:
[`find-address-word-refs.py`](../../scripts/ghidra-analysis/find-address-word-refs.py)
`801cfe98 --prot --home cutscene_str` and
[`find-gp-relative-refs.py`](../../scripts/ghidra-analysis/find-gp-relative-refs.py)
`--va 0x801cfe98 --prot`; the set is catalogued in
[`address-reference-scan.md`](../tooling/address-reference-scan.md#the-retail-unreachable-set).

## XA channel selection

There are two retail audio paths, and the STR overlay holds **no** channel selector.

**STR movies: no channel selection at all.** The streaming read runs Setmode `0xE0` -
`CdlModeRT` (play XA-ADPCM sectors in hardware) *without* `CdlModeSF` (sector filter). With the
filter off the drive plays **every** ADPCM-flagged sector it passes, and each `MV*.STR`
interleaves exactly one XA track - `(file 1, chan 0)`, stereo 37.8 kHz 4-bit, 1 audio sector per
8 (verified across all six movies' raw subheaders). The audio is routed through the SPU CD input
(opened and muted by the play loop), never through the data path. Audio selection *is* file +
frame-range selection via the dispatch table. (The `\DATA\MOV.STR` path string is a dev
leftover; that file is not on the retail disc.)

**XA clips (`XA1.XA..XA34.XA` - voice banks + streamed music): `CdlSetfilter`.**

- The SCUS-static clip starter `FUN_8003D53C(clip_id, chan, duration_sectors)` reads the 8-byte
  `[CdlLOC][u32 byte_len]` clip table at `0x801C6ED8`. **Slot `i` = file `XA<i+1>`** (34 slots,
  runtime-built from the ISO file list; title-capture-pinned, lengths byte-exact vs the disc
  files).
- Its CdSync-callback state machine `FUN_8003D764` sequences the drive: `CdlSeekL` -> Setmode
  **`0xC8`** (`Speed | RT | SF` - filter ON) -> `CdlSetloc` -> **`CdlSetfilter` with
  `{file = 1, chan = <caller's chan>}`** (filter struct at `0x8007BBC0` / `0x8007BBC1`) ->
  `CdlReadS` -> `CdlNop` / `CdlGetlocP` polling until the end LBA (`gp+0x974`).
- Every XA sector on the disc carries `file_no = 1` (subheader-verified), matching the
  hard-coded file byte; the **channel is caller-supplied**. The menu voice dispatcher
  `FUN_8004FCC8` derives `clip slot = (id - 0x100) >> 3` (remapped `1/3/5 -> 0x1A/0x1B/0x1C`) and
  `chan = id & 7`.
- `FUN_8003EAE4` is the by-index sibling starter; `FUN_8003ED04` the stop.
  `see ghidra/scripts/funcs/8003d764.txt` / `8003d53c.txt`.

**Port.** The pure computations of that chain - the id -> `(clip_slot, channel)` mapping, the
length-field -> `duration_sectors` scale `(len*60+99)/100`, and the starter's end-LBA offset
`(duration*150+149)/60` clamped at `0x2A30` - are in
[`legaia_engine_shell::xa_clip`](../../crates/engine-shell/src/xa_clip.rs). The callback ring
`FUN_8003D764` is decoded in `legaia_engine_audio::xa_transport::xa_transport_step`; the CD
control around it stays hardware-side (scope row `[cd_transport_shims]`).
`legaia-engine xa-cue <ids> [--xa-dir extracted/XA]` runs the mapping for a set of cue ids and
reports the `XA<n>.XA` bank, the filter channel and the duration / end-LBA arithmetic, checking
each resolved bank against the extracted files.

So the complete map is: **movies** = one track per file at `(1, 0)`, selected by
`fmv_id -> MVn.STR + frame range`; **XA files** = `(1, chan)` inside `XA<clip_id + 1>.XA`, with
`chan` picked per cue by the caller. The per-`(file, chan)` content is extractable via
`xa demux-disc-all` (316 channels across the 34 files - 16-channel mono voice banks and
8-channel stereo music). Which game systems fire which `(clip_id, chan)` cues beyond the menu
voice path is per-caller data, not a single table - an open census, tracked in
[`open-rev-eng-threads.md`](../reference/open-rev-eng-threads.md).

## MDEC decoder (Iki bitstream)

`MdecDecoder::decode_frame(frame)` converts a complete demuxed frame into an RGBA8 pixel buffer,
in retail's two steps: `psx_mdec::iki_mdec_codes` (the port of `FUN_801D0378`) writes the MDEC
command-word list the overlay DMAs, and `psx_mdec::decode_mdec_codes` stands in for the MDEC
hardware that list feeds. The STRv2 decoder's list goes through the same pixel stage. The list half
is held word for word to the overlay by the [retail kernel differential](../tooling/retail-kernel-differential.md);
the pixel half is written from the MDEC documentation and has no routine on the disc to compare with.

Legaia's movies use the PSX **"Iki"** bitstream variant, **not** the common STRv2 layout. The
distinguishing trait: the per-block DC and quantization scale are **not** in the entropy
bitstream. They live in a separate LZSS-compressed table right after the frame header, and the
bitstream carries only AC coefficients. STRv2 would put a per-frame qscale in the header and
each block's DC inside the bitstream; Legaia overwrites STRv2's header qscale/version fields
with the frame width/height, which is what a strict STRv2 parser rejects.

The decoder is from-scratch; sources are the PSX-SPX BS-compression pages and jPSXdec's
`PlayStation1_STR_format.txt` (format docs only).

### 1. Frame header (10 bytes)

```text
Offset  Bytes  Field
0x000   2      mdec_code_count
0x002   2      0x3800 magic
0x004   2      width
0x006   2      height
0x008   2      lzss_size   - byte length of the compressed qscale/DC table that follows
```

### 2. LZSS qscale/DC table

The `lzss_size` bytes after the header decompress to a `block_count * 2`-byte table. One control
byte's 8 bits are tested LSB-first: a `0` bit copies one literal byte, a `1` bit is a
back-reference - a length byte (`+3`, range 3..=258) then a 1- or 2-byte offset (high bit of the
first byte selects the 2-byte form; offset is `+1`, relative to the current output position;
overlapping copies allowed). For block `i` the packed word is
`(table[i] << 8) | table[i + block_count]`: top 6 bits = quant scale, low 10 bits = signed DC.

### 3. AC bitstream

Read as **16-bit little-endian words, MSB-first within each word**, beginning immediately after
the compressed table. Per block: AC run/level codes from the PSX VLC table (`AC_CODES`),
terminated by the End-of-Block code `10`. The escape code `000001` is followed by a 16-bit raw
MDEC value (`run << 10 | signed-10-bit level`). A block that fills all 63 AC positions is *still*
terminated by an explicit EOB, so the decode loop always reads the next code rather than
stopping when the coefficient index saturates.

### 4. Dequantize + IDCT

DC: `coef[0] = DC * Q_MAT[0]`. AC: `coef[zigzag[i]] = (level * Q_MAT[zigzag[i]] * qscale + 4) >> 3`,
`Q_MAT` in raster order; the movie overlay uploads the same matrix in scan order
(`2, 16, 16, 19, 16, 19, ...`, the table `FUN_801CFCDC` copies)
(arithmetic shift = floor, matching PSX rounding; not range-clamped - escape codes carry large
levels). Two-pass separable 8x8 IDCT using `IDCT_C[k][n]` (pre-scaled by 2048); the row pass
keeps full `i64` precision and the single `>> 24` after the column pass normalises a DC-only
block to `coef[0] / 8`.

### 5. Macroblock layout

Each macroblock decodes six 8x8 blocks in the order **Cr, Cb, Y0 (top-left), Y1 (top-right),
Y2 (bottom-left), Y3 (bottom-right)**. Macroblocks are laid out **column-major**: down each
16-pixel column top-to-bottom, then the next column to the right.

### 6. 4:2:0 upsampling + BT.601 colour conversion

Each Cb/Cr sample covers a 2x2 luma region. PSX MDEC outputs signed (zero-centred) samples, so
the luma is offset by `+128` on the final RGB. Fixed-point BT.601 YCbCr -> RGBA8:

```
R = (Y+128) + ((91881 * Cr) >> 16)
G = (Y+128) - ((22554 * Cb + 46802 * Cr) >> 16)
B = (Y+128) + ((116130 * Cb) >> 16)
A = 255
```

Output is a `width x height` RGBA8 buffer in row-major order.

Implementation: `crates/mdec/src/lib.rs` (`MdecDecoder`, `AC_CODES`, `iki_lzss_decompress`,
`IDCT_C`, `Q_MAT`). The disc-gated `str_mdec_decode_is_pixel_stable` test pins a decoded-frame
fingerprint as a regression guard.

## XA audio

XA-ADPCM audio is carried on Mode 2 Form 2 sectors with `submode & 0x24 == 0x24`. The demuxer
splits them by `(file_no, ch_no)` into per-channel streams. Each 128-byte sound group holds 8
sound units of 28 4-bit ADPCM samples; for stereo the LEFT channel is the even units (0,2,4,6)
and the RIGHT channel is the odd units (1,3,5,7), output L,R interleaved. The decode is bit-exact
against an external lossless reference decode of a real cutscene track.

The 8-bit coding mode is decoded too (`BitsPerSample::Eight`: 4 units/group, full-byte samples,
selected by each channel's `coding_info` width). No 8-bit audio appears on the disc, so that
path is covered by synthetic unit tests rather than a bit-exact reference.

See [`formats/xa.md`](../formats/xa.md) for the sector layout, coding-info bits, filter
coefficients, the per-sound-group decode and the demuxer invocation.

### Interleaved cutscene audio (A/V sync)

The six `MOV/MV*.STR` movies **interleave** their audio with the video at the sector level: the
video sectors (Form 1, magic `0x0160`) and one XA track (Form 2, `(1, 0)`, stereo 37.8 kHz
4-bit) share the same LBA range. The audio needs no name-based pairing - it comes from the same
sector stream as the video.

The Form-1 extract written to `extracted/MOV/*.STR` keeps the video sectors intact but truncates
each Form-2 audio sector from 2324 to 2048 bytes, corrupting the audio. Faithful playback reads
the raw 2352-byte sectors **straight off the disc image**:

- [`legaia_engine_shell::cutscene_av::decode_str_av_from_disc`](../../crates/engine-shell/src/cutscene_av.rs)
  makes one pass over the sectors through the shared demuxer
  [`psx_mdec::str_av::StrAvDemuxer`](../../crates/mdec/src/str_av.rs), routing Form-2 audio
  to a per-`(file_no, ch_no)` buffer and the rest to the `StrFrameAssembler`, then decodes the
  dominant audio channel to PCM and the video to RGBA frames.
- The browser play page opens a movie through the same demuxer (`play_fmv.rs`). Both hosts index
  frames by assembled frame (a frame that later fails to decode keeps its slot), derive the
  frame rate from the same sector stride and pick the same soundtrack channel. They differ only
  in when a frame is decoded: the native window decodes all of them up front, the page one per
  request.

**The audio cursor is the master clock.** The decoded PCM is staged into the audio output
(`AudioOut::play_xa`) and the visible frame is `audio_position / frame_period`
(`cutscene_av::due_video_frame` over `AudioOut::xa_cursor_secs`), so the picture stays locked to
the soundtrack instead of free-running on a wall-clock timer that drifts against the hardware
audio rate. With no audio track the same function falls back to a wall-clock position.

## Playback loop (`play-str`)

`legaia-engine play-str` decodes and plays one movie in a window. It has two modes:

- **`play-str <file>`** (no disc): plays a raw filesystem STR file (2048-byte Form-1 sectors,
  the `legaia-extract` shape) as **video only** - the extract truncates the interleaved audio.
- **`play-str MOV/MV1.STR --disc <bin>`**: resolves the movie inside the disc image and plays it
  **with its interleaved XA audio** in sync (raw 2352-byte sectors).

The loop:

1. Decode the video frames and (disc mode) the audio track up front
   (`cutscene_av::decode_str_av_from_disc` / `decode_str_video_only`).
2. Stage the decoded audio into `AudioOut` on the first redraw, so the audio cursor and the
   picture start together.
3. On `RedrawRequested`: show the frame due at the current playback position
   (`cutscene_av::due_video_frame`) through `RenderTarget::Texture`. With audio the position is
   the audio cursor; without, wall-clock `elapsed`. Either way the movie plays at its real rate,
   not the display refresh rate.

### Frame-rate detection

PSX STR files carry no frame-rate field; the rate is implied by how many CD sectors elapse per
frame at the 2x delivery rate (150 sectors/s). The raw 2048-byte-per-sector files preserve the
on-disc sector order 1:1 (audio sectors appear as skipped chunks), so the mean sectors-per-frame
recovers the authored rate:

```text
fps = 150 / (total_sectors / video_frame_count)
```

`psx_mdec::str_sector::analyze_str_timing` computes this and `StrTiming::frame_period` returns
the per-frame hold duration (falling back to 15 fps for a degenerate stream). All six Legaia
movies measure **exactly 10 sectors/frame -> 15.00 fps** (`MV1` = 1345 frames = 89.7 s). The
in-flow cutscene driver and `play-str` both pace to this clock when no audio track is playing;
frames are held when the host runs faster and dropped if it falls behind.

## CLI reference

```bash
# Report frame inventory + detected frame rate of a raw STR file
mdec scan-str cutscene.str

# Decode all frames to PPM images
mdec decode-str cutscene.str --out-dir frames/

# Play STR video in a window
legaia-engine play-str cutscene.str
```

## CDNAME → STR override map

The retail mapping is decoded straight from the disc: `fmv_id -> movie + frame range` via
`legaia_game_tables::fmv_dispatch`, per-scene trigger ids via `man_field_scripts::scene_fmv_triggers`,
and the post-play return scene via the master dispatch (see
[`str-fmv-table.md`](../formats/str-fmv-table.md#authoritative-runtime-mapping)).

For booting an `op*` / `ed*` scene label directly (`play --scene <label>`), the engine also
carries a label heuristic, `cutscene_str_for`, and a TOML override layered on top of it:

```toml
# legaia-cutscene-map.toml
[scenes]
opdeene  = "MOV/MV1.STR"
opstati  = "MOV/MV2.STR"
opkorout = "MOV/MV3.STR"
opurud   = "MOV/MV4.STR"
opmap01  = "MOV/MV5.STR"
edteien  = "MOV/MV6.STR"
```

```bash
# Generate a starter file pre-seeded with the heuristic mapping
legaia-engine config dump-cutscene-map --out legaia-cutscene-map.toml

# Run with the override
legaia-engine play --scene opdeene --cutscene-map legaia-cutscene-map.toml
legaia-engine play-window --scene opdeene --cutscene-map legaia-cutscene-map.toml
```

Explicit entries win; missing keys fall through to `cutscene_str_for`. API:
[`CutsceneMap::from_toml_path`](../../crates/engine-scene/src/scene/cutscene.rs) /
`from_toml_str` / `to_toml_string`.

## STR/MDEC FMV overlay residency

Data structures resident while an FMV plays (addresses from a save state during playback; they
match PROT 0970 loaded at `0x801CE818`):

| Address | Size | Stride | Contents |
|---|---:|---:|---|
| `0x801CAE08` | variable | 24 B | libcd `CdlFILE` directory cache (the `MOV` dir while an FMV plays: `.`, `..`, `MV1.STR;1`..`MV6.STR;1`) |
| `0x801CCA80` | 336 B | 56 B × 6 | ISO9660-shape directory record copies of the same six files |
| `0x801CE810` | ~150 B | variable | Path-string table (\\DATA\\MOV.STR;1, \\DATA\\MOV15.STR;1, \\MOV\\MV1A.STR;1, \\MOV\\MV6..MV1.STR;1) |
| `0x801CE8AC` | ~50 B | variable | Post-FMV return-scene labels (CDNAME shape) |

The residency check and pinned addresses are in
`legaia_parity::capture_observations::str_fmv_overlay`.

### Directory-record cache

The 24-byte records at `0x801CAE08` are PsyQ `CdlFILE` structs -
`[u32 CdlLOC][u32 size][char name[16]]` - libcd's `CdSearchFile` cache for the last directory
searched, not an FMV structure. Not a "compact MV table at `0x801CAE40`": that name-first parse
is phase-shifted 8 bytes and pairs each name with the *next* record's location. Details and the
title-capture cross-check (the same cache holding `XA1.XA..XA34.XA`) are in
[`str-fmv-table.md`](../formats/str-fmv-table.md#directory-record-cache-0x801cae08-24-b-cdlfile-records).
`legaia_game_tables::str_fmv_table::parse_entries` keeps the name-first window parse as a
capture-forensics helper.

### Post-FMV return scenes

The overlay's data section carries the CDNAME labels of seven field scenes:

```text
town0b  map01  chitei2  map02  jou  uru2  town0e
```

These are the **destinations the master dispatch hands control to after playback**, one per
mid-game `fmv_id` (1..4, 6..8). They are *not* the trigger-scene set - the `4C E2` ops live in a
different scene set, with only `chitei2` in both (a scene that returns to itself).
[`cutscene_str_for`](../../crates/engine-scene/src/scene/cutscene.rs) covers the `op*` / `ed*`
scenes in CDNAME order; its sibling constant `FMV_TRIGGER_FIELD_SCENES` records this label list.

## Field-VM FMV-trigger op

The field VM triggers an FMV via a 7-byte instruction sub-dispatched off opcode `0x4C`:

```text
0x4C  0xE2  lo  hi  _  _  _      ; PC advances by 7
            ^^^^^^
            i16 LE  fmv_id (sign-extended through FUN_8003CE9C)
```

Outer opcode `0x4C` enters the high-nibble re-dispatch at `FUN_801E0C3C` (JT base
`0x801CEE60`). The high nibble of byte 1 selects the secondary handler; the low nibble selects
the inner sub-op. For byte 1 = `0xE2`:

| Step | Address | What it does |
|---|---|---|
| Outer dispatch | `0x801DE94C..0x801DE980` | `andi 0x7F`, subtract `0x21`, jump through the 47-entry JT at `0x801CECC0`. PC += 1. |
| Outer JT entry | `0x801CED6C` | Outer op `0x4C` → handler `0x801E0C3C`. |
| High-nibble JT | `0x801CEE98` (base `0x801CEE60` + `0xE * 4`) | `byte1 >> 4 == 0xE` → handler `0x801E3040`. |
| Sub-op JT | `0x801CF010` (base `0x801CF008` + `2 * 4`) | `byte1 & 0xF == 0x2` → handler `0x801E30E4`. |
| FMV handler | `0x801E30E4` | `_DAT_8007BA78 = (s16)bytecode[2..3]`; `_DAT_8007B83C = 0x1A` (next game mode = 26 = `StrInit`). PC += 6. |

`0x801E30E4` is a label inside `FUN_801DE840`, not a callable subroutine - Ghidra promotes it to
a `FUN_` symbol because the jump table resolves to it, so it has zero static callers. The
trailing 3 bytes of the instruction are skipped by the handler's fixed `addiu s8, s8, 6` and
never read; disassemblers should leave them as opaque padding.

The two globals it writes are the only side-effects:

- **`_DAT_8007BA78`** - FMV index. The master dispatch uses it to select a 32-byte slot from
  `0x801D0A6C`. The table has 23 slots; the nine retail movies occupy `fmv_id 0..=8`, and every
  `MVn.STR` on the disc is dispatched (`MV3.STR` carries four segments by frame range; slots 9+
  are dev files absent from the disc). It is static overlay data, decoded from the disc by
  `legaia_game_tables::fmv_dispatch`; mapping in
  [`str-fmv-table.md`](../formats/str-fmv-table.md#fmv-dispatch-table-0x801d0a6c-23--32-b).
- **`_DAT_8007B83C`** - next-game-mode global. `0x1A` kicks the main mode dispatcher
  (`FUN_80017714`) into `StrInit` on the next frame, which loads the STR overlay.

#### `_DAT_8007BA78` has exactly two writers

An instruction-level sweep finds every access to `0x8007BA78` across `SCUS_942.54`, all 1233
extracted PROT entries and the extracted overlay images, in every reference form: `lui`-based
loads and stores, the address materialised by `lui` + `addiu`/`ori`, the literal 32-bit word,
and the `gp`-relative displacement (`0x760(gp)` with `gp = 0x8007B318`). The `gp` form yields
zero hits, which is what closes the enumeration.

| Site | Kind | Where |
|---|---|---|
| `0x801E30F4` (PROT 0897 `+0x148DC`) | store | field overlay, the `4C E2` FMV-trigger op |
| `0x801DDCE8` (PROT 0899 `+0xF4D0`) | store | menu/title overlay, the title attract-countdown tick |
| `0x801CEA74`, `0x801CEC94`, `0x801CECA8`, `0x801CF4E0` (PROT 0970 `+0x25C`, `+0x47C`, `+0x490`, `+0xCC8`) | loads | STR overlay dispatch + play loop |
| `0x801CFA50` (PROT 0971 `+0x1238`) | literal word | debug-menu overlay's editable-globals pointer table |

`SCUS_942.54` never touches it, in any form. The one non-instruction reference is the debug
menu's pointer-table word - the static witness for dev-menu `WORK_TBL` editing, which writes the
global through a register pointer (`FUN_801DBD04` family, field overlay 0897) that no addressing-form scan sees.

So nothing but the trigger op, the attract tick and the dev menu can set the id, and **there is
no per-FMV event table**: an FMV cannot carry teleport or story-flag side-effects of its own.
The debug "jump to beat" behaviour is the MAP CHANGE warp appliers (`FUN_801EE094` /
`FUN_801EE328`) plus the EVENT FLAG editor; see [`functions.md`](../reference/functions.md).

Coverage limits of the sweep:

- It reads raw bytes, so it cannot see code inside an LZS-compressed section. Every code-bearing
  class in `PROT/categorize.json` (`mips_overlay`, `overlay_data_blob`, `overlay_ptr_table`) is
  stored uncompressed, so no overlay hides there - an inference from the classifier, not a
  decode.
- Entry attribution uses the sector-gap entry size ([`prot.md`](../formats/prot.md)); a scan
  that over-reads entries reports the STR overlay's head again under PROT 0967 / 0968 / 0969,
  which are 6 / 4 / 2 KB (battle-tutorial overlay, a slot-B module, the STR-path table) and hold
  none of the STR code. PROT 0896 is `0x9000` bytes, too small to hold a second copy of the
  field overlay's `0x46800`-byte span.

Every one of the dispatch slot's eight words is read by the play loop and by nothing else - see
[the consumer sweep](../formats/str-fmv-table.md#every-word-of-the-record-is-a-play-loop-input).
`legaia_game_tables::fmv_dispatch` keeps six of the eight; the two it drops (`fb_x`, `fb_y`) are the
decode rect's VRAM origin, resolved in `psx_mdec::str_player`.

### Static FMV-trigger sites - exhaustive

Three sites write `_DAT_8007B83C = 0x1A` in retail, all codified in
[`legaia_engine_system::movie::cutscene_trigger`](../../crates/engine-system/src/movie/cutscene_trigger.rs) as
`FMV_TRIGGER_SITES`:

| Site | Function | Mode-write addr | FMV-id source | Trigger condition |
|---|---|---|---|---|
| `field_vm_op_4c_e2` | `FUN_801DE840` | `0x801E3104` | signed 16-bit LE operand of the field-VM instruction | bytecode hits `0x4C 0xE2 lo hi` |
| `title_attract_loop` | `FUN_801DD35C` (label `FUN_801DE234`) | `0x801E0F50` | hardcoded `0` (= `MV1.STR`, intro) | title-screen idle countdown `DAT_801ef16c` underflows |
| `title_tick_inline` | `FUN_801DD35C` | `0x801DDCF0` | inline: `sh zero, -0x4588(v0)` zeroes `_DAT_8007BA78` at `0x801DDCE8` immediately before | fall-through past the decrement at `0x801DDCCC` (`bgez v0, 0x801DFC3C` not taken) |

Both title-side sites live in the per-frame title-overlay tick `FUN_801DD35C`; `FUN_801DE234` is
a Ghidra-promoted label inside its body. The `0x801DDCF0` site is the one a watchpoint pins in
practice - every per-frame decrement passes through `0x801DDCCC` and the underflow path writes
the mode byte before any sub-call (see [`boot.md` § Tick function](boot.md#tick-function)).

### The per-scene trigger assignment is disc-sourced (the "runtime-reconstructed" reading is falsified)

The scene scripts live **LZS-compressed** inside each scene's MAN, so a raw bytewise PROT scan
cannot see the trigger ops. Decompressing every scene MAN and walking its scripts with the
field-VM disassembler (`asset field-op-census --only '4C E2' --context`,
`man_field_scripts::scene_fmv_triggers`) recovers the full assignment statically; each op sits
in a partition-2 record:

| Scene | `fmv_id` |
|---|---|
| `town01` | 1 |
| `garmel` | 2 |
| `deroa`, `chitei2` | 3 |
| `dohaty` | 4 |
| `taiku` (entry 0373's streamed MAN) | 5 |
| `town0d` | 6 |
| `uru` | 7 |
| `jouine` | 8 |

One op per scene; no other scene MAN carries one. Pinned by the disc-gated
`scene_fmv_triggers_disc` test; full table in
[`str-fmv-table.md` § Per-scene trigger assignment](../formats/str-fmv-table.md#per-scene-trigger-assignment-disc-sourced).
The trigger bytecode is not reconstructed at scene load - the ops are simply compressed on disc.

`taiku` is the one trigger a raw sweep does see, because its MAN is the uncompressed type-3 chunk
of the streaming entry 0373 rather than a bundle's LZS slot. The sweep's other in-range hits
(`koin1b` `fmv_id 7`, and matches inside `level_up`, `card_data` and VAB sample data) decode as no
script: the census counts no clean `4C E2` in any of them.

### Per-STR FMV trigger corpus

Nine save states captured right before each FMV begins playing, one per `fmv_id ∈ 0..=8`, pin
the trigger-side state across the full retail range:

- `_DAT_8007BA78 = expected_fmv_id` (s16 LE) for each save
- `_DAT_8007B83C = 0x1A` (StrInit) for every save
- `_DAT_8007BAC8 = 2000` (BGM ID) for every save
- active scene = `map01`, `recover_base()` = `0x80139530` (`map01`'s field-pack base) for every
  save

The states were produced through the **debug menu**, not by stepping a scene's trigger op: the
`4C E2 lo hi` byte sequence appears in no save's field-pack RAM. So the corpus pins the
`(fmv_id, game_mode)` tuple, and the per-scene assignment comes from the disc walk above. It is
codified at `legaia_parity::capture_observations::cutscene_trigger_corpus` and exercised by
the disc-gated test
`crates/parity/tests/real_saves.rs::cutscene_trigger_corpus_pins_fmv_id_across_nine_saves`.

### Engine port of the trigger flow

The field-VM port handles the op as `trigger_fmv(fmv_id: i16)` in
[`legaia_engine_vm::field`](../../crates/engine-vm/src/field.rs); the world's
[`FieldHostImpl`](../../crates/engine-core/src/world.rs) records the request as
`World::cutscene.pending_fmv_trigger` plus a `FieldEvent::FmvTrigger { fmv_id }`.

```mermaid
sequenceDiagram
    participant VM as Field VM
    participant W as World
    participant H as Host
    VM->>W: op 4C E2 sets pending_fmv_trigger
    Note over W: next tick, top of frame
    W->>W: resolve fmv_id, enter SceneMode Cutscene
    Note over W: field VM suspended
    H->>W: active_fmv_str_filename
    H->>H: demux + decode movie, play with audio
    H->>W: finish_cutscene
    H->>W: apply_pending_fmv_handoff
    W->>VM: field resumes, PC past the op
```

- The **next** `World::tick` consumes `pending_fmv_trigger` at the top of the frame - one frame
  after the op fires, as `FUN_80017714` reads the next-game-mode global a frame late. If the id
  resolves to a playable slot (`cutscene::fmv_index_to_str_filename` is `Some`) the world flips
  into `SceneMode::Cutscene` and records the active FMV (`World::active_fmv()`).
- While the FMV plays the world **suspends the field VM** (the STR overlay owns the frame in
  retail). The host polls `World::active_fmv_str_filename()`, plays the resolved `MV*.STR`, and
  calls `World::finish_cutscene()` when playback ends, which returns to the field with the
  program counter already past the op.
- A `fmv_id` whose slot points at a dev/missing path is drained as a no-op (no mode flip).
- `fmv_index_to_str_filename` mirrors the retail nine-slot map - `fmv_id 0..=8`, `MV3.STR`
  shared by slots `2..=5`, dev slots `9..=22` returning `None` - and its sibling
  `fmv_post_play_return_scene` carries the `0x801CE8AC` list. The disc-parsed
  `legaia_game_tables::fmv_dispatch::FmvTable` is the authoritative source.

Per host:

| Host | What it does |
|---|---|
| `legaia-engine play` (headless) | runs the flow and decodes the resolved STR via MDEC to report its frame count |
| `play-window` (native) | resolves and decodes the movie (shared `cutscene_av` module with `play-str`), suspends world ticks, shows the due frame per redraw, then calls `finish_cutscene()` |
| browser play page | `play_fmv.rs`: the page installs the movie's disc segment, the runtime demuxes and decodes it, and the page draws frames paced off its audio cursor |

When booting from a **disc image** the movie is read from the ISO with its interleaved XA audio
and the video is paced off the audio cursor; from an **extracted root** it plays video only (the
extract truncates the audio). What the movie does to the BGM - retail's movie path never touches
the sequencer, the title attract releases the title theme and `CARD INIT` restarts it - is one
engine policy both hosts consult (`legaia_engine_system::movie::movie_audio`), described in
[`audio/bgm-control.md`](audio/bgm-control.md#movies-and-the-score).

## In-engine 3D opening (the five-scene New-Game chain)

Not every cutscene is an STR movie. The New Game opening - the "Genesis tree" prologue with the
*"…the Seru."* narration - is a chain of **field scenes running in game mode `0x03` (field
RUN)**, rendered in 3D by the engine. `MV1.STR` is the title-attract movie, not this sequence
(see [`boot.md`](boot.md#the-opening-scene-chain--the-fun_801d1344-intro-skip)).

Each scene runs one **timeline record**: a field-VM script in MAN partition 2 that stages camera
shots, pokes actors, spawns narration and ends by changing scene. The rest of this section is
the record format, how it is spawned and paced, and how the port executes it.

```mermaid
flowchart LR
    A["opdeene<br/>creation crawl"] -->|"0x3F SceneChange"| B["opstati<br/>Seru crawls"]
    B --> C["opurud<br/>Mist crawls"]
    C --> D["map01<br/>fly-in + title card"]
    D -->|"tile 0x1D, 0x5B"| E["town01<br/>pan, name entry, walk-out"]
    A -.->|"Select held after GFLAG 26:<br/>intro skip"| E
```

### The five-scene chain

NEW GAME boots **`opdeene`** (CDNAME/PROT #748) and the opening chains through **five scenes
with zero input** (pinned by a PCSX-Redux cold-boot pixel capture; disc-gated oracle
`crates/engine-scene-host/tests/opening_full_chain_e2e.rs`):

| Scene | Content | Opening record + how it spawns |
|---|---|---|
| `opdeene` | Creation-myth crawl (14 + 8 pages) over the Genesis-tree vignettes | timeline P2[18], spawned by op `0x44` (`44 23`) in the P1[0] entry system script; ends with a `0x3F` SceneChange to `opstati` |
| `opstati` | Seru-intro crawls (3 + 6 pages) | P2[0], op `0x44` (`44 21`); chains to `opurud` |
| `opurud` | Mist-story crawls (4 + 3 + 5 pages) | P2[9], op `0x44` (`44 32`); chains to `map01` |
| `map01` | World-map fly-in: static "twilight of humanity" title card + a 5-page crawl over an aerial approach of Rim Elm | P2[38], spawned by the **walk-on tile trigger** at the arrival tile; scene-changes into `town01` at tile `(0x1D, 0x5B)` |
| `town01` | Establishing pan → **name entry** → Vahn's walk-out (the walk-out is post-confirm) | P2[3], walk-on tile trigger; C1 gate lists flag `0x225` (one-shot) |

The natural chain needs no input. A held Select at any time after `opdeene`'s timeline arms
`GFLAG 26` (near the record's top) fires the `FUN_801D1344` `town01` scene-change packet - the
**intro skip**, not a hand-off gate. See
[`boot.md`](boot.md#the-opening-scene-chain--the-fun_801d1344-intro-skip).

### Record spawn mechanisms (live-probe-pinned)

An exec-breakpoint on the record dispatcher `FUN_8003BDE0` across the whole opening fires
**exactly five times** - one opening record per scene, via two mechanisms:

- **Field-VM op `0x44` SPAWN_RECORD** (`opdeene` / `opstati` / `opurud`). The scene's P1[0]
  entry system script runs `[44, global_index]`; the dispatcher (`FUN_801DE840` case `0x44`,
  call site ra `0x801DF098`) hands it to `FUN_8003BDE0` with the gate forced to 1. The operand
  is a **global** record index, re-based into partition 2 by subtracting the partition-0/1
  record counts (`- N0 - N1`). See
  [`script-vm/opcodes-spawn-state.md`](script-vm/opcodes-spawn-state.md#0x44-0x4f-record-spawn--camera--render--state--move-block).
  Engine: `legaia_engine_vm` decodes it as `SpawnRecord` and the host installs the record
  ([`FieldActorSpawnHost::spawn_scene_record`](../../crates/engine-vm/src/field/host/actor_spawn.rs) →
  [`World::install_spawned_record`](../../crates/engine-core/src/world/narration.rs)).
- **Walk-on tile trigger** (`map01` / `town01`). The per-frame tile trigger `FUN_801D1EC4` →
  `FUN_801D5630(1, x, z)` → `FUN_8003BDE0(x, z, rec[2], rec[3])` (ra `0x801D218C`): kind-1
  records `[tile_x][tile_z][p2_record][gate]` in the scene `.MAP`'s `+0x10000` trigger block
  (and its `+0x12000` fallback window - see
  [`field-locomotion.md`](field-locomotion.md#trigger-block-0x10000---four-kind-sub-tables)).
  The scene-entry seat lands *on* the trigger tile, and the stale last-tile compare fires the
  same tick, so an arrival spawns the opening record immediately. Past the arrival the compare
  is the player tick's: retail calls `FUN_801D1EC4` only from the settle `FUN_801D1BA0`
  (`0x801D1D80`), once a game frame and ahead of the tick's follow ease (`0x801D1834`), so a
  crossing spawns its record on a frame, and that frame still eases on the lock the tick read
  before its pad step (the walk-on frame's pin in `korb3` `P2[2]`). The pass reads the player
  where the tick left him, before any record slice: `garmel` `P2[0]`'s record moves Vahn from its
  first slice, and retail's focus holds the tick's `z` (`8000`) under the new zone's pitch while
  he stands at `8016`. A snap arm in the record's first slice composes after that pass and is the
  frame that shows: in `tunnelc` `P2[5]` the tick's settle leaves Vahn at `y` `-24` and the ease
  composes there (eye Y `569`), then the record's `[4C 39]` stores the floor `-608` into `+0x16`
  (`0x801E10B8`) and snaps on it (eye Y `3671`), a store-and-entry breakpoint film of the player
  words, the eye and the tick's entries (`autorun_field_walk_film.lua`'s `LEGAIA_WRITES`). The port
  routes a slice's snap before its follow pass, so the pass stands down on a frame a snap already
  wrote. `gate = 1` spawns the P2
  record; `gate = 0` records are object-binds consumed at scene init (`FUN_8003A55C`) and never
  spawn. Engine:
  [`field_regions::TileTrigger` / `parse_tile_triggers` / `lookup_tile_trigger`](../../crates/engine-field/src/field_regions.rs),
  [`Scene::field_tile_triggers`](../../crates/engine-scene/src/scene/scene_ty.rs), `SceneHost`'s
  `spawn_arrival_trigger_record`.

Before spawning, `FUN_8003BDE0` checks the P2 record's **C1/C2 story-flag gates** against the
bitmap at `DAT_80085758` (`bit = byte[flag >> 3] & (0x80 >> (flag & 7))`): **C1 blocks the spawn
if ANY listed flag is set** - the one-shot mechanism (`town01` P2[3] lists `0x225`, set once the
opening has played) - and **C2 requires ALL listed flags set**. Engine mirror:
[`World::p2_record_gates_pass`](../../crates/engine-core/src/world/narration.rs) over
[`man_field_scripts::partition2_record_gates`](../../crates/engine-field/src/man_field_scripts/partitions.rs).

#### The entry script's install slice runs before an arrival record

The MAN loader runs the scene's system script once before the first actor-list pass:
`FUN_8003AEB0` calls the install `FUN_8003AB2C` (`jal` at `0x8003BAD8`), which drives the
dispatcher `FUN_801DE840` itself (`jal` at `0x8003AD4C`). An arrival record is spawned later,
by the player tick's tile compare, so on the arrival frame the entry script's first ops land
before the record's. The engine installs the record at scene entry and opens its first tick
with the install slice, ahead of the record contexts
(`World::step_install_slice_ahead_of_records`, all three field-run arms); the tick's own system
pass then runs as the script's second.

Where the load is held (the retail-faithful mode), the slice runs inside the hold instead, and the
first tick runs only the second pass (`World::run_install_slice_in_load`). The field init's poller
loop (`0x801D72D4..0x801D7320`) reads the track the slice named and then the side-band bank, `55`
vsyncs each, so the new scene's music opens `55` vsyncs ahead of its first frame, under the last of
the black. The slice's cues, camera words and effects wait for that frame, since nothing drains
them in game mode `2`.

The order is visible in `town01`. `P1[0]` sets the walking tile window `46 24 F6 FA 08 0E`
(`(-10, -6, 8, 14)`), and the opening record `P2[3]` then sets `46 24 EF F3 0A 1F`
(`(-17, -13, 10, 31)`), the window the `rim_elm_zoom_intro` capture holds through the
establishing pan. With the record stepped first, the walking window stood for the whole pan,
and the [crop and the actor cull](engine.md#the-crop-and-the-cull-hold-under-a-scripted-shot)
hid most of Rim Elm while the camera closed on Vahn's house. Pinned by
`crates/engine-session/tests/town01_opening_view_window_disc.rs`.

#### Flag 7: the records retail never spawns

The MAN installer `FUN_8003AEB0` opens every scene load by raising system flag `7`, before it
reads the MAN (`lbu v0,0x1618(v1)` / `ori v0,v0,0x1` / `sb v0,0x1618(v1)` at
`0x8003AEEC..0x8003AEF8`, `v1 = 0x80084140`: byte `0x80085758`, bit `0x01`). No shipped script
clears it - the disc-wide field-VM walk finds only `0x7x` tests and `0x5x` sets of it - so from
the first scene of a New Game on it is always up: the `s1_newgame_field` capture (`opdeene`) and
every later retail state read it set.

A C1 list naming flag `7` therefore shuts its record for good. Over a hundred partition-2 records
across the disc carry one, and they are developer leftovers: `town01` / `town0c`'s
`サウンド外` / `サウンド内` ("sound outside / inside") are a bare `Greetings.` box on walk-on tiles
south of the Genesis Tree clearing, and the `izumi` / `vozz` / `conc` / `rikuroa` / `geremi`
records named `Ｐ`, `Ｑ`, `Ｒ`... are camera and seat test points. An engine that skips the
loader's write runs all of them. Engine:
[`World::man_load_entry_flags`](../../crates/engine-core/src/world/narration.rs), called from
`SceneHost::load_scene` and again after a card load re-applies the save's flag bank; disc test
[`man_load_flag7_dev_records_disc.rs`](../../crates/engine-scene-host/tests/man_load_flag7_dev_records_disc.rs).
The loader's next writes (flag `0x16` cleared, then raised under the boot latch `DAT_8007B71C`)
are not modelled.

### The `opdeene` timeline record

`opdeene`'s timeline record (partition 2, record 18; record start at MAN offset `0xA47`) is a
field-VM script that interleaves:

- camera staging - op `0x45` `Camera Configure` (a 23-byte payload block) and op `0x46`
  `ViewWindow` (the camera visible-tile-window setter,
  [`encounter.md`](../formats/encounter.md#the-scratchpad-window-0x1f8003e8eb));
- actors - op `0x23` `MoveTo` and op `0x34` `Effect` spawns;
- the intro-skip arm - op `0x2E` `GFLAG_SET 26` (`2E 1A` at `0xA5E`);
- **inline narration text** (below);
- the terminal `0x3F` SceneChange to `opstati`.

### Inline narration format

The narration is carried as **inline ASCII text pages embedded in the timeline script**, not as
a `MES` text id. A **crawl block** is introduced by field-VM op `0x4C` in its outer-nibble-8
form with an extended target `tt`, the cutscene context `0xF8` in the opening:

```text
0xCC tt 0x80 N          ; op (0xCC = 0x80|0x4C extended), N = page count
1F <ascii…> 00          ; page 1
1F <ascii…> 00          ; page 2
…                       ; N pages total
```

Each page is framed `0x1F <printable ASCII> 0x00`, with the dialog renderer's two-byte name
escapes (`0xC1..=0xC7` and an operand byte, any value) allowed inside. The page count `N` equals
the number of framed pages that follow, which validates the parse.

The op's arm (`0x801E1ECC..0x801E1FBC` in `FUN_801DE840`) halt-acquires the context it runs on
(`ori v0,v0,0x400` at `0x801E1F24`) and allocates the roller over the pages; it reads the target
for nothing else, so a crawl can run on any actor. Five records outside the opening open one on
an actor's context: `town0b` `P2[23]` (`0x5B`), `rikuroa` `P2[54]` (`0x05`), `vozz` `P2[17]`
(`0x06`, Ozma's speech as he hatches), `ropeway` `P2[31]` (`0x21`) and `map01` `P2[39]` (`0x12`).
A record waits for its crawl by testing that context's halt bit (`B3 06 0A` in `vozz`), which
the roller clears as it retires its last page; a retail recording of the `vozz` beat holds the
record on that test for the whole crawl. The engine's timeline keeps the crawl's target
(`CutsceneTimeline::narration_target`) and holds the test on it, and resolves each page's name
escapes through the live name tables (`World::narration_page_text`).

The context need not be a modal timeline either. `rikuroa` `P2[54]`, Terra's speech to Noa after
the Genesis Tree revives, is spawned by the scene's entry script (`44 60`, once `0x2C9` is up),
which the engine runs as a helper context beside the field rather than as the modal timeline;
the arm opens the roller the same way from it. Both installs parse the record's narration
blocks (`World::install_helper_record`, `World::install_cutscene_timeline_record`).

A sibling **title-card block** `[0xCC 0xF8 0x89 b1 b2]` carries the same page framing (after
an optional short placement word) but presents differently: the pages show **simultaneously**,
centered, and a later card block whose pages are blank clears the card. `map01`'s fly-in uses it
for the "twilight of humanity" card and its clear.

The op is not a card of its own: it is `4C 89` on the cutscene context, the dialog pager's
automatic press (`_DAT_80073F00 = b1 | b2 << 8`, [menuctrl](script-vm-menuctrl.md#4c-89-the-dialog-auto-press)),
and its lines are an ordinary text segment. The runner parks the record on that segment until the
pager has opened the box, typed the lines and pressed for itself, as it does for any text. A
per-vsync capture of the zero-input opening off `s1_newgame_field`
([`autorun_audio_timeline.lua`](../../scripts/pcsx-redux/autorun_audio_timeline.lua) logging the
pager state `0x801F2734`, beside `autorun_opdeene_pacing.lua`'s record PC) holds `map01`'s
`P2[38]` on its card (`+0x72`) for 100 vsyncs: states `2`, `11` while the three lines type,
`0x19`, the press, then `4`, the rows held by the `0x24` continuation behind the page. The blank
card at `+0xF2` loads into those rows and scrolls them out (`5`, `12`, `11`, `15`, `0x19`) for 38
vsyncs; `opurud`'s blank page at `+0xA5` takes 20. The engine keeps the card's presentation and
runs the same pager over the lines without drawing it (`CutsceneTimeline::card_pager`, the held
rows in `card_held_box`): the record waits as retail's does. Pinned by
`engine-session/tests/opening_title_card_pager_disc.rs`. The other cards on the disc (`concend`,
`dream`, `jouine`, `noaru`, `uru`, `urudre2`) set a press of `120` to `300` frames and hold
their records for it.

Five rules follow from the card being the pager's box:

- **Any context parks on it.** The runner parks every engaged context on its text, so a helper
  record's card holds that record exactly as the modal timeline's does. `uru` `P2[36]`, Tieg's
  parting words, is spawned by his talk (`44 54`) and runs as a helper context; its five cards
  set `180` frames each, and the box after them is Gala's waking line.
- **A typed page waits for the press.** State `0x19` holds every page end, the last one
  included, so a card's record resumes on the automatic press, not when the typing ends.
- **A card's lines load into the box the record left up.** A `0x24` box just before a card
  (`dream` P2[2] and P2[4]) hands the card its rows, as it would any next line, and is not drawn
  on under it.
- **A card's box takes the format the record writes ahead of its lines.** The VM runs the ops
  between the press and the first line before the runner parks on it, so a `4C E0` there formats
  the card's box. `noaru` `P2[31]`'s "Songi" card sets `4C E0 00`, the instant-page latch:
  retail's pager enters the line whole and waits its `120` press from the next frame (states `2`,
  then `0x19` for `120` vsyncs). The card install applies each such `4C E0`
  (`World::write_dialog_window_format`).
- **The press closes the card** unless the page ends on a `0x24` continuation (`map01`'s card,
  whose rows the blank card scrolls out), and an ordinary line that loads into the box replaces
  it. The engine draws a card as an overlay and the play hosts give the field a neutral pad while
  one is up (`BootSession::claim_tick`), so a card left drawn past its box leaves the next box
  waiting for a press no button delivers - the softlock a helper's card left drawn would cause on
  Gala's line. Pinned by `engine-session/tests/uru_tieg_fire_droplet_disc.rs`, which drives the
  record through `claim_tick` as both hosts do, and for every other helper record with a card
  (`concend` P2[0], `dream` P2[1..4], `jouine` P2[16], `noaru` P2[31], `urudre2` P2[9]) by
  `engine-session/tests/helper_card_records_disc.rs`.

The parser is [`legaia_scene_formats::cutscene_text`](../../crates/scene-formats/src/cutscene_text.rs)
(`parse_narration` / `narration_pages`), which distinguishes `NarrationKind::Crawl`
(`op0 = 0x80`) from `NarrationKind::Card` (`op0 = 0x89`); the engine surfaces a card via
`World::cutscene.card`. It decodes the runtime disc bytes - no narration text is in the repo.
`opdeene` carries two crawl blocks, 14 + 8 pages. Inspect with:

```bash
legaia-engine man-scripts --scene opdeene --disc "<disc>.bin" \
  --narration --disasm-partition 2
```

The disc-gated test `crates/engine-scene/tests/opdeene_narration.rs` checks the structure (two
blocks, 14 + 8 pages, every page non-empty ASCII, declared count matches decoded), and
`actor_crawl_narration_disc.rs` the `vozz` block on actor `0x06` and the list of actor-context
crawls.

### Narration playback - the crawl roller (`FUN_80037174`)

The narration is a **bottom-up scrolling crawl**. The `[CC F8 80 N]` op spawns an on-screen-text
actor whose handler is `FUN_80037174` (SCUS-static):

- One roller actor owns all `N` pages of a block and runs as a **child context**: the parent
  timeline **keeps executing** while the pages scroll, so the camera cuts, fades and
  `WaitFrames` authored between crawl blocks play **under** the text. (A cold-boot capture of
  `opdeene` crawl 1 shows the eye cut from an establishing shot through the Genesis-grove
  foliage to the villager tableau while the crawl scrolls; probe
  [`autorun_crawl1_capture.lua`](../../scripts/pcsx-redux/autorun_crawl1_capture.lua).)
- The spawn is a halt-acquire on its target, the player (`ori v0,v0,0x400` at `0x801E1F24`), and
  the roller clears that bit as it retires its last page. A second block's spawn therefore
  retries until the first roller is gone - two rollers never stack.
- Each line is drawn centered with **all glyphs at once** (no typewriter), scrolling upward
  inside a clipped window; several lines are visible at once.

**Geometry and speed come from the scene.** The roller reads a config block through
`*0x801C6EA4` (`+0x4C` window top, `+0x4E` line slots, `+0x50` scroll divisor, `+0x52` release
count). The scene reset `FUN_8003A024` stores `0x40 / 8 / 4 / 0` and a `CC F8 E8` seed op
overwrites the first three. A `4C E8` release count is block state too, so it dies with the scene:
`map01`'s closing release of 5 must not reach a later scene's crawl. Every crawl block on the disc runs on a seed op placed immediately
before it, or on the one an earlier block of the same scene left:

| Scene | Seeds (`top / slots / divisor`), in script order |
|---|---|
| `opdeene` | `0x40 / 8 / 4` (all three words zero - the defaults) for both blocks |
| `opstati` | `0x80 / 5 / 5`, then `0x80 / 5 / 4` |
| `opurud` | `0x80 / 4 / 4` twice, then `0x80 / 4 / 3` (the second block reuses the first seed) |
| `map01` | `0x80 / 5 / 4` |

The line pitch is a fixed 16 (retail `addiu s3,s3,0x10`). The clock is the adaptive frame step
`DAT_1F800393`: the accumulator gains it each frame and a pixel of climb happens when it reaches
the divisor, the remainder dropped.

The cold-boot `opdeene` capture (`s1_newgame_field`) holds the frame-step floor `DAT_8007B9D8`
at `3` and a live roller's accumulator at `3` one frame after a step, so at divisor 4 the crawl
climbs a pixel every two frames - 10 px/s. The same capture pins the roller's `n + 1 = 9` slot
states and its sub-scroll. The floor's writer is the scene: `opdeene`'s prescript record 16
opens with move-VM ext sub-op `0x2F` operand `3` (stored to `DAT_8007B9D8` at `0x801D45E4`,
PROT 0897). The engine's field scene entry installs the loader's `2`, the stager raises it to
`3` before the first crawl opens, and the roller takes the world's cadence at open.

The narration does **not** gate the `town01` hand-off: the roller is timer-driven, and the
intro skip fires mid-narration too
([`World::take_prologue_handoff`](../../crates/engine-core/src/world/narration.rs) tears down the
playing narration / card / timeline wholesale).

#### Where a record waits for its crawl

A record that wants its pages to finish waits on `B3 F8 0A` - the halt-bit test on the player.
Nothing else holds the parent; the terminal SceneChange does **not** wait for a roller. A
per-vsync capture of the zero-input chain
(`scripts/pcsx-redux/autorun_opdeene_pacing.lua`: record PC + roller retire count + scene label)
shows the three cases:

| Record | Behaviour |
|---|---|
| `opurud` | parks on `B3 F8 0A` (`+0x491`) until its 5-page roller retires the last page; runs its `3F` four vsyncs later |
| `opstati` | runs its `3F` 70 vsyncs after its roller ends |
| `opdeene` | carries no such test: its `3F` executes with the 8-page Seru-history roller three pages short of retiring, and the scene load tears the roller down with the rest of the actor pool |

The engine's stepper has exactly retail's two holds: at a **new** block's op while a prior
roller still scrolls, and at a `B3 F8 0A` while any pages are still up. It does not park at the
crawl op or at the terminal SceneChange. Parking at the crawl op would serialize the roller
against the authored tail: `map01`'s fly-in record follows its final crawl with `WaitFrames`
600 + 330, and the retail leg span only fits those waits running concurrent with the roller.

Retail has no hidden per-context parallelism beyond this: its actor lists are walked in full
every frame (`FUN_8002519C`), so the timeline, the crawl roller and the camera mover each get
one run-until-yield slice per frame, and the engine runs them the same way. What matters is the
clock unit - see [Record pacing](#record-pacing---the-60-hz-sub-clock).

#### Roller op operands (Ghidra-traced)

The spawner and the geometry config are two distinct sub-ops of field-VM op `0x4C`
(`MENU_CTRL`), dispatched by `switch(op0 >> 4)` then `switch(op0 & 0xF)` inside `FUN_801DE840`
(`see ghidra/scripts/funcs/overlay_0897_801e0c3c.txt`). Both take the cross-context target
`0xF8` (the player / camera-anchor actor).

**Spawn - `CC F8 80 N`** (op0 `0x80`: outer nibble `8`, sub `0`). `N` is the page count. The op
allocates a child actor from the template `DAT_801F28A0` (via `FUN_80020DE0`, which copies
template `+0x8 = FUN_80037174` into the actor's handler word `+0xC`), points the child's script
pointer `+0x90` at the operand's `N` byte, and leaves the following bytes framed
`[N][page0]…[page(N-1)]`. The parent then measures each of the `N` pages (`FUN_8003CA38`) to
advance its own PC past the whole block and continues. The roller reads `N` back as the first
byte at `+0x90`.

**Geometry config - `CC F8 E8 …`** (op0 `0xE8`: outer nibble `0xE`, sub `8`; 10-byte op). The
handler at `0x801E3378` advances the PC by `0xA`, then fetches four signed-16 LE words at
operand `+1/+3/+5/+7` via `FUN_8003CE9C`. `word3` is a selector only - it is never stored:

| `word3` | Action | Store address |
|---|---|---|
| `0` | seed the three geometry words at `_DAT_801C6EA4`: `+0x4C = word0`, `+0x4E = word1`, `+0x50 = word2`; a source word of `0` takes the default `0x40` / `0x08` / `0x04` | stores `0x801E34B0/B4/BC`, defaults `0x801E348C/98/A4` |
| `1` | find the live roller by handler (`FUN_8003CF04`), then **pause** it (`word0 == 0`: actor `+0x10 \|= 0x80000`) or write the stop trigger `+0x52 = word0`; with no live roller (`beqz` at `0x801E33DC`) nothing is written | `0x801E3408` / `0x801E3414` |
| `2` | **resume** the roller (clear `+0x10 & ~0x80000`) | `0x801E343C` |
| `3` | unlink the child and raise the terminal-kill flag (`+0x10 \|= 8`) | `0x801E347C` |

Not `4C 88`: op0 `0x88` (nibble-8 sub-8) is a different op that writes
`_DAT_80084628/80084624/8008462C`. `FUN_8003CF04` is a list **finder** (walks `0x8007C34C`
matching `node[+0xC] == handler && !(node[+0x10] & 8)`), not a kill function.

**Seed meaning** (from the roller `FUN_80037174`'s reads; `_DAT_801C6EA4` holds a **pointer** to the seed block, re-loaded with `lw 0x6ea4` before each read):

| offset | role | default |
|---|---|---|
| `+0x4C` | window **top Y**. Slot `i` draws at `Y = (+0x4C) - subscroll + 16*i` (`0x80037554..0x80037564`, `+0x10` per slot at `0x8003760C`), centred at `X = (0x140 - width) >> 1` past its lead byte (`0x80037588..0x800375AC`); see [the line's x](#the-crawl-lines-x). | `0x40` (64) |
| `+0x4E` | **line-slot count** `n`. The roller keeps `n + 1` slot states at `actor+0x80…` (`0xFF` empty, `0xFE` blank page, `1` text; written at `0x800373A8`). | `0x08` (8) |
| `+0x50` | scroll **divisor**. A per-actor accumulator (`actor+0x50`) gains the frame step `DAT_1F800393` each frame unless `+0x10 & 0x80000` (`0x80037228..0x80037250`); on reaching `+0x50` it resets to zero and the sub-scroll `actor+0x9E` (0..15) steps (`0x80037254..0x8003727C`). The first pass primes the sub-scroll at `0xF` and the accumulator at the divisor (`0x800371C4..0x800371DC`), so the first page enters at once. | `0x04` (4) |
| `+0x52` | **release line count**. With it non-zero and slot 1 occupied, the roller pauses itself (`actor+0x10 \|= 0x80000`) and clears `+0x52` when the pages retired so far (`actor+0x6A`, plus one if slot 0 is occupied) equal it (`0x800373BC..0x80037428`). Written only by the `word3 == 1` sub-mode. | `0` |

The **clip window** is `Y` from `(+0x4C) + 4` to `min((+0x4C) + 16*n - 1, 0xE8)`, `X` from `0` to
`0x13F`, so lines enter and leave it a pixel at a time: a `DR_AREA` pair the roller links after its
lines (`0x80037610..0x800376D4`), so it executes before them, and a second pair restoring the draw
environment's area linked ahead of them (`0x80037434..0x800374D4`). A full 16-pixel climb shifts the slot
states up one, counts a retired page when slot 0 held one, and admits the next page at slot `n`.
The block ends when the retired count reaches the page count: the roller clears its parent's
`+0x10` bit `0x400` and kills itself. The parent is the roller's `+0x94`, the context the crawl
op halt-acquired (`sw s5,0x94(v0)` at `0x801E1F80`); with it null the clear is skipped
(`beq a0,zero` at `0x800376FC`). The `4C E8` kill (`word3 == 3`) frees the same word before it
raises `+0x10 |= 8` (`0x801E344C..0x801E3468`), and a block of no pages retires on its first pass.
The port keeps the link as the roller's parent (`CutsceneNarration::with_parent`, the op's
target byte): a target the channel set carries has its `0x400` raised at the op and cleared by
the retirement or the kill (`World::release_crawl_parents`), so a record's `B3 <id> 0A` reads
that word and an explicit `B2 <id> 0A`, the one cross-context op the halted-target early-out lets
through, frees the wait under the scroll. The player keeps no `+0x10` word in the port, so a
`B3 F8 0A` wait reads the roller. Both roller differentials compare the release.

<a id="the-crawl-lines-x"></a>

**The line's x.** The roller measures the whole page, its `0x1F` lead included (`jal 0x80035F04`
with `a0 = s1` at `0x80037588`), and draws from the page's second byte (`a0 = s1 + 1` at
`0x80037594`) at `x = (0x140 - width) >> 1`. The measure walks every byte to the `0x00`, so the
lead adds `widths[0x1F] + DAT_800740E8 + 1`: the SCUS width byte for `0x1F` (`0x80073F3B`) is `0`
and the glyph pad reads `0` under the crawl, one pixel in all. A line therefore sits one pixel left
of `160 - advance / 2` whatever its advance's parity (`engine-ui::crawl_line_left_x`, held to
`FUN_80035F04` by the retail differential `a_crawl_page_measures_its_lead`). Centred on `160`, every
line of `vozz_ozma_hatching_crawl` stands one pixel right of retail's; placed this way the text
columns coincide and the state's image reads `.953`, against `.942` centred. Grade `disassembly` + `capture`.

**Port.** [`CutsceneNarration`](../../crates/engine-field/src/cutscene_narration.rs); its
`RollerSeed` is read off the seed op before each block. Both hosts draw the crawl through
`engine-screens::field_screens::cutscene_narration_stage_draws`, which cuts every glyph quad to
the clip window's rows, so a line entering at the foot or leaving at the head shows the part
inside, as retail's `DR_AREA` pair leaves it. The area's rows are absolute (`top + 4 + 240 *
buffer`, `0x80037660..0x80037698`) while the glyph sprites take the field's draw offset `(0, 4)`,
so on screen the window is `top..bottom - 4`: a display-crop of a retail state in `opdeene`'s first
crawl holds its text on rows `64..=187`, and a line enters four rows later than the window the
roller computes would let it (`RollerSeed` keeps the computed window, `stage_clip_window` the
shown one). It draws in the dialogue white (`(206, 206, 206)`,
ink 7), the colour a retail film of `opdeene`'s first crawl reads off every glyph. The roller counts display
vsyncs: `World::tick` is one retail vsync and hands it `display_frame_step`, and the roller
runs one pass of the handler per `frame_step` vsyncs (the cadence it was opened at), adding that
step to its accumulator the way retail adds `DAT_1F800393`. Disc-gated
`crates/engine-scene-host/tests/opdeene_narration_playback.rs` cold-boots `opdeene` and drives the
crawl blocks to completion; `opening_full_chain_e2e.rs` asserts the block cadence across all
five scenes.

#### The single-line balloon is a different op

`4C E1` (spawner `FUN_8003C764` → handler `FUN_801DA7F0`, dispatcher case at `0x801E30B8` /
`C8`) draws one centered line: `X = (320 − width)/2`, `Y = 180`, a 120-frame timer, killing its
predecessor (in `FUN_801DA7F0`'s own first lines), and ending early when the player-engaged flag
`_DAT_8007C364 +0x10 & 0x80000` re-raises after the spawning engagement drops. Port:
`legaia_engine_dialog::text_balloon`. It is **not** the crawl.

#### The "It was the Seru." caption is an image

The caption between `opdeene`'s two crawls - a centered line over the villager-tableau shot - is
neither a balloon nor any live-rendered font string. It is a baked **112×32 4bpp TIM** (two CLUT
palettes - the fade steps) in the `opdeene` geometry pack **PROT entry 0749** at LZS-decoded
offset `0x01EC30`, VRAM `fb=(384,0)`, among that pack's scene textures
(`tim-scan extracted/PROT/0749_opdeene.BIN`). The scene renderer draws it as a screen-space
textured quad.

**Who draws it.** Two move-VM stager parts, records 21 and 22 of `opdeene`'s stager bundle,
spawned as children (`25 15`, `25 16`) of record 20, itself a child (`25 14`) of record 4, which
the opening timeline `P2[18]` installs at `+0x65D` (`34 30 03`). Both programs open
`07 (0, 0, 792)` / `(1, 1, 792)`, `15 0400` (camera-locked, [renderer](renderer.md#camera-relative-nodes-fun_8001cf50)),
`23` (the draw-kind-4 sprite arm: the 112x32 rect at tpage `6`, CLUT `0x40` = `(0, 1)`), then
`0C` with colour word `0xC9..` / `0xCA..` - ABR `1` for the face, ABR `2` for the shadow one
pixel down-right - and level `0xFFF` (fully cued to black), and `0D FFBC` ramps the level to `0`:
the fade-in. The `new_game_cutscene_intro_a` capture holds both nodes on the actor lists
(`+0x56 = 4`, `+0x9E = 0x4000`, `+0x52 = 0x400`) and their two `GT4` packets in the ordering
table, shadow first. The engine spawns and draws the same two parts
([`effect_sprite_arm`](../../crates/engine-effects/src/effect_sprite_arm.rs)); the image-blit
overlay below predates that and still draws its own fade on a beat of its own, about 160 frames
ahead of the parts.

Evidence (cold-boot probes in `scripts/pcsx-redux/`):

- **Text-path census** (`autorun_text_census.lua`): over the whole `opdeene` leg the only text
  renderers that fire are the crawl roller `FUN_80037174` and the MES glyph renderer
  `FUN_80036888`, rendering only the 22 ASCII crawl pages (resident at `0x80109D89` /
  `0x8010A581`). The balloon spawner `FUN_8003C764`, text-actor register `FUN_8003541C`,
  single-line `FUN_8003CC98` and dialog-glyph emitter `FUN_8003C1F8` fire zero times.
- **Blit census** (`autorun_seru_blit_probe.lua`): the image-blit `FUN_8002BDC4` and icon drawer
  `FUN_8002C488` also fire zero times, and no MES rendering happens during the caption window.
- A full-RAM dump during display finds the string in no encoding (ASCII, 2-byte-glyph or
  interleaved) - the pixels live only in VRAM.

**Port.** On entering `opdeene`,
[`cutscene_caption::decode_opdeene_caption`](../../crates/engine-scene/src/cutscene_caption.rs)
locates the TIM in PROT 0749's LZS sections and decodes it to RGBA (its background palette entry
is `0x0000`, so `psx_tim::decode_rgba8` gives it alpha 0), stored on
`World::cutscene.caption`. [`World::tick`](../../crates/engine-core/src/world/frame_tick/mode_tick.rs)
fades `caption_alpha` in after the first crawl block scrolls out
(`World::cutscene.narration_seq == 1` and narration inactive) and back out after a ~2 s hold
(`CAPTION_HOLD_FRAMES`) or when the second crawl opens, whichever comes first. The host uploads
the image once as a sprite atlas and emits one centered, alpha-tinted `SpriteDraw`. Disc-gated
oracle: `crates/engine-scene-host/tests/opdeene_caption_playback.rs`.

### Timeline execution model (Ghidra-traced)

The timeline runs on the **same field/event VM** (`FUN_801DE840`) as every other field script.
The pieces:

- **Record header.** Partition-2 records are **named records**, not the partition-1
  `[u8 N][N*2 locals][4-byte header]` shape. Layout:
  `[u8 name_len][name_len*2 SJIS name][u8 C0][C0 bytes][u8 C1][C1*u16][u8 C2][C2*u16]<script>`.
  The name length is in characters; C1 / C2 are the story-flag gates
  [above](#record-spawn-mechanisms-live-probe-pinned) (block 0 is skipped). The script entry
  offset is `1 + name_len*2 + (1+C0) + (1+C1*2) + (1+C2*2)`. For `opdeene`'s record 18
  (`name_len=6` "Opening", all blocks empty) that is `0x10` - the `0x34` EFFECT op (an instant
  colour reset to neutral) that opens the prologue, followed by `GFLAG_SET 26` at `+0x17`.
  Decoder:
  [`man_field_scripts::partition_record_span`](../../crates/engine-field/src/man_field_scripts.rs).
- **Dispatch.** `FUN_8003BDE0` resolves a partition record by index, walks the header, and
  **spawns a VM context** (`ctx[+0x90]` = record base, `ctx[+0x9e]` = entry PC,
  `ctx[+0x10] |= 0x100` "run me"); the per-frame runner `FUN_80039B7C` then loops `FUN_801DE840`
  on it until a yield.
- **Cross-context target `0xF8`.** Nearly every op in the timeline carries the extended-target
  byte `0xF8` (`A3 F8 …` = MoveTo, `CC F8 …` = MenuCtrl). `FUN_8003C83C(0xF8)` resolves to
  `_DAT_8007C364` - the **player / camera-anchor actor** - so the timeline drives the
  camera/lead actor.

#### Camera Configure (op `0x45`)

The CONFIGURE sub-path (`op0 & 0xC0 == 0`) reads a big-endian 10-bit field mask
`(op0<<8)|op1`; bit `(9−i)` selects param `i`, each a signed-16 LE word written into the camera
staging struct at `0x801C6EA8 + 0x02 + i*4`, followed by the commit
`FUN_801DE084(struct, apply, curve)`. The commit (`overlay_cutscene_dialogue_801de084.txt`) maps
every param to a camera global:

| param | struct off | global | role |
|---|---|---|---|
| 0 | `+0x02` | `_DAT_8007b790` | **pitch** |
| 1 | `+0x06` | `_DAT_8007b792` | **yaw** (heading) |
| 2 | `+0x0a` | `_DAT_8007b794` | **roll** - see [Camera roll](#camera-roll-slot-2) |
| 3 / 4 / 5 | `+0x0e/12/16` | `_DAT_800840b8/bc/c0` | **eye-space translation trio** (post-rotation `(dx, dy, depth)`; the analog of the battle camera's `(0, 1280, 7680)` - slot 5 is the eye-back depth) |
| 6 / 7 / 8 | `+0x1a/1e/22` | `_DAT_80089118/1c/20` | **camera focus**, stored negated on X and Z |
| 9 | `+0x26` | `_DAT_8007b6f4` | **GTE H** projection register (focal length / zoom) via `func_0x8003d254` = `setCopControlWord(2, …)` |

Param 0 is the camera pitch, not a "rot/zoom" word; the zoom is H.

**Focus.** Three independent consumers store the *negated* world focus in the focus globals: the
follow-cam `FUN_801DBE9C` sets `_DAT_80089118 = -(anchor+0x14)` /
`_DAT_80089120 = -(anchor+0x18)`; the culling test `FUN_80021DF4` reads `-_DAT_80089118` as the world focus X;
the smooth-scroll in `overlay_0896_801ca998` targets `tile*-0x80 - _DAT_80089118`. So the world
focus is `(-param6, param7, -param8)` (Y is stored un-negated, per the camera-param builder
`FUN_801DAB90`). The Configure arm snapshots the live globals into the staging block
(`FUN_801DDFE4` -> `FUN_801DE004`, the low halfword of each) and overwrites **only the slots its
mask sets**, so an absent slot keeps the prior value. The commit `FUN_801DE084` then clears the
block's focus Y and the focus-Y global (`sh zero,0x1e(s0)` in the `apply` branch's delay slot,
`sw zero` to `0x8008911C`) before it copies the block, on the snap leg and the glide leg alike: a
staged slot 7 never reaches the camera. No beat the [field-op census](../tooling/field-op-census.md)
decodes cleanly stages one; the few `45 00` decodes that do all follow a decode failure in an
event-script carrier. `opdeene`'s opening beats supply focus X/Z (slots 6/8) and pan horizontally. Port: `RetailCamGlobals::stage` / `commit_staged`, held to both routines by the
retail-exec differential.

**The full transform** is `screen = H · (R·(v − focus) + tr_eye) / Ze`. The view builder
`FUN_800172c0` assembles it:

1. build `R = Rx(pitch) * Ry(yaw) * Rz(roll)` from the angle globals `0x8007B790` via the Euler
   kernel `FUN_80026988`, inline from the sin LUT at `0x80070A2C` (each angle masked to 12 bits,
   `4096 = 360°`);
2. left-multiply the constant base matrix `DAT_8007BF10` (a uniform `24576·I` = **6x world
   scale**);
3. copy the eye-space translation trio `_DAT_800840B8/BC/C0` into the view struct's `.t`;
4. MVMVA the negated focus through `R` and add `.t`, giving the uploaded GTE translation
   `TR = R·(−focus) + tr_eye`.

So the eye sits *behind* the focus by `tr_eye` (in the 6x-scaled space), and the eye-back depth
is `tr_eye.z` (slot 5). See
[`renderer.md`](renderer.md#the-field-view-matrix-where-tr-comes-from). `FUN_8001CF50`, which
calls `RotMatrixX` / `RotMatrixY` / `RotMatrixZ` (`0x800461A4` / `0x8004629C` / `0x8004638C`)
over the same globals, is the per-node camera-relative variant, reached only for a node whose
`+0x52` carries a bit of `0x780`
([`renderer.md`](renderer.md#camera-relative-nodes-fun_8001cf50)).

**Snap or glide.** The field VM calls `FUN_801DE084(0x801C6EA8, apply, op0 >> 2 & 0xF)`, reading
`apply` as the u16 at operand `+2` (`overlay_0897_801de840.txt`, case `0x45` sub-`0x00`):

- **`apply == 0` - snap.** The ten params go straight into the camera globals and every live
  mover actor is marked dead, cancelling a glide in flight.
- **`apply != 0` - glide.** It tail-calls `FUN_801DD310`, which finds (or allocates) the **one**
  camera-mover actor - the node in list `_DAT_8007C34C` whose tick fn is `FUN_801DC0BC` - and
  hands it a 40-byte block of ten `(start, end)` u16 pairs. `start` comes from the live globals,
  `end` from the staging struct. It then sets `actor[+0x9C] = 0` (progress),
  `actor[+0x9E] = apply` (duration) and `actor[+0x50] = curve`.

**APPLY and the zone arms write in the op.** `45 C0 00 00` (`FUN_801DAB90`, `FUN_801DAA50`,
`FUN_801DE084`) composes the follow shot for the player's position and the region box
`0x1F800384..87` as they stand at that op, and is spent there; a shot staged behind it in the same
slice holds. The snap arms `4C 39` and `4C 3E` (`FUN_801DB8EC`) are the same. `garmel`'s teleporters
move the player across the map, apply, and glide on in one record.

**A record can hand the camera back while it holds the player.** Scratchpad bit `0x10000` (`2E 10`,
cleared by `2F 10`) makes an engaged player's tick pin the focus on him and run the follow ease
(`0x801D1704..0x801D1740`). `conc2` `P2[13]` raises it around a walk, and the camera walks with the
party.

Two structural consequences:

- The mover is a **separate actor**, dispatched by the per-frame actor-list walk `FUN_8002519C`.
  The record that staged the beat does **not** block on it, and a record whose `WaitFrames` run
  out first moves on while the camera keeps travelling. A long `apply` is a *dolly velocity*,
  not a promise of arrival: `opurud` stages an `apply 2300` eye glide whose next beat lands
  about a quarter of the way through.
- A beat landing **mid-tween** re-seeds every axis' `start` from the current interpolated
  globals and resets the shared progress to `0`. There is one progress counter, one duration and
  one curve for all ten axes.
- The tick stores **nine** of them: it has no block for the focus Y pair (`+0x1C` / `+0x1E`), so
  `0x8008911C` holds through a glide (`0x801DCC88..0x801DD044` step from the focus X block to the
  focus Z one). Its tail re-rolls the shake jitter about the mover's own pose, `FUN_801D9D30`'s
  arithmetic inline (`0x801DD264..0x801DD2F8`). The arming routine `FUN_801DD310` copies the live
  globals' low halves into the block and stores the duration as a halfword the tick reads signed.
  Port: `CameraMover::store_frame` and `arm`, held to both routines by the retail-exec
  differential.

**Per-frame law** (`FUN_801DC0BC`, body `0x801DC104..0x801DD220`):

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

The double truncating divisions are load-bearing - `(k*t/d)*t/d` is not `k*t*t/(d*d)` in integer
arithmetic. Every axis uses the **same** curve, the three angles included; the angles are lerped
as plain integers over their raw 12-bit values, with no shortest-arc handling. Not a per-axis
split (the mover re-reads the same `actor[+0x50]` once per axis), and mode 4 is the two-half
integer curve, not smoothstep. `FUN_801DB510` is not the mover: it is the **follow / scroll**
camera (a `srav` lerp toward `_DAT_801F2798`-table targets), a different mode of the same
globals.

**Port and validation.**
[`legaia_engine_camera::camera_mover`](../../crates/engine-camera/src/camera_mover.rs) is the
integer law verbatim, and both hosts draw a scripted shot from the globals it writes
([`frame_step::scripted_view`](../../crates/engine-field/src/frame_step.rs)).

- Against a live headless capture of the retail mover, 2471 of 2480 sampled
  `(axis, start, end, t, d, curve) -> global` tuples reproduce exactly; the rest resolve under a
  1-6 display-frame read skew, except the two frames on which a new beat re-armed the block
  mid-read.
- The env-gated oracle
  [`camera_mover_recomp_oracle`](../../crates/engine-camera/tests/camera_mover_recomp_oracle.rs)
  (`LEGAIA_RECOMP_TRACE_DIR`; see [recomp differential](../tooling/recomp-differential.md))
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
  `(792·260/17145 + 160, 792·1293/17145 + 120) = (172, 180)`, matching the party position in
  that frame. The captured RAM is the tween between two op-`0x45` keyframes (`opdeene` beat 0
  `tr_eye = (−740, 512, 16384)`, focus `(10816, ?, 12224)`; a later beat
  `tr_eye = (118, 2241, 20795)`, focus `(5824, ?, 1984)`).

Do not recover `R` from a save state's GTE rotation matrix: it is the last-rendered object's
composed transform (row norms ≈ 6.0, the base-matrix world scale). Recover it from the angle
globals.

#### The smooth camera (enhancement)

Because the mover steps once a game frame, a glide moves a whole frame step at a time and
stands still on the vsyncs between: `izumi`'s arrival glide (`apply 120`, linear) runs at step
`4` and draws 15 poses a second, each four vsyncs apart. The port's default draws the vsyncs
between (`WorldToggles::smooth_camera`, off under `pin_retail` / `--retail`):

- Each draw falls `phase` of the way through its game frame (`FrameClock::frame_vsync` over the
  frame's wait), and the camera it draws is the stored pose plus `phase` of the move to the pose
  the next frame will store - the mover advanced by the next frame's credit
  (`Camera::led_delta`). That pose is fixed in advance unless a beat re-arms the mover, and a
  beat that does re-arms from the stored pose, so the draw never feeds back.
- The stored poses are retail's integers; the draws between land on fractions of a unit, so a
  slow pan whose yaw moves a unit or two a frame does not stutter on the integer grid. Angles
  move on the mover's own linear 12-bit line, with no short arc, as retail's glide sweeps.
- A cut is a snap (`apply == 0`) or a scene change, and neither leaves a mover in flight, so the
  frame after it draws the snapped pose. A battle never leads: its camera has no fixed next pose, so its
  draw runs a battle frame behind instead ([the smooth battle camera](battle-stage-camera/camera-shake-smooth.md#the-smooth-battle-camera-enhancement)).
- It is presentation-only. Both hosts lead only their draw-side camera resolve
  (`HostView::presented`, `scripted_view_led`); the camera globals, every simulation read of the
  view (the fog pool's shot and depth view among them) and the vsync a game frame opens on keep
  the stored pose. Under `pin_retail` the lead is always zero and the frame is the stored pose,
  bit for bit.

The follow arm draws a script's glide from the globals even before the zone camera has
composed: retail's view builder `FUN_800172C0` reads the globals every frame, so a shot staged
while the scene's arrival actor still counts down for an engaged player (`izumi`'s opening) is
on screen from its first frame (`ZoneFollow::script_view`).

**Stepped moves.** A glide is the one camera move with a known next pose. The follow ease
`FUN_801DB510` steps the globals once a game pass toward the composed shot, and a record that
re-applies or re-stages its shot every frame (op `0x45` APPLY, or an `apply == 0` Configure in a
loop) and the camera-register ramps feeding the composer do the same, so each lands a whole step
on one vsync and holds on the vsyncs after it: a `town01` walk's follow pan holds on half its
vsyncs. The smooth camera draws such a move behind instead (`Camera::observe_present`, the
`lag` of `DrawLead`): from where the draw stood to the new stored pose, over the frame step after
the move landed, as the battle draw does. A new move picks up the share of the last one not yet
shown, so the drawn pose never jumps.

- The focus a free-roam follow camera pins onto the player every vsync (`0x801DB820`) stays live:
  under the smooth walk the figure moves every vsync, and a lagged focus would shake it on screen.
  A mode-5 fixed shot's focus ease and a script's focus are stepped moves.
- The shake jitter pair and focus Y stay live; a move a glide in flight made is the lead's.
- A cut draws at once: a scene entry or a battle's return to the field, the follow camera's snap
  (`FUN_801DB8EC`), or any step past `480` angle units, `1800` eye-space units of the eye trio,
  `480` units of focus or `256` of `H` (the battle draw's cut rules,
  [`present.rs`](../../crates/engine-field/src/camera/present.rs)).
- Presentation-only, as the lead is: nothing the simulation reads takes it, and the
  `smooth_follow_camera_disc` walk holds the stored globals, the player and the `rand()` stream
  identical vsync for vsync with the smooth camera on and off.

**Fog sheets.** The fog pool walks once a game pass and projects its sheets through the pass's
camera ([field ambient FX](field-ambient-fx.md)), while the frame draws the scene through the
camera of its vsync. Under the smooth camera and the smooth walk the two part between passes and
the sheets stood on the screen while the scene slid under them, by up to `7` px on a `vell` walk.
Each sheet keeps the inputs its half was emitted from (`FogQuad::source`), and under the smooth
camera a draw through a moved camera projects it again through that camera
(`World::fog_reprojection`, `FogQuad::reproject`, the same `FUN_8003F86C` port). Through the
pass's own camera the sheets are the pass's, bit for bit.

**The `izumi` arrival.** The port's `izumi` entry stages the glide above (`apply 120`, curve `1`,
from pitch `275`, yaw `-120` and eye `(675, 1474, 14790)` to `155`, `-40`, `(275, 934, 7110)`)
and runs it at step `4`. No retail state holds a first visit yet. A film of the revisit
([`autorun_camera_glide_film.lua`](../../scripts/pcsx-redux/autorun_camera_glide_film.lua) on
`izumi_arrival_revisit`, 240 vsyncs) finds no mover live, step `2`, and the camera standing on
pitch `334`, yaw `0`, eye `(-111, 567, 14296)`, `H` `768` throughout - the pose the engine seeded
from that state also holds - so the glide's start, end and per-frame poses on a first visit stay
unmeasured.

#### What a build census actually measures

`FUN_800172c0` is **not** a once-per-frame builder. It has seventeen `jal` sites - four in
`SCUS_942.54`, eleven in slot-A overlay images, two in the slot-B image PROT 0901. `0x801D0F90`
(A) and `0x801D1854` (B) in the field overlay 0897 plus `0x80016670` (C) in SCUS are the three a
field frame usually runs. (A probe that reports `0x801D0F98` / `0x801D185C` / `0x80016678` is
printing `ra`, the `jal` address plus eight.) A capture that taps the builder's entry, the `TR`
it leaves and the OT link helper `FUN_8003D2C4`
([`autorun_view_build_attribution.lua`](../../scripts/pcsx-redux/autorun_view_build_attribution.lua),
`capture`) attributes prims to whichever build's matrix was live:

- **The count is per field frame, not per vsync, and site A is optional.** Over a
  world-map-to-town entry, 749 of 1800 vsyncs carried any build; 389 ran `A -> B -> C` and 313
  ran only `B -> C`. A static town scene split 504 / 396. The order, when a site runs, is fixed.
- **The scene draws under A and B; C frames no geometry.** The link helper's `$a1` is the prim,
  and a linked PsyQ prim's GPU command code is the byte at `a1 + 7`, so links split into
  polygons (`0x20..0x3F`, the scene) and rects / sprites (`0x60..0x7F`, the UI layer). Over
  three runs (two static towns and a `map01` -> `town0c` crossing) 4289 polygons were linked:
  3861 (90%) with A's matrix live, 428 with B's, **zero** after C. C's whole share is attribute
  packets and 2D rects (14 of 31046 links in the town-entry run; 16810 followed A, 3562 B, and
  10472 landed before the vsync's first build, inheriting the previous one's matrix).
- **A divergence between builds is rare and lands on C.** Across the 749 build-carrying vsyncs,
  exactly one had two builds read different camera words - B against C, the build the frame does
  not draw under.
- **The two slot-B sites are a bracket, not a camera.** The capture recorded builds returning to
  `0x801F7428` and `0x801F761C` (sites `0x801F7420` / `0x801F7614`), always last and always
  together (47 of each). The image is **PROT 0901**, the world-map render module, resident on
  the `map01` run. Both sites are in `FUN_801F73E4` (608 bytes, `0x801F73E4..0x801F7644`): it
  saves the yaw word `_DAT_8007B792`, **zeroes it in the first `jal`'s delay slot** and
  rebuilds; draws the overworld sky band - up to five clipped `SPRT`s and a draw-mode packet,
  linked through `FUN_8003D2C4` off the scratchpad prim cursor `0x1F8003A0`, colour chosen by
  story flag `0x14C` through `FUN_8003CE64`; then restores the yaw and rebuilds again. No
  polygon follows either slot-B build.

Two cautions from the same runs: the TMD renderer `FUN_8002735C` was entered **zero** times, so
a town's polygons on these frames come from the per-prim path, not the mesh path; and links
that land before a vsync's first build are bucketed apart and are 2D in every run but one.

#### Camera roll (slot 2)

Retail authors camera roll, and the engine composes it. Slot `2` is the third angle
`FUN_80026988` reads when `FUN_800172C0` builds the camera matrix - the third factor of
`Rx * Ry * Rz`. (The per-node variant `FUN_8001CF50` hands the same global to `RotMatrixZ` at
`0x8004638C` unless the node's `+0x52` bit `0x200` is set, `0x8001CFD0..0x8001CFE8`.) Nothing in
the field-camera build path zeroes it: `FUN_801DAB90`, `FUN_801DB8EC` and `FUN_801DBE9C` never
touch `_DAT_8007B794`, and the only write that clears it is the scene-entry reset
`FUN_80025C24`. On the world map the same global is the top-view **azimuth** - the same Z
rotation seen from a top-down camera ([`world-map.md`](world-map.md)).

Eight scenes stage a non-zero roll, from a `10`-unit (0.9 deg) lean to `-660` (-58 deg):
`edstati3` (an ending cutscene), `station3`, `map03`, `nilboa`, `taiku`, `korout`, and the two
Ra-Seru scenes `juui1` / `juui2`, which carry the two steepest tilts. Each such beat
carries the full nine-slot mask and holds the same tilt across the beats of its shot. Per-scene
values are on
[`re-settled-threads.md`](../reference/re-settled-threads/rendering-camera.md#does-any-retail-shot-author-a-non-zero-camera-roll);
the executing oracle is `crates/engine-core/tests/thread_camera_roll_execution.rs`.

Engine side: `Camera::roll`, the shared op-`0x45` decode `camera_view::cutscene_view`, the
shared projection `psx_camera::psx_camera_vp` (rotation `Rx * Ry * Rz`), and the mover's third
axis, so a roll glides on the beat's own curve. Both
hosts frame the shot from that one decode and that one matrix.

### Record pacing - the 60 Hz sub-clock

Retail paces cutscene records in **display frames**, and the two clocks that matter both count
them through the same factor:

- Op-`0x4A` `WAIT_FRAMES` accumulates `DAT_1F800393` into `ctx[+0x54]` per visit and returns to
  the caller while the sum is below the operand (`overlay_0897_801de840.txt`, case `0x4A`).
- The camera mover accumulates the same `DAT_1F800393` into its progress (`FUN_801DC0BC`).

`DAT_1F800393` is the adaptive frame-skip factor - the number of display frames one logic tick
spans (it reads `2`-`3` through the opening chain). A logic tick that runs once per `dt` display
frames and credits `dt` per visit banks one unit per display frame on average, so **every
authored duration is a duration in 60 Hz frames**, to within one game frame.

That last game frame is measurable. The op credits the frame that *reaches* it as well, and
passes on the first visit whose sum is at or past the operand (`0x801E09CC..0x801E0A00`:
`ctx[+0x54] += DAT_1F800393`, compare, clear on the pass), so a wait of `N` at step `s` holds its
record for `s * (ceil(N / s) - 1)` vsyncs:

| Step | Scene and record | Operand → vsyncs held |
|---|---|---|
| `2` | `opstati` `P2[0]`, `opurud` `P2[9]` | `6` → `4`, `30` → `28`, `32` → `30`, `45` → `44`, `80` → `78`, `90` → `88` |
| `3` | `opdeene` `P2[18]`, `opstati` `P2[0]` | `5` → `3`, `8` → `6`, `10` → `9`, `30` → `27`, `40` → `39`, `45` → `42` |
| `4` | `opurud` `P2[9]` | `5` → `4`, `15` → `12`, `45` → `44`, `50` → `48`, `75` → `72`, `90` → `88`, `430` → `428` |

Every row is read off a per-vsync capture of the zero-input opening chain
(`scripts/pcsx-redux/autorun_opdeene_pacing.lua` from the New Game state): all 59 waits the chain
holds at one step from end to end fit the formula, at every residue of the operand the chain
offers. The step is the adaptive one, not the floor - `opdeene` runs at `3` because its prescript
stager raises the floor, while `opstati` and `opurud` sit on a floor of `2` and step by `2`, `3` or
`4` as their frames cost. A wait the step changes under still fits the per-visit rule (each visit
adds that frame's step). No field scene steps by `1`: that floor belongs to the name entry, the
menus and the battle.

One engine tick is one vsync, and the record contexts are stepped on every one
([`World::step_spawned_record_contexts`](../../crates/engine-core/src/world/narration.rs)), so the
field VM's frame delta is the game frame's length on the vsyncs that are game frames and zero
between them (`FrameClock::script_frame_delta`, keyed on the actor pool's game-tick clock). The
wait sum then moves exactly as retail's does, and a record that reaches a wait between two game
frames falls onto the frame grid at its first credit. Crediting one unit per vsync instead holds
a wait for `N - 1` ticks - up to two vsyncs long per wait at step `3`, which over the opening
record's waits put it some thirty vsyncs behind retail by its last vignette. The narration roller
counts the same display frames, and `World::clock.display_frames` counts elapsed display frames
for consumers that advance in retail-frame time - the camera glide diffs it rather than counting
ticks.

A voice line breaks the "duration in 60 Hz frames" rule. The field's CD-XA one-shot
`FUN_8003D53C` installs the same stop watch the battle's clips run
([battle-stage-camera](battle-stage-camera/frame-cost-cd.md#the-cd-stop-watch)): `FUN_8003D764` polls the
head from the CD interrupt, back to back, until it passes the clip's end sector, so the frame's
work runs in what the polls leave of the CPU and the frame outlasts the step it credits. On
PCSX-Redux the polls take about two thirds of it. `garmel` `P2[12]` (Zeto's appearance, from
`chapter2_garmel_pre_zeto`, on the recompiler and the interpreter alike) runs at step `2` and
two vsyncs a frame up to the line at `+0x43F`, then at step `4` and six to seven vsyncs a frame,
its ring entries at the clamp (`700`), until the drive word `0x8007BC20` clears `554` vsyncs
after the start; its `270`-frame wait at `+0x544` takes `393` vsyncs. Before the line and in
the opening chain, which has no voice, the waits fit the rule above. On a console the polls take
about `.065` of the CPU, so the same beat would run near its frame count.

The engine prices a field frame under a clip's read at its work over the polls' share
(`World::field_xa_polled_cost`), behind `WorldToggles::field_frame_span_law`, on the machine
`WorldToggles::field_cd_timing` names. Play runs a console's (`PLAY_FIELD_CD_TIMING`,
`console_poll_cost`): `garmel` `P2[12]`'s wait takes `268` vsyncs and the beat from the seek to
the `36 FF FF` after the wait `566`. The harnesses, films and comparison children run
PCSX-Redux's, the recordings' (`field_xa_loaded_frame_cost`, below, with the drive word held
for the read tail; `LEGAIA_FIELD_CD_TIMING=pcsx-redux` in play). A harness standing the engine on a state
saved under a line seats the drive's remaining read from the stop watch's sectors
(`RetailObs::xa_drive_left`).

The field's polls take a share of every vsync, not of the frame's work.
[`autorun_field_cd_trace.lua`](../../scripts/pcsx-redux/autorun_field_cd_trace.lua) records
each frame's CD interrupt time (breakpoint core), and
[`field-cd-frames.py`](../../scripts/ci/field-cd-frames.py) prices the frame's work apart from it.
Inside the frame's CPU window every trace gives the same share, `168` to `170` hblanks of CD time a
vsync of CPU time: `garmel` `P2[12]`'s line (Zeto's appearance, 90 frames), record 14's (Zeto's
defeat, `garmel_zeto_defeat_pre_line`, 171 vsyncs before its first line, Cross every 20 vsyncs; 66
frames), `rugi` `P2[72]`'s flight in (`juui1_vortex_exit_flash`, Cross every 8; 67 frames) and
`retock`'s inn stay (34 frames). So the work runs in the `94` hblanks a vsync leaves it, and the
CPU time is that stretch and nothing more: `2.77`, `2.77`, `2.80` and `2.82` times the frame's own
work (means `531`, `497`, `820` and `301` hblanks). The script once subtracted every CD interrupt up
to the next frame's `VSync(n)` return, the vsync of polls a loaded frame waits out after its
CPU-done included; that read the work short (`443`, `410`, `737`, `181`), left a remainder of about
a vsync on the Zeto and rugi frames (`258`, `251`, `280`) and read the inn's share as `210`.
What the remainder stood for is that a loaded frame works more than its unloaded neighbours
(each extra vsync's vblank among it): the inn's `301` against `278`, Zeto's lines `40` to `80`
over the unloaded frames after them. The engine prices a voiced field frame at `work * 263 / 96 + 263`
(`FIELD_XA_CD_HBLANKS_PER_VSYNC`, `FIELD_XA_CD_FRAME_HBLANKS`, `field_xa_loaded_frame_cost`) on
its unloaded work estimate, the `+ 263` standing for that extra work at Zeto's size. Filmed on both sides
(`LEGAIA_RC_WALK_COST=1`), counting the frames past `4` vsyncs:

| Beat | Retail | Engine |
|---|---|---|
| `garmel` `P2[12]`, Zeto's appearance | 90, mean `6.16` vsyncs | 90, `6.16` |
| record 14, Zeto's defeat | 65, mean `5.82` | 66, `5.85` |

The law holds no floor. The battle's loaded-frame floor (`XA_STREAM_FRAME_COST`, `1063`) is a
battle measurement, and a light field frame under a clip costs less: `retock`'s inn stay (the
rest cue's clip over `276`-hblank frames) runs every loaded frame `4` vsyncs on retail (the ring's
clamped `700`, so past `0x2D0` and under `1052`), which `work * 263 / 96 + 263` prices at `1019`;
held at the floor the engine ran them `5` vsyncs each (`inn_stay`'s attach and first chord one
vsync nearer retail without it).

The frame that starts the line is a loaded frame too. The one-shot `FUN_8003D53C` runs from
the record's op `0x36` inside the frame and issues its seek and read commands there, and the
clip's polls take the rest of it: the Zeto's-defeat trace reads the one-shot at vsync `166`, that
frame's CPU time `1109` hblanks against `347..361` for the frames before it and `1122..1167`
for the frames after, and the frame runs `5` vsyncs at step `2`. The pacer stores that time in
its ring, so the next frame already runs at step `4`. The engine prices a field frame as it
opens, before its scripts, so a line the frame's own scripts start stretches the frame after
the fact and replaces its ring sample (`World::stretch_frame_for_xa_start`,
`FrameStepTelemetry::revise_last`). Priced unloaded, that frame stays two vsyncs long and the
step stays `2`, and every loaded frame of the line runs on another grid than retail's: filmed
camera rows off retail read `204` with the stretch against `531` without it over Zeto's defeat (`700` vsyncs), `38` against `281`
over the shorter defeat film and `48` against `112` over the approach.

<a id="a-one-shot-off-a-parked-head-seeks-first"></a>
That holds for a head a seek-ahead parked on the clip's file (`garmel`'s lines run `36` with
selector `0` first). Any other one-shot seeks before it reads: the starter hands the sequencer
`FUN_8003D764` a `CdlSetloc`, whose completion issues `CdlSeekL` (`li a0,0x15` at `0x8003D7DC`),
and only the seek's completion sends the commands up to `CdlReadS` and the polls. `retock`'s inn
stay is one. Its breakpoint trace (`autorun_field_cd_trace.lua` from `retock_inn_stay_prompt`,
`captures/film-retail/_w79-s2/inn_stay_cd`) issues the `CdlSeekL` `22` hblanks into the one-shot's
frame and the next command `1811532` cycles later, PCSX-Redux's four sector times
(`FIELD_XA_SEEK_SETTLE_VSYNCS`); the one-shot's frame and the one after it cost
`285` and `276` hblanks and run two vsyncs each, and the polls load every frame from the third
(`836..890` hblanks, four vsyncs). The port seeks first the same way (`World::push_field_xa_cue`,
`FIELD_XA_ONESHOT_SEEK_HBLANKS`, `AudioState::field_xa_seek_left`): a frame prices its work before
the seek's completion unloaded and the rest loaded, and the drive word holds through the seek.
It had stretched the inn's one-shot frame to five vsyncs and ended the drive word's hold before
the read's end, so on the `inn_stay` film the score came back five and six vsyncs early; with the
seek in, the attach and the first chord read one and two vsyncs early and the widest music offset
falls from `7` vsyncs to `3`. What is left is the loaded frames' price: the law reads `1019`
hblanks for the inn's `276`-hblank work where the trace's frames cost `851` (`888..890` while
the score's fade runs), its fixed `+ 263` pricing an extra loaded work the inn's light frames
do not carry (`22` hblanks, `62` priced), so with the fade's vblank charge on top the port's first three loaded
frames run five vsyncs where retail's run four, and the music stop lands three vsyncs late.
Grade `disassembly` + `capture`.

A vblank for each vsync the polls add does not replace that `+ 263`. Priced as the work plus
PCSX-Redux's `11.6`-hblank vblank interrupt (`VBLANK_IRQ_CYCLES`) for each vsync past the
work's own span, at `263 / (263 - 169)`, the inn's loaded frames cost `837` and run four vsyncs
(`inn_stay`'s widest music offset `3` to `1`, `noaru_p2_31`'s camera rows off `1173` to `587`),
but Zeto's appearance runs five where retail's run six (`garmel_zeto`'s cue and music offsets
`0` and `3` to `24` and `30` vsyncs). The engine prices Zeto's frames as retail's unloaded
neighbours cost (`388..400` against `380..403` before the line), and retail's loaded frames work
`516` inside their window: four vblanks explain `46` of the `120` between them, and the other
`70` or so, which the inn's frames do not carry, is not traced.

The `120` is interrupt accounting, not work. Profiled pass by pass
([`autorun_field_frame_profile.lua`](../../scripts/pcsx-redux/autorun_field_frame_profile.lua):
the frame driver `FUN_80016444`'s inclusive cycles against every interrupt that lands inside it), a
loaded frame's own work, interrupts out, is what its passes cost unloaded, and the frame's time is
that work times one ratio: `3.316` over Zeto's appearance (33 frames, own work `390..490` rising as
his model draws, the actor render pass `FUN_8001D140` from `209` to `353`), `3.347` over the inn
(34 frames of `248`) and `3.369` over the flight into `rugi` (24 frames of `576..660`). The CD's
interrupts and the vblanks taken inside them leave the work `79` hblanks a vsync. The field-CD trace's
`516` counted the vblanks as work; no dialogue, typewriter or XA-driven pass grows in the loaded
frames. Priced as the frame's work less the interrupts its unloaded price carries, times
`263 / 79`, `rugi`'s flight holds clip `7` `712` vsyncs and starts the leg at `398`, retail's own
figures, and `inn_stay` reads `1` vsync; but Zeto's line still closes `30` vsyncs early, and `11`
with the priced work taken whole. Retail runs that line's first loaded frames five vsyncs and the
rest six or seven, and its frames straddle the six-vsync rung by a few hblanks, so the line's length
rides on a price error of about `5` per cent. Not landed.

<a id="a-loaded-frames-span"></a>
**A loaded frame's span.** Timed on Zeto's line
([`autorun_frame_span.lua`](../../scripts/pcsx-redux/autorun_frame_span.lua), Cross every 8
vsyncs, `1000` vsyncs), a frame spans `floor((offset + cpu) / 263) + 1` vsyncs, the step its floor:
`cpu` from the frame end's `VSync(n)` return to the CPU-done `VSync(1)`, and `offset` the return's
place in its vsync. That holds on 90 of the 92 loaded frames, the other two at the step's floor,
and on every unloaded one. The offset is the vblank's path: `11.6..12.6` hblanks on every unloaded
frame and on 70 loaded ones, where the vblank enters through the exception vector, and `5` on 22
loaded ones, where the dispatcher is already looping on a CD interrupt and takes it there
([the calc's place in the vblank](audio/pcm-cast-core.md#the-calcs-place-in-the-vblank)). No loaded frame
stands within `7.9` hblanks of a rung. So the span rule is not what Zeto's line misses: priced on
its own work (above), the engine's first loaded frames start within two vsyncs of retail's, but
from the line's second half retail's frames run `1407..1484` hblanks (own work about `425..447`)
where the engine prices `1253..1286` (about `380..390`), six vsyncs against five, and the line
ends `30` vsyncs early. The engine's unloaded price for the frames Zeto stands in, past his rise,
is that much short of retail's, which the law's old `+ 263` covered.

The rest of those rows were two defects in the record's timing and the frame's price. The
record fades flat `29`'s CLUT cells twice in a row, `CC 1D 61 .. 08 00` at `+0x2EC` and again at `+0x2FD`: the
extended form with a frame count raises `0x400` on its target and hands that context to the
emitter as its owner (`0x801E1B9C..0x801E1C58`), whose teardown clears it
(`FUN_801E4794`, `0x801E4B08..0x801E4B24`), so the second fade waits at the dispatcher's
prologue until the first has run its frames. Retail's record parks there three frames
(`+0x9E` reads `0x2FD` from vsync `167` to `182`); the port ran through it and every later op ran
two frames early, the swap of flats `29` and `30` and the morph arm with them (`World::spawn_held_clut_cell_fx`,
`ClutFadeHolder`). And the frame that arms flat `30`'s morph pays for it on its own draw
([engine](engine.md#the-field-frame-cost-model)). With both, the record's ops land on
retail's vsyncs and the line's `545` vsyncs run on retail's frame grid; camera rows off fall
from `193` to `122` and placements off from `20` to `0`, the other `garmel` defeat film from
`38` to `0`. The line's end is the read's. The stop watch polls until the head passes the
end sector and pauses the drive, and the stop `FUN_8003EE00` clears the drive word
(`0x8003EE2C`): the same trace with that store stamped reads the clear `381.3` vsyncs after
the one-shot, `18` past the clip's `0x16B`, as a battle module's line of that span reads
(`frame_clock::xa_read_tail_vsyncs`, which the field's drive word holds for; `garmel`
`P2[12]`'s `0x216` line keeps its `20`). The clear lands `3.4` vsyncs into the frame that
opens `378` vsyncs after the one-shot, and that frame runs `5` vsyncs where one loaded to its
end runs `6`: the polls load only the frame's first vsyncs and its work past them runs at full
speed (`frame_clock::xa_poll_tail_cost`, from `World::field_xa_polled_cost`). With both the
film's camera rows agree on all `699`.

The appearance's shortfall is the actor draw pass. A per-routine profile of the same line
([`autorun_field_frame_profile.lua`](../../scripts/pcsx-redux/autorun_field_frame_profile.lua),
Cross every 20 vsyncs as the trace ran) reads `FUN_8001D140`, called once a frame for each
of the five actor lists. Before the line the lists cost `30`, `49`, `0`, `111` and `31`
hblanks; through the line the second costs about `150` and the first empties, about `60`
over the frame's pre-line work, with the decoration pass at its pre-line `108`. (The
profile's interrupt split holds over the line's first `200` vsyncs and not past them; there
the calls are scaled by the decoration pass's own ratio.)

Two models leave the walk under the camera's dolly on both sides. The dolly carries the eye
past the party's two placements (flat `27` and `28`), whose view depth `+0x34` (the
`MVMVA` of the origin at `0x8001AE20`) falls under `0xA1` and then below zero, and the
kind-`1` arm drops them there (`slti v0,v0,0xa1` at `0x8001AE9C`; `+0x52 & 0x20` is clear):
the walk film's actor columns read `64` and `832` on the frame the first goes, `-2793` and
`-3560` from the end of the dolly to the cut. The engine's near reject drops the same two
(`npc_models` `3` to `1`), and so do both play hosts' NPC passes at retail's vantage
(`field_view_window::npc_near_rejected`, the kernel `World::field_npc_near_rejected` shares
with the cost model); the frames agree: rendered at four states through the
crossing in PSX mode and the clean rasteriser, the port shows the same heads leaving at the
same frames (`0.999..1.000` and `0.992..0.997`). The retail pass drops `37` hblanks there
(`retail-exec frame-cost`, `299` to `262`).

What the work model missed is Zeto's clip arm. His actor's `+0x42` is up while he rises out
of the teleport pad, so each of his six objects goes through `FUN_8001C204` and the TMD
renderer `FUN_8002735C` (`0x8001BC34..0x8001BD88`), `90356..121407` cycles a frame, where the
model had priced him through the dispatcher at about a third of that. Priced by its own units
([engine](engine.md#the-derived-field-frame-cost-model)), the engine's step-`4` frames over the
line cost a median `435` (retail `444`) and run `91` frames at `6.09` vsyncs (retail `90`,
`6.12`). Grade `capture` for the depths and the frames, `disassembly` for the arm.

The legs a record runs on an actor are on the same grid. The walk kernel `FUN_8003774C` spends
the frame step (`lbu s2,0x393` at `0x80037864`) once a game frame against a compass walk's or a
turn's budget, and an actor's tick `FUN_8003BC08` runs it after the script runner
(`0x8003BD34`, then `0x8003BD50`). The placements tick on the list behind the spawned records
(`_DAT_8007C354` after `_DAT_8007C34C`), so a walk or turn a record arms on one takes its first
step in the arming frame, and one that lands clears the actor's `0x400` after that frame's
script slice: the record's next op on the actor runs on the following game frame. The engine
steps every timeline leg - player and NPC compass walks, NPC turns and face-ats, the player's
turn and face-at parks - by `FrameClock::script_frame_delta`, nothing on the vsyncs between game
frames, and holds a landed actor until the next game frame
(`CutsceneTimeline::player_landed_hold` / `npc_landed_hold`). Stepped one unit a vsync instead,
a leg landed up to a frame early and the next op ran between two game frames, and the residue
added up over a chain of legs: `map01`'s credits record (`P2[40]`, five player walks and turns)
put Vahn about a dozen vsyncs ahead of its camera glide. The Door of Light arrival record
(`map01` `P2[9]`, captured at step `2`) runs `295` vsyncs against retail's `294`.

The clip cursors the end-latch spins wait on (`AC <id> 08` / `AD <id> 08`) are on the grid too.
The anim tick `FUN_800204F8` runs once a game frame and multiplies each clip's step by the frame
step before it adds it (`mult a0,v0` at `0x80020660` / `0x80020680`), so the engine advances
every placed-prop, NPC and cross-context cursor `step * DAT_1F800393` on a game frame and not at
all between (`PropAnim::tick_scaled`, `World::tick_actor_anims`), and a timeline's player spin
counts its clip's length down by the frame step.

Two more facts close the spins, both read off a per-vsync capture of `opdeene` `P2[18]`
(`scripts/pcsx-redux/autorun_opdeene_pacing.lua`, which records where the record and the
vignette actor stand in the walk order):

- **The actor ticks after the record.** The record's context is on the first list head
  (`_DAT_8007C34C`), flat 5 on the third (`_DAT_8007C354`), and `FUN_8002519C` walks the heads in
  order, so the clip latch `+0x62 & 0x100` lands after the record's slice and the record sees it
  on the next game frame: every spin ends on a game frame. The engine's record re-tests an NPC
  end latch only on game frames.
- **A new clip takes two steps on the poke's frame.** Flat 5's cursor reads `48`, `24` and
  `224 - 48` (reversed) on the first frame after `A2 05 08`, `A2 05 09` and `A2 05 08`, two
  scaled steps each, and one a frame from there. `World::bind_npc_scene_clip` ticks the new
  cursor once at the frame step ahead of the frame's own tick and writes the control word it
  left (a consumed restart request `0x200`) back over the actor's `+0x62`. Where the second step
  comes from inside the poke (`FUN_80024E08` into `FUN_80020F88`) is not traced.

With both the three spins hold `27` / `57` / `27` vsyncs as in retail (stepped a vsync at a time
they held `30` / `60` / `29`), and the record runs from its second opening wait to its dolly wait
in `1515` vsyncs and to its scene change in `3828`, both retail's counts.

The legs a talk runs on its placements and the player (`InlineDialogue::player_walk` /
`player_turn`, the free-standing face-at, turn and compass-walk legs) and the walk-to-tile legs
(`C7 <id> ..`, `World::tick_field_npc_motions`) keep the same grid. A parked record - a player
walk-to-tile, turn or face-at - resumes on the game frame after the one its leg lands on
(`CutsceneTimeline::park_landed`): the kernel takes the leg's first step in the arming frame
and its landing after that frame's script slice. A talk holds the same way: a placement a talk
arms a leg on sits at the tail of its actor list behind the talk (`town0c` flat 59 in
`rim_elm_queen_bee_battle`, `dolk2`'s face-at targets in `dolk2_market_noa`), so the next op
the talk aims at it waits for the game frame after the landing (`FieldNpcState::landed_ticks`,
`talk_player_landed` for the player's legs).

The disc-gated oracle
[`opening_chain_wall_time`](../../crates/engine-scene-host/tests/opening_chain_wall_time.rs) pins the
result against a headless capture of retail playing the same zero-input chain, per leg and for
the whole chain.

The residual errors are **one-sided**: a retail leg span (scene-label flip to scene-label flip)
includes the scene's load + mode-transition window before its opening record's first tick, which
the engine does not model - its scene loads are instant. The `map01` leg carries the largest
window (~355 display frames of kingdom-bundle load + mode-2 init before the walk-on trigger's
record starts, measured by aligning the retail camera trace against the P2[38] disasm), so the
engine lands short of the retail label-to-label span by roughly that window. The oracle's
per-leg bands are asymmetric for this reason: running LONG is the regression signal.

### Timeline execution (engine port)

The engine **executes** the timeline as a spawned field-VM context - camera beats, skip arming
and the scene chain all happen by execution, not by a static walk of the MAN.

| Record kind | Installed by | Behaviour |
|---|---|---|
| `opdeene` opening | [`World::load_cutscene_timeline_from_man`](../../crates/engine-core/src/world/narration.rs): finds the P2 record that issues `GFLAG_SET 26` (via `man_field_scripts::walk_partition_gflag_sites`) and resolves its named-record span | modal [`CutsceneTimeline`](../../crates/engine-field/src/cutscene_timeline.rs): camera seize + locomotion lock |
| `opstati` / `opurud` | the op-`0x44` spawn, [`World::install_spawned_record`](../../crates/engine-core/src/world/narration.rs) | modal timeline |
| `map01` / `town01`, gated walk-on beat records | the walk-on tile trigger / `install_gated_p2_record` | modal timeline |
| an ordinary scene's mid-play op-`0x44` spawn | [`World::install_spawned_helper_record`](../../crates/engine-core/src/world/narration.rs) | **concurrent helper context** in `World::field_vm.helper_contexts` (a bounded table mirroring retail's small fixed context set), stepped by `step_helper_contexts`; no camera seize, does not read as `cutscene_timeline_active()` |

The timeline is a second `FieldCtx`, separate from the scene-entry system script on
`World::field_ctx`, seeded on the system channel (`script_id = 0xFB`) so cross-context
(`0x80`-bit) ops keep running after the record's first yield sets the context halt bit. Pending
spawns queue (FIFO) rather than dropping while another record executes.

A helper still holds the pad while it runs (`World::script_context_engages_player`): retail's
script runner `FUN_80039B7C` raises the player's engaged bit for every context it steps, modal
or not ([`field-locomotion.md`](field-locomotion.md#where-the-294-vsyncs-go)).

[`World::step_cutscene_timeline`](../../crates/engine-core/src/world/narration.rs) runs the
context through the same `legaia_engine_vm::field::step` each frame, run-until-yield, bounded by
a per-frame step budget and a frame cap:

- Camera Configure (`0x45`) and `MoveTo` (`0x23`) emit the same
  [`FieldEvent`](../../crates/engine-field/src/field_events.rs)s the runtime
  [`Camera`](../../crates/engine-field/src/camera.rs) folds in.
- `GFLAG_SET 26` arms the **intro skip** through the same host path the main field VM uses.
- The terminal `0x3F` SceneChange chains the next leg.
- [`World::arm_prologue_handoff_from_man`](../../crates/engine-core/src/world/narration.rs) (a
  static walk) remains as a fallback for a scene whose timeline record cannot be resolved, and a
  safety net arms the skip if execution cannot reach the arming op within the frame cap, so the
  prologue cannot stall.

**Narration blocks.** The inline page bytes are data, not opcodes, so the stepper never walks
the VM into them.
[`World::install_cutscene_timeline_record`](../../crates/engine-core/src/world/narration.rs)
parses each block into a `NarrationSite` (`op_offset` +
[`byte_span`](../../crates/scene-formats/src/cutscene_text.rs) end + pages + kind). When the PC reaches
a crawl site the stepper installs the pages on the roller and **advances the PC past the
block** - for every block, the last included. The two holds are the retail ones
([above](#where-a-record-waits-for-its-crawl)): `CutsceneTimeline::narration_pc` /
`narration_pending_open` hold a block reached while a prior roller is still scrolling, and a
`B3 F8 0A` holds while pages are up. A card site installs `World::cutscene.card` (blank pages
clear it) and the parent continues. `World::tick` advances the roller independent of the
timeline; the host renders `visible_lines()`.

**Camera params.** The op-`0x45` events flow to the `Camera` controller, which holds the ten
live globals as `RetailCamGlobals`, seeded on scene entry with the `FUN_80025C24` field defaults
(angles `(0x1B8, 0x64, 0)`, `tr_eye = (0, -256, 16420)`). A Configure with `apply == 0` writes
the masked slots through; `apply != 0` arms the shared `camera_mover` over the beat's duration
in display frames. The host also **merges** each beat's masked slots into a persistent
`World::camera.state.params` set, mirroring `FUN_801DE084`'s per-slot writes: one of
`opdeene`'s nine op-`0x45` beats sets **only slot 9 (H)** (`[(9, 792)]`), and a wholesale replace
would drop that shot's focus / pitch / eye depth. The set is cleared on scene entry.

- Each focus slot applies on its own presence, except focus Y, which the commit always clears to
  retail's `0` (the vertical framing rides the eye-space Y offset in the translation trio).
- In free-roam the follow camera owns the focus globals (`FUN_801DBE9C`, negated anchor XZ);
  once a scene executes any Configure the script keeps them, matching retail's step-shaped focus
  across a shot.
- The follow frame (`camera_view::field_follow_view`) projects through those globals too, not
  through the lead actor: a Configure from a record that is **not** the modal timeline - a
  helper spawned by op `0x44`, as `jouine`'s evolved-Cort arrival is - stages its shots through
  the follow frame.
- The hand-back `45 C0 <trigger>` composes the follow pose from the camera block the MAN load
  queried (`FUN_801DE3E0` at `0x8003B800`), which retail loads before any script runs. A record
  that holds the player from a scene's first tick never lets the port's follow tick run, so the
  camera loads that block and counts the arrival actor (`FUN_801DBE9C`, engaged leg
  `0x801DC078..0x801DC0A4`) down under the scripted shot too (`Camera::load_scene_zone_block`,
  `Camera::tick_arrival_under_script`). Without them the hand-back glided toward the reset block's
  `H = 0` and shrank the scene to a point before the follow camera snapped in.

**Camera model.** Both hosts render a cutscene shot with the **retail GTE model** whenever a
timeline is installed. The shell's `compute_scene_camera` hands the glided view to
`camera_view::resolve_field_camera`, whose `Cutscene` arm draws through `FieldCameraView::vp` -
the same `screen = H·(R·(v − focus) + tr_eye)/Ze` builder the field follow camera uses -
composed with `FIELD_WORLD_FLIP` like every resolver arm. The browser play page resolves the
same frame.

- `cutscene_view` decodes **focus** `(-param6, param7, -param8)`, **pitch/yaw/roll** from params
  0/1/2 (`4096` = full turn), **H** from param 9, and **tr_eye** from params 3/4/5. There is no
  eye-distance heuristic: the depth is a decoded param.
- Retail folds a `6x` world scale into `R` while the engine renders geometry at native `1x`, so
  `tr_eye` is divided by `6` - the perspective divide makes `6x`-geometry-at-`z` and
  `1x`-geometry-at-`z/6` project to identical pixels (the same trick as the follow view's
  `FIELD_CAM_DEPTH = 1200 = 7200/6`).
- The rendered pose is the live globals (`frame_step::scripted_view`), which the mover walks
  toward each new beat: `apply == 0` snaps (a hard cut), `apply > 0` glides over `apply` display frames with the
  beat's curve on **every** slot. `opdeene` mixes both: the entry shot snaps, but the
  mid-prologue forest dolly is `apply 840` paired with a `760`-frame `WaitFrames`, so the
  camera glides continuously while the crawl scrolls. `opurud`'s `apply 2300` eye glide is
  still ~3/4 short of its target when the next snap beat lands, as in retail.
- The framing is pinned by the disc-free `cutscene_framing_tests` (focus → `(172, 180)`; a
  `133`-unit character subtends the retail ~1/6-frame height, upright).

Three places where the port's cutscene camera differs from retail:

- It arms glides **per component** (re-arming only an axis whose target changed), where retail
  re-seeds all ten axes and restarts the shared progress on every apply beat. Under the retail
  rule a single-slot follow-up poke re-times the whole glide over the new `apply`. Closing this
  needs a beat-sequence counter on `CameraState` so the interp can tell a re-stage from an
  unchanged frame.
- Angles glide along the shortest arc; retail lerps the raw 12-bit words with no wrap handling.
  No opening-chain beat stages a wrap crossing.
- The eye-space translation trio has no representation outside `RetailCamGlobals` and the
  shell's `cutscene_view`, so headless consumers (`sim-trace`, the state-trace oracle) frame a
  scripted shot from the follow orbit while the angles move correctly around it.

The orbit-radius framing
[`window::cutscene_camera_mvp`](../../crates/engine-render/src/window.rs) is kept only as a
unit-tested reference; no render path uses it.

**Two overlay-variant pins from the live opening run:**

- **Op `4C 49` (nibble-4 sub-9) never jumps in the cutscene-dialogue overlay.** Its case 9
  (`overlay_cutscene_dialogue_801de840.txt`, around the `_DAT_1f800394 & 0x1000000` test)
  selects a **write variant**: bit 25 → Delta (write/ramp target slot + the delta global), bit
  24 → **player-relative write** (`+0x4A = value + player_anchor[+0x16]`), else Default - always
  advancing 6 bytes. The field-overlay-0897 dump's absolute-jump arm does not apply to the
  opening path (live probe: `opurud`'s entry script reaches its `44 32` at `+0x7A` with bit 24
  set). Engine: [`Sub9State::PlayerRelative`](../../crates/engine-vm/src/field/types.rs).
- **`4C 9F` (nibble-9 sub-F, `LAB_801DA930` via `0x8003CF40`) never fires during the opening**
  (live probe: zero exec hits). It is a **floor-height-ladder retire sweep**: `LAB_801DA930`
  handles descriptor `0x801F27EC`, whose tick animates one rung of the scene elevation LUT at
  `0x1F80035C`, and `FUN_8003CF40` only sets `node[+0x10] |= 8` on a live actor with that
  handler ([`script-vm/flag-actor-lists.md`](script-vm/flag-actor-lists.md#the-two-actor-list-leaves-the-vm-keys-on-0x0c)). The PC
  advances two bytes whatever the sweep finds - see
  [the arm](script-vm-menuctrl.md#4c-86--4c-87-are-the-reflection-controllers-install-and-teardown).

**The `town01` opening** (`P2[3]`) runs on the same machinery. It installs two ways: the natural
chain arrival fires the walk-on tile trigger at `(0x1D, 0x5B)`, and the intro skip
([`World::take_prologue_handoff`](../../crates/engine-core/src/world/narration.rs)) sets
`entering_town01_opening` so the field entry installs the record via
[`World::install_town01_opening_timeline`](../../crates/engine-core/src/world/narration.rs),
which honors the record's C1/C2 gates - both routes share the retail one-shot. The one-shot
writes itself: the record's opening `52 25` bytes SET its own C1 gate flag `0x225` (549) when
the timeline executes (disc-gated `organic_beat_records_disc.rs`), the same self-latch shape as
the rikuroa post-victory record. Two differences from the `opdeene` prologue:

- **It does not chain onward.** `town01` is the destination, so completion drops the timeline
  (reverting the cutscene camera to field gameplay) and un-parks the townsfolk the establishing
  shot hid.
- **It opens name entry at op `0x49`.** The retail order is establishing pan → name entry →
  Vahn's walk-out. The op `0x49` at body `0x02c6` opens the *"Select your name."* overlay
  through the op-49 host hooks (`op49_invoke_setup` →
  [`World::open_name_entry`](../../crates/engine-core/src/world/narration.rs); `op49_state`
  reports Armed while the overlay is up, Done once a name commits). The timeline is frozen
  while name entry is open and resumes - playing the walk-out - when the player names the lead.
  See [`boot.md`](boot.md#name-entry-overlay).

**Waits the stepper honours and skips.** `step_cutscene_timeline` keeps `0x4A` WAIT_FRAMES and
`0x49` STATE_RESUME parking, and the channel / player handshakes
[below](#per-actor-channels---the-vignette-actors). It steps past, by encoded width, the
conditional waits a spawned sub-context would satisfy and the engine does not model: `0x4C`
nibble-C `script_alloc` / globals-gate and the `0x2D` / `0x30` flag-tests.

It holds the `0x4C` polls with clocks of their own: `4C CD` on the glide, `4C C5` / `4C C6` on a
system flag, and `4C 53` / `4C 54` on the staged mode switch `FUN_801D65D8`, whose arm joins
`0x801E28C4` and restores the PC for each of the switch's four stages. `nilboa` `P2[85]` holds its
`4C 53` from vsync `930` to `940` in the retail film of `nivora_cutscene_delilas_intro`, two of
those passes on the stage-`1` CD-idle poll (`FUN_8003DE7C(1)`), which the port does not wait on;
stepped past, the record cut to its next shot `12` vsyncs early and left the switch at stage `1`.

**What the mode switch waits on.** Stage `0` of `FUN_801D65D8` writes `0x80` to
`DAT_8007B648` (`0x801D663C`), the state byte of the party battle-file loader `FUN_80052770`,
which parks it; stage `1` then polls the drive until the read the loader already issued is done,
and a switch back to `0` (stage `2`, `0x801D66A8`) writes `0` there, which restarts the loader
from its first file. In the Nivora film the loader is the music poller's post-swap battle
pre-stage (`FUN_800243F0`, `0x80024BB0..0x80024C64`, [field-oddities](../reference/glitches/field-oddities.md)):
the swap attaches at vsync `838`, an `8`-sector read follows at `840`, and `FUN_80052770` reads
`PLAYER1`'s head (`16` sectors, `860`) and its first sections (`4`, `4` and `7` sectors at `888`,
`904`, `920`) through `FUN_800559EC`. The switch starts at `930` with the `7`-sector read in
flight; the poll reads it busy at `932` and `934` and done at `936`
(disc probe of `FUN_8003DE7C`, `FUN_8003E800` and `FUN_801D65D8` under the film's pad).
Each read runs `7_029_100` cycles plus `225_800` a sector after the first from the queue's issue
(`gp+0x988 = 1`, `0x8003F158`) to the driver's idle state `6` (`gp+0x980`, `0x8003DC7C`):
`7_706_5xx` for four sectors, `8_384_5xx` for seven, `10_416_6xx` for sixteen, read off a
breakpoint film of both words with the CPU cycle on this film and on `uru_field_run`. The
loader issues and polls from the same early point of its frame, so a four-sector section
(`13.65` vsyncs) is polled done `14` vsyncs after its issue. The scene-load law
(`chunk_stream_vsyncs`, fitted on door hops from the frame the departure issues its chunk) reads
these reads `216_750` cycles longer and put each four-sector section a frame late.

The port models the pre-stage (`World::tick_battle_prestage`, `WorldToggles::field_battle_prestage`,
on). With no track swap or side-band load in flight, the poller's block
`0x80024B38..0x80024C64` runs in field mode from its third frame after a field entry (the settle
counter `_DAT_8007B858`): stage `0` reads the battle effect file (`FUN_8003E360`, PROT 0979,
`8` sectors), stage `1` waits for the drive and stage `2` calls the loader every frame. The loader
reads, for each of the battle party table's first three bytes, the member's `PLAYER` file head
(`0x8000` bytes, `16` sectors) and the five sections its case 4 selects by the member's equipment,
each read issued the frame after the last one's poll reads it done, with three frames of table walk
between the head and the first section. Its arms: a field entry (`FUN_801D6704`) zeroes the stage,
the settle counter and the loader; a swap or side-band walk zeroes the stage and parks the loader,
and its landing re-arms both (`0x800247E4`, `0x80024ACC`); the mode switch parks it at stage `0`
and restarts the loader at stage `2` on a return to `0`, as the settled `4C 54` does
(`0x801E1B24`); a departure's state `0` parks it (`0x800219A0`). The scene host builds the read
plan at a field entry (`select_sections` over PROT 863..866) and rebuilds it when a member's
equipment changes, since case 4 selects from the live roster bytes as it walks each head. In the retail-faithful load holds the
switch's stage `1` and a departure's state `1` wait out the read in flight, and the engine's Nivora
switch holds from vsync `930` to `940`, as retail's does. The walk film seats the
machine and its read off the state (`seat_battle_prestage`).

**The glide wait releases a pass after the mover's last step.** The camera mover `FUN_801DC0BC`
links at the tail of list `0`, behind the record contexts, so on the frame it takes its last step
a record's `4C CD` has already found it live: the record moves on the next pass. The pass-keyed
probe (`autorun_field_rand_callers.lua`, `LEGAIA_CTX_PASS=1`) shows it on three records:
`nilboa` `P2[85]`'s third glide ends in the pass at vsync `829` and the record moves on at `831`;
`edson` `P2[0]`'s `320`-frame glide ends in pass `278` and the record runs on in `279`;
`edkorout` `P2[0]`'s `530`-frame glide ends in pass `161` and the record moves on in `162`. The
port holds the record when its count runs out on the vsync that opens a frame
(`FieldVmState::glide_landed_on_frame`).

**A count that runs out inside a frame depends on how the glide was armed.** The script-side count
spends a frame's step a vsync at a time, where the mover credits the whole step in its walk. A
fresh mover takes no step on its arming walk, so its count agrees with the mover on each frame's
opening vsync, and a count that runs out on a later vsync of the frame is one walk ahead of the
mover: the last step is the next walk's, and the records in that walk still find it live
(`FieldVmState::glide_count_trails_mover`). `nilboa`'s third glide is `55` frames long at step `2`,
armed at vsync `773`: its count runs out on `828`, the camera takes its last step in the pass at
`829` and the record moves on at `831`. A re-armed mover steps on its arming walk, so its count
runs a vsync behind the mover, and a count that runs out inside a frame stands for a step that
frame's walk already took. With both readings the port's `P2[85]` reaches each of its ops on
retail's vsync through the box at `1612`.

The two agree on an opening vsync only while each frame's step is the arming frame's: the mover
banks a frame's whole step on its opening vsync, and the count spends it over the frame's vsyncs, so
after a step change the count trails the mover by the difference. The opening's `town01` `P2[3]`
arms its `460`-frame glide on a step-`2` frame and runs on at step `4`: the mover takes its last
step in the walk at vsync `753` with two of the count left, and the count runs out two vsyncs later,
inside that frame. That is a last step already taken, not one the next walk owes: retail's record
moves on at `757`, and its next glide's mover, armed there behind the dead one, steps in the same
walk. The port reads a trailing count as owing the step only while the mover's credited frames since
the arm are under the glide (`FieldVmState::glide_arm_credited`); the opening's sound film rings its
cue at `1418`, on retail's vsync.

**A dead mover is still linked for a frame.** A mover marked dead (by its last step, or a snap's
kill) stays in list `0` until the walk frees it a frame later, and `FUN_801DD310`'s lookup
(`FUN_8003CF04`) skips dead nodes, so a glide armed meanwhile allocates a fresh mover behind a live
link: the walk reaches it and it steps on the arming frame. `edson`'s `148`-frame glide (armed the
pass after the last one ended) and `edkorout`'s `530`-frame glide (armed in the slice that snapped
the camera) both read progress `3` at the next pass, where `nilboa`'s third, armed with no mover
behind the record, reads `0` (`FieldVmState::dead_mover_slices`).

**An arc on a placement does not halt the record.** The `0x43` halt-acquire (sub `0` / `1` /
`A` / `B`) raises `0x400` on its target (`0x801DF3D0..0x801DF3E0`) and on the caller only when the
target is the player (`0x801DF3E4..0x801DF408`), then spawns the arc and runs on. `edson` `P2[0]`
arcs flats `12` and `13` at `+0x1E7` / `+0x1F9` and reaches its `4A 34` in the same pass, and
`nilboa` `P2[85]` runs on past each of its four arcs. A helper context's first slice off the
game-frame grid also gives the face legs it arms their first frame (the targets tick behind it in
that walk): `edson`'s flat `12` is clear of `0x400` the pass after the record's first slice and
the arc it parked on runs. The modal timeline a scene entry installs runs its first slice in the
load instead.

**Tests.** Disc-gated: `opening_full_chain_e2e.rs` (the whole zero-input chain to `town01` name
entry, each hand-off, the narration cadence, and the confirm-skip path);
`opdeene_timeline_execution.rs` (installs with the skip bit clear, arms by execution, follows
the terminal SceneChange); `town01_opening_name_entry_wiring.rs` (install → camera/wait beats →
name entry at op `0x49` → freeze → commit → resume → drop); `town01_opening_timeline_trace.rs`
(the op-`0x49` site). Disc-free: `cutscene_timeline_synthetic.rs` exercises both paths.

#### The ending vignettes refuse the pad

The end-credits scenes (`ed*`) each spawn one long vignette record from their entry script, and
retail holds the pad for as long as it runs.

Five mednafen states captured inside the credits (`ending_vignette_rimelm_walkaway` on `map01`,
three `edteien` states, `ending_vignette_biron` on `edbylon`) all hold the player's engaged bit
(`*(0x8007C364) + 0x10 & 0x80000`) with the running count at `*(0x801C6EA4) + 0xA` between 24
and 476. The sixth, `ending_scene_load_gap`, sits in the mode-`0x02` scene init between two
vignettes with the bit clear and the count at zero. The pad controller `FUN_801D1344` skips
locomotion while the bit is up (`0x801D1694..0x801D16A0`, PROT 0897). The engine's helper pad
lock reproduces this, and the chapter-1 ladder's ending scenes score no walk rung for that
reason.

#### The credits hold for each scene load

Between two vignettes retail spends a field MAIN INIT on a black screen. A
per-vsync PCSX-Redux film of the whole chain reads each scene change the same
way: the scene-change packet, the streaming actor's `0x46`-frame hand-off
(72 vsyncs; 92 into `eddoman`), then game mode `0x02` for exactly `130`
vsyncs at all eight changes, whatever the destination block's size (240 KB
to 680 KB). The init `FUN_801D6704` is one synchronous call: it zeroes the
vsync counter `_DAT_8007B8AC` (counted up by the vsync callback
`FUN_80018DB0`) just before the map read (`0x801D6A64`), runs its reads and
decodes, waits `VSync(0)` until that counter reads `0x7E` on an ordinary
entry (field-entry word `_DAT_8007B8B8` and dev word `_DAT_8007B868` zero,
`0x801D7110..0x801D713C`), and outside the credits latch then loops the BGM
poller `FUN_800243F0` until requested and loaded indices agree
(`0x801D72D4..0x801D731C`); it stores mode `3` at `0x801D7484` only after
that. The credits' `130` is the `126`-vsync floor and four vsyncs of the
init's own waits.

The port's default loads at once. In the credits that is not invisible: the ending
theme plays across every load (the credits latch `_DAT_8007B9B8`), and the
eight skipped holds put the last vignette about 17 seconds ahead of the
score. So under the latch (`AudioState::credits_latch`, raised by the
theme's start) a committed scene change arms `World::field_init_hold` for
`CREDITS_FIELD_INIT_HOLD_VSYNCS` (`130`, the committing tick included): `SceneHost::tick` runs none of the
scene and both hosts draw the frame black (`screen_layers`). The tick after it is the scene's first
game frame, as behind a door, and the `rand()` words of `edkorout`'s and `eddoman`'s first frames
then fall on retail's vsyncs.

An ordinary door holds too, and its length is what the outgoing scene left
behind it. A per-vsync PCSX-Redux film of the init's own words (the vsync
counter `_DAT_8007B8AC`, the poller's stages `gp+0x744` / `gp+0x748`, the
request and loaded indices, the driver's sectors left `gp+0x968`) on eight
door hops reads the mode-`2` vsyncs as five parts:

| Part | Vsyncs | What |
|---|---|---|
| To the counter zero (`0x801D6A64`) | the departing frame's step (`DAT_1F800393`) + 1 | the frame that stored mode `2` waits out its `VSync(step)`, then the init's set-up |
| The floor | `126` | `VSync(0)` until the counter reads `0x7E` (`0x801D7110..0x801D713C`) |
| The source's close | `2` or `0` | with sound-flag bit 2 clear and the field-BGM source open (`_DAT_80070534`), the init detaches and closes it with a `VSync(0)` either side of `FUN_80064BD0(0)` (`0x801D7154..0x801D718C`) |
| The poll loop | `110`, or `55` behind a door that keeps the music | two `0x34800`-byte reads at the drive's rate, the scene's track (`0x80024678`) and its side-band bank, whatever the entries' own sizes; behind sub-op `6` the track is latched without a read |
| A pack past the floor | the overrun | below |

So `juui1` -> `rugi` reads `240` (step `3`, the track word on the park
sentinel, no source to close), `korb2` -> `doman` `242` (step `3`),
`retockin` -> `jagaroom` and `tunnela` -> `rayman2` `241` (step `2`),
`map03` -> `son` `185` and `kor` -> `koin2`, `balden` -> `balden2` `184`
(kept, steps `3` and `2`). The retail-faithful mode
(`WorldToggles::skip_load_holds` off, as `--retail` sets it) arms
`field_init_hold` for those vsyncs less the commit's own tick
(`mode_entry_init::door_field_init_mode2_vsyncs`, `DoorFieldInit`, read off
the outgoing scene before the destination loads), and the tick after the hold
opens a game frame at once (`World::open_game_frame_after_field_init`): the
init returns inside a vsync and the main loop runs the field frame straight
after it, so the first mode-`3` vsync already carries a frame's work. The
default keeps the load instant.

A destination that streams a pack the floor cannot hide holds longer. The
init reads the block's `+4` entry when the scene's asset table carries a
`Flag(0x14)` / `Flag(0x0A)` descriptor (`FUN_8002541C`, `0x801D6C18`),
before the floor test. Cycle-stamped on PCSX-Redux with exec breakpoints
through the init, `map01` -> `town01` (`s2_rimelm_town01`) spends
`38.3..124.2` inside `FUN_8002541C(0x14)` reading town01's `180`-sector
pack, reaches the floor test at `141`, past the floor, and stores mode `3`
at `256`. The hold runs the floor's part to the end of those reads
(`door_pack_overrun_vsyncs`, fit on this one door); `doman`'s and
`balden2`'s smaller packs are read under the floor.

The departure before the init has a CD wait of its own. The streaming
actor `FUN_80021934` runs from the actor-list walk, once a game frame with
the frame step. It seeds its `0x46`-frame countdown in state 0, streams the
destination's chunk (raw TOC entry `DAT_8007B768 + 3`, the fourth of the
destination's block) in state 2, and in states 1 and 3 polls the CD queue
(`FUN_8003DE7C(1)`) before state 4 tests the countdown. A state-3 poll that
finds the read done steps to state 4, which hands off on the next frame, so
a chunk that reads longer than the countdown holds the departure to the
frame after the first poll past the read's end.

The read is the drive's. The chunk stream (`FUN_8001EEF0` -> `FUN_8003EB98`
-> `FUN_8003E800`) queues the sector count and the driver `FUN_8003DAA8`
issues `CdlSetloc`, `CdlSetmode` (`0xA0`, double speed) and `CdlReadN` from
its callbacks within a fiftieth of a vsync. On PCSX-Redux
([`autorun_field_cd_trace.lua`](../../scripts/pcsx-redux/autorun_field_cd_trace.lua)
over the `map03` -> `son`, `map03` -> `doman` and `map01` -> `town01`
departures) the first sector arrives `7_229_850` cycles (`12.8` vsyncs)
after `CdlReadN` on every read, whatever its distance from the head, then
one every `0.4` vsyncs; the last sector's interrupt issues the `CdlPause`,
whose completion sets the driver state `6` the poll reads as idle
(`chunk_stream_vsyncs`). Door hops with
[`autorun_door_hop.lua`](../../scripts/pcsx-redux/autorun_door_hop.lua)'s
`depart.csv` (`LEGAIA_DEPART_CSV=1`, the countdown `gp+0x710` a vsync) read
mode `0x02` `76` vsyncs after the seed behind `jagaroom`'s `143` sectors,
`84` behind `koin2`'s and `balden2`'s `163` and `92` behind `rayman2`'s
`181`, all at step `2`, each where the rule puts it; a chunk of `82..106`
sectors ends inside the countdown (`72`). `map02` -> `stone` (`127`
sectors, `78` at step `3`) reads one frame past the rule, and the frame is
not the door's: breakpoints on the actor's states hold it in state 1 for
`6` vsyncs there (none on `ropeway` -> `map02`), behind a `4`-sector read
of the battle-mesh assembly `FUN_80052770` (through `FUN_800559EC`), which
streams the party's battle data in steps for about `190` vsyncs after a
scene entry. The hop left `map02` inside that window; a departure taken
later finds the CD idle. The engine streams it on the same clock
([above](#timeline-execution-engine-port), the battle pre-stage), and a
departure's state 1 waits out its read in flight in the retail-faithful
mode. On `korout_field_door_hop` retail's state 1 waits from vsync `9` to
the chunk read at `17`; the engine's spends seven vsyncs there.

The retail-faithful mode ticks the actor on the vsyncs that open a game
frame, runs the read on every vsync (`SceneTransitionHold::tick_vsync`) and
sets the hold's `stream_vsyncs` from the chunk's size. The default, whose
loads are instant, reads the chunk at once and ticks the actor every vsync
at a step of one, which hands a door off a frame sooner. A door's streamed pack in the init
reads by the same rule and a vsync of its call's own: town01's `180`
sectors read `85.9` vsyncs from `FUN_8002541C`'s entry to its return, the
drive's `84.8` from the read command.

<a id="a-door-on-a-seeking-drive"></a>
**A door on a seeking drive.** Two doors frame-stepped on Mednafen hold mode `2` for `250` vsyncs (`town01` ->
`map01`, step `2`) and `251` (`map01` -> `keikoku`, step `3`), `9` past PCSX-Redux's: the block's reads still end
under the floor, and of the poll's two one lies past a long seek, `47.8` and `64.9` vsyncs on the first,
`64.5` and `48.2` on the second. The departure's chunk leaves from the party's battle files, where the field's
pre-stage left the head, and takes `77.1` and `63.5` against `64.1` and `50.5`. Console and
Mednafen timing take both (`door_poll_vsyncs`, `SceneHost::departure_chunk_vsyncs`), with the load pauses kept.

A battle's return to the field runs the same init with the field-entry word
at `2`, which skips the floor (`0x801D70E8..0x801D70F4`), so its length is
its reads. `--cd-trace` films of eight PCSX-Redux battle ends read the same
sequence on each (sectors, and the vsyncs the read holds the drive):

| Read | Sectors | Vsyncs |
|---|---|---|
| the field overlay, PROT 0897 | `74` | `1..42` of the mode |
| the scene's main entry (its block's `+3`) | `86` (`jou`) to `176` (`rikuroa`) | `47` to `83`, `17` or `18` behind the overlay |
| a fixed read | `40` | `28` |
| the scene's streamed pack, where it has one | `91`, `127`, `181` | `49`, `63`, `84` |
| the sound restore | `110`, then `5` | `56`, `14` |
| the BGM poller's track, then its side-band bank | `105` each | `54` each |

The poller reads the track only when the scene's slot is not the loaded one,
and on a return it latches the slot without a read when the battle sound set
`_DAT_8007B880` is negative (`0x80024524..0x8002456C`): a fight that ran on
the field's own score (a scripted boss whose theme the event started) reads
one `105`-sector block where any other reads two. `garmel`'s boss and
`gaza2` return in `307` and `281` vsyncs, `jou` in `324`, `map01` in `346`,
`rugi` in `354`, and the three with a pack (`town0b`, `rikuroa`, `ropeway`) in `424` to `429`.

Between the scene reads and the sound restore the drive idles while the init
decodes the scene, `4` to `17` vsyncs by scene. The init's descriptor walk
(`FUN_80020224`, called at `0x801D6B0C`) decodes every asset of the main entry
through the LZS decoder `FUN_8001A55C` while the fixed read runs, and the next
read goes out once the walk is done, so the idle is the decode less that read.
The decoder's instructions follow off its disassembly (a literal `16`, a
reference `18` and `14` a copied byte, a flag byte `4`; `psx_lzs::decode_steps`),
`16` to `36` vsyncs of decode at two cycles an instruction over the traced
scenes, and the rest of the walk reads `7.9` to `10.7` vsyncs on seven of them;
a decode that ends inside the fixed read (`jou`) still idles `4`
(`mode_entry_init::battle_return_decode_idle_vsyncs`). Against the films
(retail / model): `garmel` `307` / `307`, `gaza2` (`korb3`) `281` / `283`,
`jou` `324` / `323`, `map01` `346` / `346`, `rugi` `354` / `351`, `town0b`
`424` / `425`, `rikuroa` `424` / `423`, `ropeway` `429` / `429`. The pack's
settle is its walk: `FUN_8002541C` hands each chunk to `FUN_8001F05C` raw,
which uploads a TIM and copies any other body through the byte loop
`FUN_8001A8B0` (six instructions a byte, `14` cycles with its two accesses),
and the next read goes out about half a vsync behind it. Priced so, with a
TIM's upload at `2` cycles a byte (fitted on `town0b`'s `97`-TIM list), the
walks read `1`, `5` and `6` vsyncs against the `1.3`, `5.0` and `7.2` the
breakpoints read (`battle_return_pack_walk_cycles`); a flat `5` read
`town0b` `429`. `rugi`'s `3` short is the overlay's read going out a vsync
later behind a flee's exit, a vsync more of the init's set-up and a vsync
more of decode idle. The first is the pacer's: the read goes out when the
exit pass's frame end returns from its `VSync` (`FUN_80016B6C`,
`0x800171C0`), `step - 1` vsyncs after the first mode-`2` vsync. Seven
cd-traced returns exit on a step-`2` pass and read the overlay a vsync in;
the flee exits on a step-`3` pass (its teardown frames) and reads it two in.
The model holds the step-`2` lead: priced off the engine's own exit pass, the
lead read `rugi` `352` and moved `ropeway` to `430`, whose exit fade the
engine runs at step `3` where retail's ring has aged to `2`.

<a id="a-return-on-a-seeking-drive"></a>
**On a seeking drive.** The eight reads come from five places in PROT tens of thousands of sectors apart,
so a drive that takes time to seek ([the law](../tooling/emulator-timing.md#data-reads)) holds mode `2` longer:
frame-stepped on Mednafen, `477` vsyncs on `town0b` and `405` on `map01`, against PCSX-Redux's `424` and `346`.
The head opens on the scene's own block, where the battle's teardown read its staging chunk under the
results hold. The init's work between the reads runs at about `.69` of PCSX-Redux's.
`SceneHost::battle_return_reads` prices the same reads that way whenever `WorldToggles::field_cd_timing` is not
PCSX-Redux's, which is every player's session; with the load pauses skipped there is no hold on either.

The fade's step is the ring's edge `0x1FF`. `ropeway`'s calm fade frames
cost `496..509` hblanks on retail and the last results-hold pass `540`; that
entry leaves the ring sixteen passes into the fade (vsync `739`), where the
step drops to `2`. The census prices the same frames `517..521`: the calm
victory frames of the full-party films read `15..25` hblanks over retail
(`garmel`, `jou`, `ropeway`, `gaza2`) and the lone members' `0..20` under.
The HUD term (`hud_template_work`) holds half of the full parties' excess:
the victory's template tick links `18` packets against the intercept's `92`.
Priced for the sequencer's frames alone it moved `ropeway`'s results hold
`255` to `350`, its step change re-timing the `575` cue. On the flee the
escape exit's passes run step `3` from `119` vsyncs past the signal, where
retail's cost crosses the edge (`460` rising to `534`), and the port holds
step `2` through the escape arm, so its exit pass lands a vsync early
(`194` against `195`). The retail-faithful mode arms
`field_init_hold` from it (`SceneHost::battle_return_reads`,
`battle_return_hold_vsyncs`) on the tick the battle hands back to the field or
the overworld.

The last vignette, `edlast` `P2[1]`, ends on a press, not a timer: `4A 08 00` then `42 01 08` /
`42 01 09` (Circle / Cross held, [op `0x42` mode 1](script-vm.md)) and a `26` back to the wait.
The timeline's natural-termination rule reads a backward jump onto an executed PC as a wrapped
choreography; a loop whose body polls the held pad is exempt (`loop_polls_held_pad` in
`narration.rs`), so the record keeps the pad until the press. The record needs roughly 14100
vsyncs to reach that poll.

After the press the record dims the scene and issues `49 0C`, whose handler slot `0x33` is
`FUN_801EDF00`, the return-to-title soft reset:

1. the play records (`FUN_801ED710` at `(0x20, y)`) slide up from `y = 0xE6` to `0xE`, one step
   per game tick;
2. a face button (`_DAT_8007B850 & 0x9F0`) starts a `0x78`-frame white fade
   (`FUN_801D58F0(2, 0, 0xFFFFFF, 0, 0x78, -1)`);
3. when its counter reaches `0x78` the executable is reloaded (`FUN_80017714`).

The screen never hands the frame back, so the op stays parked until the reboot. Port: slot
`0x33` in `World::tick_submode_screen` (`SoftResetScreen`); both hosts draw the records at
`World::soft_reset_records_pen`, and the reload raises the same title hand-off field-VM op
`4C EA` does (`World::game_over`). Retail's reboot also replays the boot logos on the way; the
port goes straight to the title.

### Per-actor channels - the vignette actors

The "characters doing things" during the narration are **per-actor script channels**.

**Retail.** Scene setup `FUN_8003AEB0` calls `FUN_8003A1E4` once per MAN partition-1 placement
record `1..N1`, spawning one script context each: the record base becomes the context's
bytecode buffer (`actor[+0x90]`), its first opcode the entry PC (`actor[+0x9E]`), and its script
id (`actor[+0x50]`) is `partition-0 count + placement index` - the id space the cross-context
(`0x80`-bit) ops resolve through `FUN_8003C83C`.

The `opdeene` timeline drives them. After the camera-configure opening it **halt-acquires**
channels `0x05..0x0F` (a sweep of `4C 85` = op `0x4C` n8 sub-5 against each target), then pokes
them beat by beat - a `4C 45` (n4 sub-5) parameter write, a `4B` morph-lane arm, an `A3`/`23`
MoveTo. The poke itself does the work (the morph envelope runs on the actor's anim clock and the
walk kernel moves it), and the timeline waits on a context flag. The channel's own placement
script does not respond: it runs only while a touch engages it.

```mermaid
sequenceDiagram
    participant T as Timeline record
    participant C as Actor channel
    T->>C: 4C 85 halt-acquire, sets 0x400
    T->>C: poke: 4C 45, 4B or MoveTo
    Note over C: anim clock + walk kernel<br/>carry out the beat
    T->>C: B2 id 0A resume
    T->>C: B3 id bit, flag test
    Note over T: PC holds while the bit is set
    C-->>T: bit clears
    Note over T: timeline advances
```

**Port.** [`legaia_engine_field::field_channels`](../../crates/engine-field/src/field_channels.rs):
`spawn_channels` builds one `FieldChannel` per placement (with the retail script-id rule),
spawned alongside a cutscene timeline in
[`World::install_cutscene_timeline_record`](../../crates/engine-core/src/world.rs).

- A channel's own script runs only in the load-frame spawn pre-run
  (`World::pre_run_field_channel_prologues`, one `FUN_80039B7C` slice: ops until a yield, a
  park, or a `0x21` NOP). After that it stays parked, because retail steps a placement context
  only while a touch holds its `+0x10 & 0x100` up and a poke does not raise it (see
  [`script-vm/engagement.md`](script-vm/engagement.md)).
- The timeline's cross-context pokes run against the resolved channel context (the acquirer
  clears the target's halt bit - the poke from the owner is the resume signal). Scripted moves
  write through to `World::npcs.positions`, so the field render and interact probes follow.
  The other way round, the op reads the placement where it stands: retail has one `+0x14` /
  `+0x18` per actor, which its walks write and the op's `s5` reads, so a placement's walked,
  wandered or eased position is taken onto its context before any op on it runs
  (`World::seat_ctx_on_live_npc`; a seat the same slice already wrote stays). Without it a `CD <id>` box
  test from a timeline, a talk or a placement slice reads the seat the context last took
  and misses an actor that has walked into the box.
- A `0x4B` poke is not a clip cue: the arm writes the actor's VDF morph lanes (the sub-entry
  bytes at `+0xB0`, the ramp velocities at `+0xB8` / `+0xC8`) and never touches `+0x5C`, so it
  lands on `World::npcs.morphs`
  ([`field-ambient-fx`](field-ambient-fx.md#the-vdf-vertex-morph-chain)). The clip re-targets
  the hosts play come from the `A2` ExecMove pokes and the `4C 51` run's move-anim id
  (`World::npcs.anim_cues`, `record = anim id - 1`, the same rule as the placement anim byte).
- Channels are cutscene-scoped: they drop when the timeline completes.

Disc-gated `crates/engine-scene-host/tests/opdeene_field_channels.rs` cold-boots `opdeene`, asserts 13
channels spawn with the right ids, and observes them execute, raise animate cues and take
timeline pokes.

**Placement-default idle clips.** A halt-acquired channel keeps playing its clip: retail's
per-actor animation tick (`FUN_8003BC08 → FUN_80021DF4`) advances each actor's keyframe
interpolation every frame, independent of the parked script PC. The play-window render builds a
looping [`FieldClipPlayer`](../../crates/engine-field/src/field_anim.rs) from each on-screen
placement's default anim id (`record = anim id - 1`) and ticks it every frame, gated only on
Field mode. The clip source is the **per-scene ANM bundle** (`player_anm::find_in_entry`, the
type-`0x05` section of the scene's first PROT slot), and its descriptor count is **not
uniform**: `town01`'s bundle surfaces at count `3`, while `opdeene` (PROT 749), `opstati` (754)
and `opurud` (764) only surface at count `≥ 5`. The lookup searches
`SCENE_BUNDLE_DESCRIPTOR_COUNTS = [3, 5, 6, 7]` and takes the first bundle any entry yields; a
hardcoded `3` resolves no bundle for the three prologue scenes and renders their actors as a
frozen tableau. Disc-gated `opening_scene_anm_bundle.rs` pins the invariant.

**Channel-completion handshake.** A cross-context `CFLAG_TST` (`B3 <id> <bit>` = op `0x33` with
the `0x80` bit, targeting a channel's `ctx[+0x50]` id and testing `ctx.flags & (1 << bit)`) is
the beat-completion wait. Retail's op-`0x33` arm holds the PC on a set bit and advances once it
clears (`0x801DEE44`). `step_cutscene_timeline` models it: on a failing cross-context `0x33` it
**parks** (`CutsceneTimeline::channel_wait`), re-tests the awaited bit each tick, and resumes
past the op once it is clear. The park is bounded by `CHANNEL_WAIT_PARK_TIMEOUT`: a channel the
port cannot advance to drop the flag falls back to a by-width step-past, so the prologue never
stalls. Bit 10 (`0x400`, the halt/busy bit the acquire sweep toggles) is a suspension *verify*
(`B3 <id> 0A`), not a completion wait, so it steps past by width; so do a bare
(non-cross-context) `0x33` and the `0x2D` / `0x30` flag-tests. Unit-covered by
`cutscene_timeline_parks_on_channel_wait_until_flag_clears` plus the timeout fallback.

**Player-channel (`0xF8`) ExecMove / halt-acquire.** Door-cutscene records drive the **player**
through the same handshake: `A2 F8 <move_id>` (ExecMove) pokes a move-table clip onto the
player, then `C3 F8 <sub> …` (op `0x43` sub-0/1/A/B halt-acquire) waits for the motion (jou's
castle-door record `P2[5]` at `+0x60`; the record's terminal `0x3F` to `jouina` sits at
`+0xD0`). Retail resolves `0xF8` to the live player object (`_DAT_8007C364`, `FUN_8003C83C`,
`li v0,0xf8` / `lw v0,-0x3c9c(v0)`; the same compare is inlined twice more in the halt-resume
kernel `FUN_8003774C`, at `0x800377A0` and `0x80037E04`). What the retail arms do, from the
disassembly:

- **ExecMove arms nothing.** The `0x22` arm at `0x801DE998` writes only the target's `+0x5C` /
  `+0x5E` / `+0x56`, calls the clip selector `FUN_800204F8` and advances. It never sets the
  `0x400` halt bit or a wait field.
- **The halt-acquire creates the wait object.** `0x801DF384` saves the op pointer into `+0x94`
  and ORs `0x400` into `+0x10` for the target (and, when the target is the player, for the
  calling record too, `0x801DF404`), then `0x801DF5AC jal 0x801d25ec` spawns the glide actor
  plus a release helper (handler `0x801D5D60`) carrying `watch` / `owner` / `mask = 0x400`. The
  helper polls the glide actor's done bit (`0x801D5DB4 andi v0,v0,8`) and clears the halt
  (`0x801D5DD4`, plus the player's own at `0x801D5DFC`).
- **The record does not park on the acquire.** The acquire advances (`0x801DF5B8 addiu
  s8,s8,0x8`: 9 bytes extended for sub-0/1, 11 for sub-A/B; a failed predicate advances 0). The
  park happens at the *next* cross-context op, through the VM prologue's generic busy gate
  `0x801DE90C..0x801DE944`, which returns the unadvanced PC that the run loop reads as "stop
  this frame" (`0x8003CFF0`). There is no backward resume PC: the two halfwords at operand
  `+3` / `+5` are `FUN_801D25EC` tween arguments read by `FUN_8003CE9C`, not a jump target.

The engine spawns no player channel, so
[`field_channels::resolve_target`](../../crates/engine-field/src/field_channels.rs) returns
`None` for `0xF8` and `run_spawned_record_slice` models the two ops directly. The ExecMove emits
the `ExecMove` field event and arms an in-flight countdown
([`CutsceneTimeline::player_move_frames`](../../crates/engine-field/src/cutscene_timeline.rs),
standing in for the playout, since engine player pokes complete synchronously). The halt-acquire
**parks** at the op (`CutsceneTimeline::player_wait`) until the countdown drains, then steps
past it by encoded width, so the record flows on to its trailing scene change. A halt-acquire
with no move in flight completes at once; the op-`0x38` halt-acquire variant resumes forward at
its post-instruction PC. The engine parks at the acquire itself, where retail parks at the next
cross-context op. Unit-covered by
`cutscene_timeline_player_channel_door_reaches_scene_change`; the disc-gated
`chapter1_hub_depth_oracle` drives the jou castle door through this path to
`SceneEntered("jouina")`.

**An arced NPC parks the next op aimed at it.** Against a placement the halt-acquire is the
scripted arc (`World::start_field_script_arc`), and the busy gate is modelled as retail runs
it: a cross-context op whose target placement still carries the arc's halt bit holds the record
at that op until the arc lands (`World::script_arc_halts`). `eddoman` `P2[7]` arcs placement
`0x16` over 36 frames (`C3 16 01 68 63 46 00 24 00`) and then verifies it with `B3 16 0A`; held
there, its white flash stays up as long as the retail film's.

The gate reads the bit (`+0x10 & 0x400`, `0x801DE90C`), not the arc. The halt clear `32 <id> 0A`
is exempt from it (`0x801DE8E0..0x801DE904`) and lowers the bit while the arc helper flies on, so
the ops after it drive the actor mid-flight (`World::clear_script_arc_halt`). `edson` `P2[0]`
flies both Seru across its aerial shot on 470- and 370-frame arcs, waits for the 320-frame glide
(`4C CD`), then clears both halts (`B2 0C 0A`, `B2 0D 0A`) and re-stages them at once: the shot
lasts the glide, about 300 vsyncs in the retail film, not the arcs (disc-gated
`edson_aerial_shot_disc`).

**Two more spins hold the record.** Besides the clip end latch (`AD <id> 08`), a record spins on
an actor's morph envelope ADVANCE bit (`AD <id> 0B`, `+0x62 & 0x800`), which the ramp envelope
`FUN_80020740` raises when the lanes have drained; the record holds there while the world runs
that actor's envelope (`MORPH_ADVANCE_SPIN_TIMEOUT` bounds it). `edlast`'s lily closes that way
(`AC 00 0A`, `AB 00 0D`, `AC 00 0B`, `AD 00 0B`) and holds the shot about 520 vsyncs. And the
clip a `4C 51` seat names is bound at the op, as `A2` ExecMove's is, so a seat followed by
`AD <id> 08` waits for that clip: `edkorout` `P2[0]` seats placement 9 on move `21` and waits
about 95 vsyncs for it before move `22` ([`script-vm-menuctrl.md`](script-vm-menuctrl.md#sub-1-the-seat-binds-its-move-clip)).
The end-latch spin on a placed object waits on that object's own clip: `edbylon` `P2[19]` swings
the dojo door (`AC 04 07`, `AC 04 01`, `AB 04 03`, `B1 04 00`) and holds the door shot with
`AC 04 08` / `AD 04 08` for the 30-frame swing, about 60 vsyncs, before the pull-back
(`World::object_prop_clip_running`; disc-gated `edbylon_door_spin_disc`). The record closes the
door with the same spin (`AB 04 07` reverses the clip, `AD 04 08` at `+0x393`), so the `AC 04 08`
before it has to clear the latch the opening swing left. Retail's clip tick and script ops share
one actor word; the port keeps the prop's cursor word apart from the channel's context word, and
carries the end latch across before each op (`World::mirror_object_tick_bits`). A retail film of
the chain holds this shot `380` vsyncs against the engine's `380` ticks with both spins in place.
The tick also consumes a restart request (`0x200`) on that word, so the same mirror carries its
clear: `bylon` `P2[12]`, the dinner's opening, opens the meal hall door with `CC 04 36` (`|= 0x28A`,
re-seat on the last frame and hold), and a context word still holding the spawn's `4C 35` restart
moved only the reverse bit, leaving the door shut through the dinner (disc-gated
`bylon_dinner_disc`).

The restart is seated before the frame draws. `FUN_800204F8` binds a new clip (cursor `0`),
consumes the request (`0x800205F8..0x80020630`: frame `0`, or the last frame under the reverse
bit) and steps the cursor in one call, all ahead of the draw that reads `+0x68`, and it runs once
a game frame with its step multiplied by the frame step (`0x80020660`). The New Game opening's
walk-out shows each part of that: Vahn raises a hand to his head (scene record 45, clamped),
holds it there (record 46), and lowers it by binding record 45 again with restart and reverse
raised. A PCSX-Redux film from `s2_rimelm_town01` draws record 45 from cursor `8` on its bind
frame, steps it `8` on every second vsync at frame step `2`, and draws the reversed clip from
cursor `136`. The player's clip (`FieldPlayerAnim::tick_scaled`) steps on the same grid and
emits the pose after the step; a scene pick whose clip the frame tail resolves takes the bind
frame's step when it lands (`World::drain_field_anim_cues`). Emitted before its step, it drew
record 45's frame `0`, the hand at Vahn's side, for one vsync between the hand on his head and
the hand coming down (disc-gated `opening_hand_on_head`), and every pose a vsync behind retail.

An NPC re-target follows the same call. An ambient walker's stream requests its walk or its
standing move, and the field-actor driver runs `FUN_800204F8` after the stream on the same frame,
so the new clip draws one step in on the frame it binds (a walk film of
`town01_npc16_dialogue_first_page`: cursor `8` on each villager's switch). The port binds the
request in the frame tail's cue drain, after the frame's anim tick, and steps it there. A
cross-context poke takes a second step when the target's own tick runs later in the same walk
(`World::bind_npc_scene_clip`). A party-bank clip, which the hosts bind at the frame tail's cue
drain, takes both steps there (`FieldNpcState::poked_cues`): `vozz_ozma_hatching_hover`'s
`P2[17]` seats flat `7` on party clip `16` with `CC 07 51 .. 80 10`, and retail draws it from
cursor `16` on the seat's pass. An ambient stream's own request keeps its one step.

The player's tick leads the frame. Retail's actor-list walk (`FUN_80016444` -> `FUN_8002519C`)
runs list 0 first, and the player's node (tick `FUN_801D1344`: the pad step `FUN_801D01B0`, the
settle `FUN_801D1BA0` with the clip tick `FUN_800204F8` at its tail, the touch dispatch and the
camera update) is that list's first live node. The dialogue pager, the system channel
(`FUN_801DA51C`) and the scene's record contexts follow it on list 0, then the ambient parts
(list 1) and the placements (list 2) - a RAM walk of the lists in `town01`'s opening. So a record
reads the player as this frame left it: the spin on Vahn's hand-raise (`AD F8 08`) sees the end
latch the frame record 46 lands its last step and binds record 47 on that frame (vsync `1558`).
The port runs the player's step, settle, motion test and clip tick ahead of the field scripts in
the same order, and a record's poke or seat of a scene clip binds and steps it the frame it is
made (the op calls the consumer). The poke of the idle base that ends the hand-lowering binds the
party clip at cursor `0` on the poke frame, as retail's `+0x5E = 2`, `+0x68 = 0` at vsync `1628`.
The opening's three beats then hold `38`, `34` and `36` vsyncs on both.

A helper record's shot frames through the follow arm (`camera_view::field_follow_view`), which
for a follow shot folds a negative eye depth into its magnitude. Under a scripted shot it keeps
the sign, as GTE `TR` does: the same window shot glides the depth through zero, the lens passing
through the wall to the sky.

### The op `0x4C 0x12` tint (op `0x4C 0x12`) + the effect colour (op `0x34` sub-0)

Two script ops change colour over time in a cutscene, and they are easy to confuse:

| Op | What it drives | Neutral | Who reads it |
|---|---|---|---|
| `4C 12 r g b ramp_lo ramp_hi` | the tint bytes `DAT_8007BCB8/B9/BA` | `0x80` | only the fog particle update - **not a screen fade** |
| `34 op0 r g b ramp_lo ramp_hi` (sub-0) | a colour-tween actor that pushes one full-screen semi-transparent quad per frame | `0xFF` | the GPU, through `FUN_80024EE4` |

**Op `0x4C 0x12`** (7 bytes) sets the tint, optionally ramped over `LE_u16(ramp)` frames by the
slot-job spawner `FUN_8003C5F0`. Every field scene's `P1[0]` entry script carries the arrival
arm of the `0x52F`/`0x530`/`0x531` handshake (see
[`script-vm/flag-actor-lists.md`](script-vm/flag-actor-lists.md#the-0x5270x531-scene-transition-scratch-band)) -
`4C 12 00 00 00 00 00` (instant) then `4C 12 80 80 80 44 00` (ramp to neutral over 68 frames) -
and the departure arm ramps it to `0` over 46.

A disc-wide reference scan (`find-gp-relative-refs.py --va` over SCUS, every based overlay and
every PROT entry) finds one reader of the three bytes: the fog particle update `FUN_8003F3FC`
(`lbu 0x9A0(gp)` at `0x8003F558`, `0x8003F588`, `0x8003F5B8`), which folds it into each sheet's
colour. Every other site is the op's own store / ramp start (`0x801E0CF0..0x801E0D58`) or a
reset (`FUN_8003AEB0`, `FUN_801D6704`). The `retona_field_card_boot` state agrees: caught
mid-arrival with the word at `27`, its frame shows the cave at full brightness and only the fog
sheets dim. So the arrival arm fades the fog in, and neither host multiplies the frame by it.

Engine model: [`fade::SceneTintRamp`](../../crates/engine-system/src/fade.rs) (normalized,
`1.0` = neutral) in `World::presentation.tint`, stepped per `World::tick`, read by
`World::fog_render_step` (and by the non-retail volumetric fog, so the two fade together). It
persists across scene changes. New Game arms the handshake (`World::begin_new_game` sets sysflag
`0x52F`), and the engine runs the entry script's load-frame slice at prologue entry
(`World::pre_run_entry_script`).

**Op `0x34` sub-0** (7 bytes; the arm at `0x801E1FB0` inside `FUN_801DE840` is a Ghidra-promoted
intra-function label, not a separate function) ramps the effect colour toward the operand RGB
over the trailing word's frame count. The opening timeline drives it in the crawl gaps:
`34 05 00 00 00 D2 00`, `34 01 FF FF FF 00 00`, `34 01 FF FF FF 78 00` (up over 120 frames);
the timeline's first op (`34 05 FF FF FF 00 00`, instant neutral) is a colour *reset*, not a
white flash. An **all-zero target clears the effect** rather than ramping to black
([below](#the-arm-is-a-pair-and-the-sub-op-byte-carries-both-selectors)) - consistent with the
retail cold-boot capture, which holds the lit villager tableau across the span of the
timeline's `34 01 00 00 00 28 00` → `34 05 FF FF FF 5A 00` pair.

Engine model: a pool colour tween per spawn (`World::spawn_colour_tween`, stepped by
`World::tick_handler_actors`), read back as this frame's `World::screen_tint_pushes` and kept
out of `scene_screen_tint`. Disc-gated `opening_fade_from_black` pins it against the real
`opdeene` bytecode, and `field_screen_effect_op34` pins the template and the push beats against
the capture below.

#### What the beat looks like, measured

A live capture of one retail beat - an overworld state walked through a town portal, so the
destination scene's entry fade-from-black runs - with breakpoints on the spawner, the per-frame
step and the draw
([`autorun_w1a_tint_beat.lua`](../../scripts/pcsx-redux/autorun_w1a_tint_beat.lua)):

- **The spawn is the op `0x34` sub-0 arm.** `FUN_801DE2B0` is entered once in the beat with
  `ra = 0x801DFEF0`, the instruction after the second of the two `jal 0x801DE2B0` sites inside
  `FUN_801DE840`. Its 13-halfword template reads `kind = 2`, `duration = 57`, start RGB
  `(0, 0, 0)`, end RGB `(255, 255, 255)`, `delay = 0`, `hold = 0xFFFF` - fade **up from black
  over fifty-seven frames, then hold forever**.
- **The step runs on one actor.** `FUN_801DDC20` is entered with the same `a0` every time, its
  clock climbing by one per vsync (the breakpoint fires every third vsync with a frame delta of
  three) from `0` to `57`, where it stays - `delay + duration`, then the hold-forever sentinel.
  The actor's selectors read `+0xD2 = 2` (blend) and `+0xD6 = 0` (kind) throughout.
- **The observable is the push.** `FUN_80024EE4` is called once per step with `a0 = 0` (the
  ordering-table bucket), `a1 = 2` (the ABR equation) and a grey packed colour climbing
  `0x000000 -> 0x0D0D0D -> 0x1A1A1A -> ... -> 0xFFFFFF` in steps near `13`, reaching neutral at
  the frame the clock reaches `57` and repeating neutral while the tween holds. Walking back out
  of the scene runs the mirror envelope with `a0 = 1`, the packed colour falling from `0xE5E5E5`
  toward black in steps near `17`.
- **The global tint is not involved.** `DAT_8007BCB8/B9/BA` reads neutral `0x80` on every vsync
  of the capture.

The beat is a `(a0, a1, packed)` triple per frame, which is the shape of the port's
[`ScreenTintPush`](../../crates/engine-field/src/actor_colour_tween.rs) triples emitted by
[`step_colour_tween`]. Both arguments are live selectors, not constants a scalar fade factor
could stand in for.

##### What the three arguments are, and what draws them

`FUN_80024EE4` builds **one** primitive pair: a semi-transparent `POLY_F4` (`GP0 0x2B`) over the
scratchpad display rect (`0x80024F68..0x80024F98`), plus the `GP0(0xE1)` draw-mode packet that
precedes it.

| arg | actor field | what it is |
|---|---|---|
| `a0` | `+0xD6` | the **ordering-table bucket**; floored at `0` (`bgez s1`, `0x80024F00`), capped at `OT_len - 1`, then `AddPrim(OT + a0*4, ..)` twice |
| `a1` | `+0xD2` | the **ABR equation**: `(a1 << 5) \| 0xE` is the draw-mode word, whose bits 5..6 are the semi-transparency mode. `2` = `B - F` (darken), `1` = `B + F` (brighten) |
| `a2` | packed tween colour | a **GP0 colour word** - red in bits 0..7 - masked to 24 bits under the `0x2B` command byte at `0x80024F54` |

The port names `a0` `ScreenTintPush::kind`, after the spawner argument it arrives on; it is the
OT bucket, not a quad family.

Both hosts composite the frame's pushes through one emitter - `World::screen_tint_push_args`
into `legaia_render_kernels::screen_prim::screen_effect_push_prims`, which applies the floor, the
two-bit mask and the red/blue swap. The page-side consumer is pinned by
`crates/web-play/tests/screen_effect_page_prims.rs` (the `town0e` entry script issues the
instruction), the native call site by the `SIM_PAIRS` row in
`scripts/ci/check-ui-host-drift.py`.

##### A push in front of the text, or behind it

The bucket decides whether a wash dims the text drawn over the scene. Every MES glyph - the
opening crawl included - is linked at `*(0x1F8003F4) + 4`, bucket `1` (`FUN_80036888`,
`0x80036B88..0x80036B98`; the roller `FUN_80037174` adds its clip-window packets at the same
`+4`). The table is cleared with `ClearOTagR` and drawn from its last entry, so bucket `0` draws
after the glyphs.

| Push kind | Sub-op condition | Effect on text |
|---|---|---|
| `0` | `op0 & 4` and not `op0 & 2` (e.g. `34 05`) | washes the crawl with the scene |
| `2`, `8` | `34 01`; `op0 & 2` | draws under the text, which stays at full strength |

A push sharing bucket `1` with the glyphs would be ordered by `AddPrim` sequence, which no
capture has read; the port keeps it under the text.

Both hosts split on that one predicate (`screen_prim::screen_effect_push_prims_split`). The
native window draws the under-text half beneath its overlay text and the other half above it.
The browser play page draws the under-text half in its GL pass, then composites its 2D overlay
canvas into the GL frame and draws the over-text half on top, the window's order. Its older
fallback, washing the canvas's own pixels (`play_text_layer_washes_json`, the PSX ABR equations of
`screen_prim::wash_channel`), runs only on a frame whose over half the GL pass cannot draw: run
beside the composite, it washed the text twice.

##### The arm is a pair, and the sub-op byte carries both selectors

From `0x801DFCD4..0x801DFEF8` in the field overlay, one instruction does up to two spawns:

1. If `_DAT_8007B62C` names a live effect actor, retire it (`+0x10 |= 8`) and spawn a
   **walk-out** whose start RGB is the *previous* target (`_DAT_8007BCCD/CE/CF`, read before
   they are overwritten), end RGB black, and hold **1** - one frame, then it retires itself.
2. Recompute the two selectors from the sub-op byte: the template's `+0x00` blend word
   (`_DAT_8007BCE0`) is `(op0 & 1) != 0 ? 2 : 1`, and the spawner's `a1` push kind
   (`_DAT_8007BCCC`) is `8` when `op0 & 2`, else `0` when `op0 & 4`, else `2`. Latch the operand
   RGB as the new target.
3. An **all-zero target clears the effect**: retail stores zero into `_DAT_8007B62C` and leaves
   without spawning. It is not a ramp to black.
4. Otherwise spawn the **walk-in**, black up to the target, hold `-1`.

One conditional touches the duration: a pure-white target under blend `2` loses an eighth
(`sra v0,s1,3` / `subu s1,s1,v0` at `0x801DFE60`), which is why the captured template reads `57`
where the instruction's own word is `0x41`.

[`step_colour_tween`]: ../../crates/engine-field/src/actor_colour_tween.rs

### Full-scene sepia grade (the gold prologue look)

The prologue legs of the opening render in a **persistent warm gold monochrome** - every 3D
surface is tinted gold while the white narration text stays white. The cold-boot pixel capture
pins its scope: the grade **persists across `opdeene` / `opstati` / `opurud`** and drops for the
full-colour `map01` fly-in and `town01`.

It has two halves, both applied to **loaded assets** rather than per frame:

| Half | What is rewritten | Law | Status |
|---|---|---|---|
| Textures | the CLUT rects `(0, 473, 320, 2)` and `(0, 476, 320, 34)` | `L = max(r,g,b)` → `(L, (L*247) >> 8, L >> 1)`, by four CLUT-cell cyclers | disc data + capture |
| Baked vertex colours | the colour words of every resident TMD | the `4C E6` HSV pair below | disassembly + capture |

**The CLUT law.** The writer is four [mode-3 CLUT-cell
cyclers](field-ambient-fx.md#the-clut-cell-hsv-cycler-the-pulsating-flesh), records 10..13 of
each prologue scene's effect-script bundle (extraction 0748 `opdeene`, 0753 `opstati`, 0763
`opurud`; no other scene carries them). Each sets its HSV adds with op `0x2B` and captures a CLUT
rect with op `0x2C`; the render tail `FUN_80019D50` re-uploads the capture through the HSV pass
on each tick until the part halts, into the packet buffer and out by `LoadImage`, and the last
upload stays in VRAM (in `opstati` and `opurud` the greyers upload on the scene's first frames
and the tinters on the next two or three, then all four halt):

| Records | Op `0x2B` (h, s, v) | Rect captured | Effect |
|---|---|---|---|
| 10, 11 | `(0, -0x400, 0)` | `(0, 473, 320, 2)`, `(0, 476, 320, 34)` | grey: `S` clamps to 0, so every entry becomes `max(r, g, b)` |
| 12, 13 | `(0x38, 0x80, 0)` | the same two rects | tint: captured after the greyers' upload, so the source is already grey |

Composed through the 8-bit HSV pair (`c << 3` in, `>> 3` out), a 5-bit entry `(r, g, b)` ends as

```
L = max(r, g, b)   →   (R, G, B) = (L, (L * 247) >> 8, L >> 1)
```

with the STP bit preserved - `L - 1` on green for `L <= 28`, `L - 2` above. The `s1_newgame_field`
state pins it: the pool holds the four live parts with those HSV registers, the tinters' capture
buffers hold the grey strip, the greyers' hold the disc CLUT, and all 32 grey levels of the
graded strip map onto the law in VRAM. Rows 475, 510 and 511 and every column from 320 keep
their disc colours. The gold look is a **palette-space luminance collapse**: the same texel
indices draw through gold-monochrome palettes.

**The packet colours.** Partition 1 record 0 of `opdeene`, `opstati` and `opurud` issues
field-VM op `4C E6` twice - `4C E6 00 00 00 FF 00 00` then `4C E6 38 00 90 00 E2 FF` - the only
six `4C E6` sites on the disc (`asset field-op-census --only "4C E6"`). The arm calls
`FUN_801D8280`, which walks every resident TMD in `DAT_8007C018[0..=DAT_8007BB38]` and hands
each object to [`FUN_801D5E20`](#fun_801d5e20-rotates-a-meshs-own-colour-words): saturation
`-0x100` first (every baked word greyed at `W = min(max(r, g, b), 0xF8)`, the `0xF8` cap being
`FUN_8001A6C8`'s), then hue `+0x38`, saturation `+0x90`, value `-0x1E`. The second pass starts
from a grey, so a word ends as a function of its `max` alone:

```
V = max(min(max(r, g, b), 0xF8) - 30, 0)   ->   (V, V*246 >> 8, V*112 >> 8)
```

(`FUN_8001A8DC`'s sector-0 arm at hue `0x38`: `f = 238`, `t = V*(256 - (0x90*18 >> 8)) >> 8`,
`p = V*(256 - 0x90) >> 8`.) The retail state `s1_newgame_field` (`opdeene` at field-run) holds
all 18425 baked colour words of its 77 resident TMDs on that curve with none off it, an authored
`0x80` word at `(98, 94, 42)` - `crates/parity/tests/prologue_sepia_retail_capture.rs`.
`G/R` is `246/256` and `B/R` is `112/256`, with a value drop of 30. Only baked-colour rows are
touched: the colour counts at `0x801F26F0` are non-zero for `flags >> 1` in `12..=19` alone
(flags `0x18..=0x27`), so the light-source rows `0x10..=0x17` keep their GTE colour.

In the GP0 draw list this shows as two families of textured prim colour: the runtime-emitted
neutral `0x80,0x80,0x80` (the ground tile kernel's quads, gold purely through their collapsed
CLUT) and the amber family (the loaded TMDs' rewritten words).

**What the grade is not.**

- **Not a depth cue.** Walking every render node (the seven list heads at `0x8007C34C..`) across
  the whole opening, node `+0x78` (`IR0`, the DPCS blend factor `FUN_8002735C` loads per node,
  far colour packed at `+0x74` → GTE cr21-23) holds **0** on every node at every beat; the only
  non-zero sightings are momentary `far = black, IR0 = 0x1000` fades on vignette/text actors.
- **Not a script-set ambient or far colour.** The `opdeene` MAN carries no ambient op
  (`0x4C 0x8A`), no far-colour op (`0x4C 0x81`) and no per-actor depth-cue op `0x0C` in its
  motion-VM section. The GTE back/ambient colour `DAT_8007B788` is `0x00202020` in `opdeene` vs
  `0x00FFFFFF` in `town01` (`FUN_80043390`); it reaches only the light-source rows.
- **Not a dedicated CLUT loop.** No routine computes the law directly; a signature scan for
  it (a `max`, a `>>1` blue) finds nothing because it is two passes of the general HSV
  re-tint `FUN_80019D50`, data-driven by the effect scripts above.

**Engine port.** The engine runs the four cyclers as retail does, so its software VRAM holds the
rewritten rows once their uploads land
([the chained capture](field-ambient-fx.md#a-capture-reads-the-rows-another-part-recoloured)),
and it applies the law in the mesh shaders as well - equivalent, because a 4/8bpp texel *is* a
palette entry, and idempotent over the rewritten rows, whose `max` channel is the disc entry's.
[`Renderer::set_palette_grade`](../../crates/engine-render/src/renderer/state.rs) arms the
**palette-collapse mode** (`palette_law_word` / `palette_collapse_prim` in
[`shaders.rs`](../../crates/engine-render/src/shaders.rs), CPU mirrors + lockstep tests in
[`psx_light.rs`](../../crates/engine-render/src/psx_light.rs)):

- each decoded texel word goes through the 5-bit law;
- each non-neutral packet colour takes the `4C E6` curve of its `max` (`prologue_sepia_word`;
  the page shader carries the twin);
- a runtime-emitted packet keeps its colour: the draw-kind-4 sprite and default arms build their
  words at draw time from the node's `+0xA0` block, after the rewrite and outside the resident
  TMDs it walks, so their meshes carry `TSB_RUNTIME_PACKET_BIT` (`0x0800`) and both shaders skip
  the packet half for them (the caption quads' `0x7F7F7F` word drew amber without it);
- exact-neutral words stay neutral (the ground tile kernel's runtime word);
- the view-depth cue ramp is inert;
- the law reaches only a 4/8bpp prim whose CLUT base sits inside the two cycler rects
  (`palette_law_reaches`).

[`World::scene_color_grade`](../../crates/engine-core/src/world/narration.rs) owns the scene
gate (`opdeene` / `opstati` / `opurud`, `None` elsewhere), guarded by
`scene_color_grade_only_on_the_prologue_cutscene`; `play-window` stages the mode whenever the
grade is active. With the mode off (every interactive scene) all shader paths are bit-identical
to the multiply-grade render, and the text/UI overlays keep their own shaders, so the narration
stays white. Pixel-verified on the villager tableau against a matched-region retail capture of
the same beat: the ground lands at `G/R 0.890` / `B/R 0.46..0.48` (retail `0.890` / `0.471`).

`apply_grade`'s pixel multiply and the
[`fade::DepthCueRamp`](../../crates/engine-system/src/fade.rs) view-depth ramp
(`Renderer::set_depth_cue_ramp`) still exist and are staged by the host, but the palette mode
bypasses both while active.

**Known residual: far geometry reads brighter.** On the villager-tableau region the far
geometry (spires / wings) measures retail `B/R ≈ 0.15..0.16` / brightness `~51` against the
engine's `B/R ≈ 0.27` / `~80`. This is not a missing palette or depth law. A far prim drawn with
a baked amber packet lands `B/R ≈ 0.44 × 0.44 ≈ 0.19` on both sides; the engine's excess is
un-darkened **neutral** packets in the sampled region:

- Lit-descriptor prims (rows 0/1 of `DAT_8007326C`, `byte1 = 0`, no baked colour block) are fed
  neutral `0x80` by the mesh builder (`prim.colors...unwrap_or([128,128,128])` in
  `crates/tmd/src/mesh/{color,vram}.rs`), so `palette_collapse_prim`'s neutral guard leaves them
  un-graded.
- The same guard leaves an authored word of exactly `(0x80, 0x80, 0x80)` neutral, which retail's
  rewrite takes to `(98, 94, 42)`; the renderer cannot tell the two apart at the shader.
- Retail draws those lit prims as [light-source rows](renderer.md#the-light-source-rows):
  `NCCS` / `NCCT` against the GTE back colour, which the per-prim dispatcher `FUN_80043390`
  loads from `_DAT_8007B788` (`ctc2` to `RBK`/`GBK`/`BBK` at `0x80043464..0x8004346C`).
  `opdeene`'s `0x00202020` is unusually dim, which is why the prologue shows the gap, and the
  port's lack of distance culling widens the sampled far region.

Both play hosts shade light-source rows through `engine-field::field_lit_mesh` (over
`render-kernels::field_light`), replacing the builder's neutral `0x80`; the engine figures above are
those prims at the neutral packet.

## Rim Elm's day before the hunt

After the naming, `town01`'s story beats run in a fixed order, each one a partition-2 record
gated on the system flags the one before it raised. The order is the script's, so a port that
plays them out of turn has a bug in the gate, not a choice:

| Beat | Record | Starts on | Raises |
|---|---|---|---|
| The Elder at the Genesis Tree | `P2[3]` | the opening chain's walk-on trigger | `0x225` |
| Mei finds Vahn below the garden gate | `P2[4]` | the walk-on band at `(18..22, 26)` / `(18, 24..25)` | `0x226` |
| The measuring at Vahn's house | `P2[5]` | Vahn's front door, `P0[29]` (`44 5E` while `0x226` is up and `0x227` is not) | `0x227` |
| The hunters' return | `P2[6]` | Tetsu's talk, `P1[10]` (`44 5F` on "Nothing in particular" once `0x20C` is up) | `0x22E` |

Stepping out of the house after the measuring starts nothing. `P2[6]` opens on two gates of its
own, `0x227` and `0x20B` (Tetsu's spar, set as his third answer starts it), and its only spawner
is Tetsu's talk, gated on `0x20C`. The spar's return raises `0x20C` only when `0x227` is already
up (`72 27 05 00` / `26 04 00` / `52 0C` at `P1[10]` `+0x7FB`), so the beat waits for a spar
fought after the measuring. Retail agrees: the `v0_1_pre_battle_tetsu` state stands outside the
house with `0x227` set and `0x22E` clear.

A spar fought before the measuring leaves `0x20B` up and `0x20C` down, and Tetsu's third answer
then only says there is nothing more to learn: nothing on the disc raises `0x20C` again, so
retail can never leave Rim Elm. The port's Tetsu spar order fix lets that spar count; see
[`field-sequence-breaks.md`](../reference/glitches/field-sequence-breaks.md#sparring-with-tetsu-before-the-measuring).

Two of the beats lean on ops the port has to get exactly right:

- `P2[4]` opens Mei's front door (`P0[1]`) as she walks out and closes it behind her with
  `CC 01 A0 00 05 00` (skip the `JmpRel` while the door's `+0x10` bit 0 is up),
  `CC 01 8C 18 00` (close only once its clip cursor `+0x68` is off zero) and the reverse swing.
  See [`script-vm-menuctrl.md`](script-vm-menuctrl.md#0x4c-nibble-a---skip-on-a-flag-bit).
- `P2[5]` seats Mei inside with `CC 46 51 62 8E 01 3E`, whose floor re-sample stands her on the
  house floor rather than at the height she had at her own door.

The garden's blackboard (`P1[51]`, the panoramic map) is a talk that leaves the field view: it
raises the screen tint, waits on the staged mode switch (`4C 53`), seats the player and the
villagers off the map for the overview, and on "Forget it" switches back (`4C 54`) and re-seats
everyone. The talk parks on both polls; see
[`script-vm-menuctrl.md`](script-vm-menuctrl.md#0x4c-nibble-0x500x5f---the-five-sub-op-table).

## Field-to-battle transition (the battle-intro overlay)

The full-screen effect between a field encounter trigger and the battle scene - the screen
shatters or swirls into battle - is its own overlay, **PROT 0979** (`field_battle_intro`, slot-A
base `0x801CE818`). It is identified statically by its head strings `efect init` /
`battle bgm %d` (`0x801CE854`) / `brule.xxx` (`0x801CE864`); see
[`static-overlay-pipeline.md`](../tooling/static-overlay-pipeline.md). It shares the slot-A
window with the STR player but is a distinct disc entry (own content `0x4000`; the static
footprint over-reads into the dance overlay 0980 past `+0x4000`).

```mermaid
flowchart TD
    I["init FUN_801CE8CC:<br/>pick style, set duration,<br/>capture field frame,<br/>game mode 9"] --> T["tick FUN_801CF5BC<br/>once per frame"]
    T --> PH["phase counter 0, 1, 2:<br/>start SFX + BGM level,<br/>battle mesh assembly,<br/>battle BGM + scene bundle"]
    T --> E["style emitter 0..4<br/>+ per-style fade"]
    T --> R{"timer at duration and<br/>ready bits == 3?"}
    R -->|no| T
    R -->|yes| B["game mode 0x14:<br/>enter battle"]
```

### Transition tick + battle handoff - `FUN_801CF5BC`

The per-frame driver. A **phase counter** at `actor+0x22` sequences the handoff:

| Phase | Work |
|---:|---|
| 0 | battle-start sound + BGM level re-apply (below) |
| 1 | battle-mesh assembly (`FUN_80052770`) |
| 2 | load the battle BGM (`func_0x800567A8("battle bgm %d", id)`) and the battle-scene bundle (`func_0x8001FC00(0x36F + id, ...)`) |

Phase 0 makes two audio moves:

- It stores the battle-start cue id as a halfword **directly into `_DAT_8007B6D8`** - slot 0 of
  the 4-slot pending SFX ring the battle funnel `FUN_8004FE5C` appends into - bypassing the
  funnel, so the value is already in resolved ring-id space (= the static SFX descriptor index
  for sub-`0x64` ids; both are populated category-0 descriptors). The id is `0x1F` plain, or
  `0x4D` when the per-battle flags byte `DAT_8007BD60` has bit `0x80` up (the `battle_id == -1`
  pre-arm) or a scripted battle id `> 0` is already set. The plain store sits in the branch
  delay slot, so the flagged value **overwrites** it with no ring-counter bump.
- For a non-negative battle id only, it calls
  `FUN_80062004(DAT_80070536, _DAT_8007B910 << 15 >> 16, 100)` -
  `SsSeqSetVol(voice, ch 0, vol, ramp)` via `FUN_80061EDC` - re-applying the live audio level
  (halved into libsnd's `0..0x7F`) to the field-BGM voice over a 100-tick ramp. `DAT_80070536`
  is not a cue id: it is `0x8007052C + 0xA`, byte `+0xA` of the field-BGM sound-source actor -
  the bound voice id `FUN_80026478` keys on - runtime-written when the field track attaches (the
  static SCUS image holds `0`).

A parallel spin/camera timer `actor+0x1a` counts display frames (`+= DAT_1F800393`) against the
total duration `DAT_801D2458`: near the end it raises the ready bits `actor+0x2a |= 1` / `2`
(at `- 0x1E` / `- 6`), and at completion (`actor+0x2a == 3`) it writes the game-mode handoff
**`_DAT_8007B83C = 0x14`** (enter battle).

Two switches drive the visuals. A **style selector `DAT_801D2460` (0..=4)** dispatches to one of
five per-frame emitters through the jump table at `0x801CE890`; a second switch, table at
`0x801CE8A8`, applies a per-style screen fade `func_0x80024EE4(2, blend, level*0x10101)`, the
fade `level` ramped from the `actor+0x1a`-vs-`DAT_801D2458` remaining-time delta (a different
slope and threshold per style). Both run with `sp` swapped onto the scratchpad at `0x1F800310`.

The function is a 1528-byte body ending on `jr ra` at `0x801CFBAC`; full phase/BGM detail is in
the `FUN_801CF5BC` row of [`functions.md`](../reference/functions.md).
`see ghidra/scripts/funcs/overlay_field_battle_intro_801cf5bc.txt`.

**Port.** This state machine is the encounter session's `Transition` phase:
`legaia_render_kernels::battle_intro_transition::tick_transition`, driven once per frame by
`legaia_engine_core::World::tick_encounter`. The style and fade switches are
`render-kernels::battle_intro_styles::{IntroStyle, intro_fade}`.

| Effect | Engine handling |
|---|---|
| phase-2 `LoadBattleBgm` | nothing: retail's phase 2 prints `battle bgm %d` and reads the bundle. The track attaches at completion ([timeline](audio/bgm-scene-entry.md#the-battle-music-timeline)) |
| phase-0 `SetAudioCue` | pushed to `World::audio.battle_sfx_cues`, the queue both hosts drain into their SFX scheduler each frame; the last cue of the tick (retail's slot-0 overwrite) plays on the spin's first frame |
| `ReapplyBgmLevel` | a no-op: the BGM director already plays at its configured level and the world models no field-mode duck |
| mesh assembly, bundle read, load waits | surfaced on `World::battle.intro_effects` for a host that owns those reads |

The init's list rebuild also stands every field placement still for the window: no placement driver `FUN_8003BC08`, so no ambient stream and none of its `rand()` draws (`World::battle_intro_owns_frame`). The fight opens on the seed the intro's seeding left.

### Per-style emitters (render-track GTE/GPU)

Each style builds primitives into the ordering-table cursor `_DAT_1F8003A0`, transforms
vertices through the GTE (`FUN_80026988` RotMatrix, `FUN_8005BAC8` RotTransPers-class,
`FUN_8003D2C4` / `FUN_8003D344` / `FUN_8003D1A4` primitive helpers) and screen-clips before
linking. Every style is an **(init, tick)** pair:

| `DAT_801D2460` | Look | Init | Tick | Sub-emitter | Working set |
|---:|---|---|---|---|---|
| 0 | scatter | `FUN_801CFBB4` | `FUN_801CFDA0` | - | one `0xDC00` block: 1280 records of `0x2C` |
| 1 | spin-up | `FUN_801D0164` | `FUN_801D0370` | `FUN_801D1CFC` | the same shape as style 0 |
| 2 | tile shatter | `FUN_801D081C` | `FUN_801D0D24` | `FUN_801D0E54` | `0x908` corner grid + `0x5C00` tile records |
| 3 | curtain | - | `FUN_801D11D0` | `FUN_801CF1B0`, `FUN_801D1D9C` | the static descriptor table at `0x801D1EC4` |
| 4 | swirl | `FUN_801D1564` | `FUN_801D1888` | `FUN_801D1A20` | `0x100` + `0x6300` + `0x18C0` |

Any allocation failure bumps the error counter `_DAT_8007B828` by ten.

**Port.** The per-record simulation each style runs - seeding, gating, integration - is in
`legaia-engine-vm`: `battle_intro_particles` (the two seeders), `battle_intro_styles` (styles 0,
1, 3), `battle_intro_tiles` (style 2), `battle_intro_swirl` (style 4). All five styles **draw**
through the engine's screen-overlay path; the packet builders are in `render-kernels::battle_intro`
(`emit_particle_field`, `emit_tile`, `intro_quad_to_screen`, `emit_swirl_band`,
`emit_spinup_ring`). The particle fields, the tile shatter and the early swirl are held to
retail by the [kernel differential](../tooling/retail-kernel-differential.md), packet for packet:
a tile past progress `0` fades toward black by its progress on the dispatcher's depth-cue bank,
as retail's does. The late-phase swirl hands the band to the shatter renderer, which draws each
quad as its two triangles, spun about their own centroids and pushed apart; the port runs the band
through the same shatter kernel (`render-kernels::shatter`) with no deformation row, which the call
stages none of (inference from its arguments, not yet held by the differential). The swirl film
reads `.663` at its best pairing (`.641` when the port turned whole quads about the origin). The
spin-up ring models only the case-0 annulus of the multi-shape generator `FUN_80028158`.

#### Which style a battle gets

The style is chosen inside the overlay, by the style-selection block of the transition init
`FUN_801CE8CC` (`0x801CE97C`..`0x801CEB38`). The entry is `0x801CE8CC`:
`0x801CE8C0..0x801CE8C8` are three data words. Inputs are the battle flags byte `DAT_8007BD60`
bit `0x80`, the resolved formation cell's first monster id `DAT_8007BD0C`, and - for two arms -
the current map/scene index `DAT_80084540`.

The default is style 2, so an ordinary random encounter shatters; style 3 is reached by three
formations and style 4 by one. Two of the eleven stores are delay-slot stores that land on both
arms of their branch, which is why the flags-set path defaults to style 1 rather than the
initial style 2. Port: `render-kernels::battle_intro_styles::select_intro_style`, whose doc comment
carries the full override table in retail's evaluation order.

`FUN_801D1CD4` is an inert stub - it writes a 12-byte local (`0, 0, 0x7D0, 0, 0, 0`) that never
escapes, then returns. `see ghidra/scripts/funcs/overlay_field_battle_intro_<addr>.txt` for each.

#### How long a transition runs (`DAT_801D2458`)

The same init block seeds the duration two instructions before the style switch:
`addiu v0,zero,0x84` / `sw v0,0x2458(v1)` at `0x801CED14` / `0x801CED2C`, then
`sltiu v0,a0,0x5` on `DAT_801D2460`. **Every style runs 132 display frames** except the swirl,
whose jump-table arm (slot `4` of the table at `0x801CE840`, body `0x801CEFEC`) re-stores `0xFC`
at `0x801CEFF4` / `0x801CEFFC` - **252 frames**. Both stores are read off the overlay image's
instruction words (the decompiler's rendering of the init reaches past the dumped window). Port:
`render-kernels::battle_intro_styles::intro_duration_frames`.

That number is the denominator of everything time-shaped in the transition: each
`INTRO_FADE_RAMPS` entry is a *lead* before it (the longest is the curtain's `0x40`, so `0x84`
starts every fade at or after the midpoint), the ready bits are raised at `- 0x1E` / `- 6`, and
the tile shatter's spawn gate is measured against it.

The shatter makes a wrong duration visible. Its records hold at their seeded pose until
`delay < elapsed * 0x3C`, and `delay` is `rand() % 5000`, so the last record starts around frame
**84**. A transition shorter than that leaves part of the grid parked for its whole length; one
shorter than ~20 frames leaves all of it parked, which draws as a whitening fade over a
statically re-tiled screen. The signature is a per-frame primitive bounding box that never
leaves the seeded sheet's rect (`[0,-4]..[320,252]`, the projection of the `17 x 17` lattice at
view z `0x800`); a working transition's box grows past it on all four sides within the first two
dozen frames and its primitive count decays as records retire. `engine-render`'s
`the_tile_sheet_breaks_apart_over_a_retail_length_transition` pins that.

A degenerate seeder RNG parks the grid the same way: the delays come from 256 consecutive draws,
so a generator that converges hands every record the same delay (an LCG with an even multiplier
walks its state to a fixed point within a handful of draws). The seeders' `jal 0x80056798` is
BIOS `rand()` on the one kernel seed word `0x80009010`, and so are the port's: the seeders'
environment (`render-kernels::battle_intro_particles::IntroEnv`, shared by every host) draws
`IntroRng`, the BIOS step over a lent copy of `World::rng_state`, and its trig and root are
retail's (the bearing `FUN_80019B28`, the root `FUN_8005AF0C`, `_DAT_8007B7F8` the cosine and
`_DAT_8007B81C` the sine). With the same draws the four seeders' grids are retail's byte for byte.

#### The init's draws

Only the init draws, and only through its seeder: the scatter (`FUN_801CFBB4`), curtain and
swirl seeders make no `rand()` call, the spin-up seeder `FUN_801D0164` one per cell (`32 x 40`),
and the tile seeder `FUN_801D081C` two per interior corner (`15 x 15`) plus one per tile
(`16 x 16`) on sub-styles `0` and `1`. A capture of a walked kor encounter
(`scripts/pcsx-redux/autorun_battle_intro_rand.lua`, tile shatter at sub-style `0`) counts 706
calls between the init's entry and its return, reads the seed word `0x09632944` before and
`0x0D59BDA2` after (the BIOS step applied 706 times), and counts none from there to the battle
mode. The tile records it dumps at the init's return carry all 256 seeded delays (`+0x0A`) equal to
`rand() % 5000` over that stream past the 450 corner draws. The port takes the same segment of its one stream: on the transition's first frame the
world records `BattleState::intro_rand_state` and steps `World::rng_state` past
`battle_intro_styles::intro_seeder_draws`, and the host's emitter replays the draws from the
recorded word.

#### The transition owns the whole frame

Nothing else is drawn while it runs. The init routine's last act is `addiu v0,zero,9` /
`sh v0,-0x47c4(v1)` at `0x801CF180` / `0x801CF188` - **`_DAT_8007B83C = 9`**, the "efect" game
mode - so the field's mode-3 renderer does not run again until the completion arm writes `0x14`.

The field's last frame is captured once, at init: `DrawSync`, a `MoveImage` of the drawn frame
into the other display buffer, a `StoreImage` readback, an OR of the STP bit over every pixel,
then a `LoadImage` into the texture page at VRAM `(320, 256)` plus three `ClearImage` calls
blanking the borders. From there every visible pixel is a transition primitive sampling that
page.

So the base colour the styles compose onto is **black**, not the field. A particle packet is
semi-transparent on a page whose ABR is `1` (`B + F`), so a record still at its rest pose
reproduces its captured patch exactly only over a cleared frame; every patch that flies away
leaves the base colour behind it. Rendering the live field underneath gets both halves wrong:
the rest-pose patches read at double brightness, and the window's tail shows a still-animating
field once the last particle has expired.

The port composites the transition's screen primitives over a live scene
(`RenderTarget::SceneWithScreenPrims`), so it emits `render-kernels::battle_intro::backdrop_prim` -
an opaque display-rect quad at the farthest OT bucket - on **every** frame of the window to
stand in for the cleared frame.

Nothing clears the display buffer between the transition's frames, though, so a style that
draws no full-rect quad of its own draws over the frames before it. The spin-up field
(`FUN_801D0370`) arms no wash: its particles stay opaque at rest, and once a delay expires the
patch adds (`B + F`) wherever it flies, so the field stays up behind the confetti and the patches
crowding the centre add up to a white burst. That is what the retail film of `vozz`'s Viguro pair
(`3E FF 0A`, row `10`: flags bit `0x80`, monster `0x4A`, the selector's spin-up arm) shows;
composed from scratch over the backdrop, the port opened a black hole in the field instead. The
port keeps a CPU model of the display for this style, as it does for the curtain
(`BattleIntro::update_spinup_display`, drawn back as the trail quads): seeded from the capture,
uploaded under each frame's particles, and each frame's particles and ring rasterised into it
(`screen_prim_raster::rasterize_onto_15bpp`). Retail double-buffers the display, and so does the
model: it keeps both buffers and each drawn frame lands in the one two frames back, so a buffer
takes every second frame's particles. One buffer stepped every frame doubles what the additive
patches pile up.

The spin-up also runs at step `3`: a PCSX-Redux run of the style (the scatter film's exit state,
its selector inputs written on the first frame) reads entity clocks `0, 2, 6, 9, 12, ...`. Its
particle kernel integrates once per call, so the call cadence shapes the field: one call per clock
unit put the additive patches `53` px out on average at clock `36`, colour `88`, where retail's
ordering table holds them at `31..39` px, colour `115..117`. The port draws it as the scatter
does, one call every three units (`BattleIntro::advance_to`), which lands on those packets. Grade
`capture`. The init's two spin-up parts (`0x801D20F0` / `0x801D2134`) already draw through the
part runtime: their `+0x54` / `+0xB6` follow the same run's tick log value for value, and the disc
they draw matches the radial profile of retail's `GT3` packets (each quad cut into sixteen on
texture bank `3`).

The scatter field (`FUN_801CFDA0`, the selector's arm for slot-0 monsters `0x4C`, `0x88` and
`0xB3`) runs on the same display and differs by its wash: from the second frame on (entity clock
`+0x1A` non-zero) it arms `func_0x8004695C(0x101010)` (`0x801CFE1C..0x801CFE24`), which the
frame driver drains as a subtractive full-screen quad in the farthest OT bucket, ahead of every
particle. A patch at rest is opaque and redraws its own cell, so the field that has not peeled
off holds; where a patch has flown, the field fades out, and each flying patch leaves a fading
trail. The drain scales the colour by the frame step, which the same body floors at `3`
(`sw v0,-0x4628(v1)` at `0x801CFE00`), and lands on the buffer the frame draws into: two levels
times the step every other frame, one 5-bit level a vsync on the displayed pixel. The port runs
this style on the spin-up's display model and takes two levels a clock unit
(`2 * SCATTER_DISPLAY_DECAY_5`) off the buffer a frame draws into before the frame's particles
land; composed over the backdrop, every departed patch opened black at once.

A PCSX-Redux film of formation `[136]` (slot-0 monster `0x88`) from `retona_field_card_boot`,
made with the harvester's `LEGAIA_INTRO_SHOTS` (a screenshot every vsync from the field exit,
the frame step and floor beside it, and a state at the exit), reads step `3` and floor `3`
through the style and the display changing every third vsync. A vacated pixel reads `31, 31,
25, 25, 19, 19` on consecutive frames: six levels a buffer every two frames, the pairs the
two-buffer model reproduces. Grade `capture`.

The port draws the style on retail's cadence and blend. `BattleIntro::advance_to` steps it on
the multiples of three its clock passes, at step `3` (`SCATTER_FRAME_STEP`), so the display
model lands a frame's patches once every three units as retail's buffers do; stepped once a
unit, every patch smeared a continuous trail. A moved patch is a semi-transparent packet and
adds wherever it lands: the init ORs the mask bit over every pixel of its readback
(`0x801CEBF8..0x801CEC30`), whatever the display held. On a walked `map03` fight filmed under
each style ([below](#one-fight-under-every-style)), the field brightens to yellow-green where its
patches cross, on retail and in the port.

The engine side of the film is the retail-compare child for `retona_field_card_boot` run with
`--battle 11` (the row the harvester's `LEGAIA_WANT=136` rolled), `--screenshot-every 1` and
`LEGAIA_BATTLE_ARM_TICK=120`, so the fight is armed out of a field the window has drawn.

A host redraws more often than the scatter steps, and the display model must not move on the
redraws between steps: the model already holds the last step's patches, which the host draws live
over the uploaded page, so re-uploading it on a redraw added every patch and the starburst twice on
two frames in three (`BattleIntro::update_spinup_display` leaves the page alone until the next
step). The model's rasteriser follows the GPU's top-left fill rule, so a quad's diagonal and the
edge two fan quads share take one additive layer, not two. With both, the scatter film reads `.629`
at zero lag and `.687` at its best pairing (`.535` / `.589` before). Grade `capture`: the CPU
model, run over a retail frame's own packets and the buffer that frame drew over (a PCSX-Redux
state every vsync and its ordering table), lands within about one 5-bit level of the buffer the
frame left, radius by radius from the starburst's centre.

#### The mode-8 window

The transition does not start on the frame the encounter stores game mode `8`. The mode table's
row `8` (`0x8007078C + 8 * 0x18`) names the handler `FUN_80025E68`, which copies the intro overlay
out of its RAM cache (`efect MemCopy`, `gp+0x780 == 2`) or loads it (`efect OverLoad`), polls the
CD stream (`FUN_8003DE7C(0)`) and calls the init; the init's last store is mode `9`, and the
transition entity first ticks on that frame. The init's work is the window's length: its capture
`DrawSync` / `StoreImage` and the loop ORing the mask bit over all `320 x 240` pixels of the
readback (`0x801CEBF8..0x801CEC30`) run about four vsyncs on the film of formation `[136]`. A
PCSX-Redux trace from the exit state reads the handler one vsync after the mode-`8` store, the
pixel loop over the next three and a half, and the entity's first tick five vsyncs after the store,
in the vsync the init stores mode `9`. The main loop also holds the handler while a CD read is in
flight (`FUN_8003DE7C`'s poll at `0x800161C0`), which lengthens the window on a scene whose stream
is still busy; the films of the two `retona` intros and the Queen Bee ambush read none.

The world holds the encounter session for that window before its first transition tick
(`World::tick_encounter`): six ticks, the span the encounter jolt's capture measures
(`ENCOUNTER_JOLT_VSYNCS`), with the countdown and the entity both still and the field drawing its
last frame. The CD-read hold is not modelled. Matched on the radial brightness profile of the
starburst, the engine film then runs about thirteen vsyncs ahead of retail's, six fewer than
without the window; about three of those are the frame retail's double-buffered display shows a
draw after the tick that built it, and the starburst's halo, larger and brighter in the engine at
the same transition clock, accounts for most of the rest of the profile fit.

A walked roll does not store mode `8` on its own frame. `FUN_801D9E1C`'s success advances the
encounter SM's state (`0x801DA2A0..0x801DA2AC`) and keeps the formation record at `+0x94`; the
next frame's state-`1` arm of `FUN_801DA51C` copies the formation into `0x8007BD0C`, raises the
jolt (`0x801DA70C..0x801DA718`) and stores mode `8` (`0x801DA724`). The mode-`8` handler runs on
the frame after that. A per-vsync PCSX-Redux log of a walked `teien` fight reads the order
against the first vsync showing mode `8` (`T`): the field sequence stopped at `T + 4`, mode `9`
at `T + 8`, the battle-start cue's voices at `T + 10`, mode `0x14` at `T + 141`; the window is
longer than the six-vsync minimum there, the state loaded eleven vsyncs before the roll. So a
walked roll leads the load window by two ticks (`INTRO_STORE_LEAD_TICKS`): the roll's, and the
store's, on which the jolt starts. Both are game frames, so the store lands a whole frame step after
the roll: `karisto_sol_pre_encounter`, a world-map roll at step `3` through the same reader, rolls on
vsync `36`, reads mode `8` from `39` and stores the battle-start cue on `46`, which the port matches
by counting the lead on fired game ticks only. On the window's minimum the port then keys the field off at
`T + 3`, ticks the entity first at `T + 7` and attaches the battle theme at `T + 139`, the order
of [the battle music timeline](audio/bgm-scene-entry.md#the-battle-music-timeline). A scripted fight's op `3E` takes the same lead: its arm points the SYSTEM entity's `+0x94` at the row and advances the entity SM, whose state-`1` arm stores mode `8` on the next frame, and the field's lists run on that frame (`vozz_genesis_tree_songi`'s ambient emitter draws its `84` words there). A fight armed between ticks
(`World::force_encounter`, a tool's direct battle) has no roll frame and opens the window at once.

The swirl draws over the same never-cleared display. Its bands cover it early; past
`LATE_PHASE_FRAME` they thin out, the tick arms the same `0x101010` wash, and the init's five
expanding discs (`0x801D222C`) leave filled trails that whiten the centre. The port runs the swirl
on the particle styles' display model too, washed by the scatter's drain in its late phase. A
retail film of the style (the `retona` exit state with slot-0 monster `0xB5` poked into the
selector input) scores `.641` against the engine's at its best pairing, `.636` composed from
scratch, with the late bands turned as whole quads.

The late bands add as well: `FUN_80029888` reads the flag word's top byte `0x81`, whose `0x80`
raises the packet's semi-transparency and whose low bits pick `B + F` (`0x80029A14..0x80029AAC`).
The style draws every `3` clock units while the field's dear frames stand in the pacer's ring,
every `2` from clock `51` and every `4` through the late phase, whose frames stand on the
ring's clamp, and the port steps it there (`tick.rs`'s `draw_step`): stepped once a unit, the discs
and bands pile up on the uncleared display until the screen is white.

Against the clock the two run close until the discs peak. Read on the style's own clock (the
retail film of `karisto_sol_pre_encounter` with slot-0 `0xB5`, its clock counted from the store
of mode `9`; the port's `play-window --scene map03 --battle cell:B5 --retail` with the arm held
until the field is drawn), the late phase's dark opens on both at clock `95` to `98` and the white
tail rises on both at `230`. Between them the port's centre disc grows from clock `125` where
retail's grows from `131`, peaks smaller (a white radius of `74` pixels at `149` against `91` at
`158`) and shrinks back to `22` by `176` where retail's holds `29` from `188`, so the second dark
phase opens nine to fifteen clocks early: retail's frames from `161` to `227` match the port's
from `12` to `33` clocks earlier. Both washes take the frame's mean down at the same rate once it
starts, so the difference is where the discs stop redrawing the centre, not the drain. The discs'
waits are retail's (`0x28` to `0xA0` on the second to fifth, stored in the delay slots of the
following spawns, `0x801CF048..0x801CF0A8`). Grade `capture`.

<a id="one-fight-under-every-style"></a>
**One fight under every style.** `scripts/pcsx-redux/autorun_battle_entry_timeline.lua` walks a state
into a fight, hands the intro's init another first monster for its own run and puts the
formation's back on its return, so one encounter films every style and loads its own fight.
From `karisto_sol_pre_encounter` the scatter's and the swirl's frames stand on the port's, patch for
patch, and the curtain's row and column grids, its stretch and its fade match, the port a few vsyncs
ahead where its fight is armed without a walked roll.

#### The init's parts: the starburst

Every arm of the init's style switch seats parts beside its seeder: draw-kind-4 move-VM records
in the overlay's own image, handed to the SCUS stager `FUN_80021B04(pos, rot, record, 0x1000)` at
position `(0, 0, 0x3C0)` with no rotation. Each is a transform node whose program sets an
additive, double-sided colour word (op `0x0C`, mode byte `0xC9`; `0xCA` on two of the swirl's)
and a default-arm node of the procedural ring / crown / star builder `FUN_80028158` (op `0x13`),
then waits, sets its radius, level and spin rates (ops `0x14`, `0x0D`, `0x04`) and waits out its
life before op `0x08` halts it.

| Style | Records seated |
|---|---|
| scatter | `0x801D1F14`, `0x801D1F60`, `0x801D1FB0`; sub-style `> 0` adds `0x801D2000` three times and `0x801D2050`; `>= 2` adds `0x801D2000`, `0x801D2050` and `0x801D20A0` twice |
| spin-up | `0x801D20F0`, `0x801D2134` |
| tile shatter | `0x801D2178` |
| curtain | none (the stub `FUN_801D1CD4`) |
| swirl | `0x801D222C` five times, `0x801D2380`, `0x801D23D8`, `0x801D2278`, `0x801D22D0`, `0x801D2328` |

The init also writes into some of the parts it was just handed, after their first VM run, several
of the stores sitting in the delay slot of the next spawn's `jal` and so landing on the part the
previous call returned: the scatter arm tints its three `0x801D2000` rings blue, green and red
(`+0xA0`) and staggers their radii (`+0xB4` / `+0xB6`), the sub-style-2 set re-tints and delays
four more (`+0x54`), and the swirl arm delays its second to fifth discs by `0x28` steps each.

The parts live in the field actor list. The part tick `FUN_80021DF4` runs them each frame at the
frame step times the speed byte `8`, and the actor walk `FUN_8001ADA4` (called from
`FUN_8001D140`) draws them through `FUN_80043390` under the transition's GTE file: identity
rotation, zero translation, `H = 0x80`, centre `(160, 114)`. None of the style bodies draws them.
On the scatter film they are the white starburst with a blue core that grows at the screen centre
from about the twenty-fifth vsync until it fills the frame: a PCSX-Redux write watch on its
packets names `FUN_80043390` under that walk, and the seven actors it draws carry the scatter
records at `+0x48`. A breakpoint on the part tick logs their state frame by frame, and the
packets the film's ordering table holds 42 vsyncs past the exit sit where the transition's GTE
file puts that state (the eight-ray star's tips 131..133 pixels out, the tinted rings' 53..59).
On the shatter (a film of formation `[33, 68]` from the same state), its one part is the fan of
thin rays behind the flying tiles. Grade `capture`.

**Port.** `legaia_engine_effects::battle_intro_parts` seats each style's records out of the
PROT 0979 image, ticks them on the move VM and the part tick's blocks, and draws them through the
builder port `effect_default_arm` and the transition's projection, as gouraud quads at the
resident patch's modulation (the builder's untextured packets sample page `0x1F`, CLUT `0x7F84`,
grey `14`). The emitter holds them behind `render-kernels::battle_intro::IntroPartRuntime`,
steps them in `BattleIntro::tick`, and lands them in the display model with the frame's
particles. `engine-effects`'s `battle_intro_parts_disc` holds the seven scatter parts to the
logged state after six, twelve and twenty-one ticks and their packets to the film's.

#### The fade's second argument is a blend mode, not a depth

`func_0x80024EE4(layer, blend, rgb)` pushes a five-word untextured quad over the whole display
rect - command byte `0x2B`, semi-transparent - preceded by a `SetDrawMode` packet whose tpage
word is `(blend << 5) | 0xE` (`sll a3,s3,0x5` / `ori a3,a3,0xe` at `0x80024FB0` / `0x80024FBC`).
GP0 tpage bits `5..=6` are the ABR field, so the second argument lands there verbatim. `a0` is
the OT layer, `2` on all five arms.

| Style | Ramp lead / slope | `blend` | Where the tail lands |
|---|---|---|---|
| `0` scatter | `0x18` / 12 | `2`, or `1` when `DAT_801D2464 == 2` | black (white-out on the sub-2 arm) |
| `1` spin-up | `0x18` / 16 | `1` | white |
| `2` tile shatter | `0x1C` / 16 | `2` | black |
| `3` curtain | `0x40` / 4 | `2` | black |
| `4` swirl | `0x20` / 10 | `1` | white |

ABR `1` is `B + F` and ABR `2` is `B - F`; the ramp colour is the level smeared across all three
channels, so the same white ramp whites out under `1` and blacks out under `2`. Reading the
argument as an OT depth would put every style on ABR `0` (`0.5B + 0.5F`) - a tail that never
reaches either end.

The armed wash `FUN_8004695C(rgb)` goes through the same emitter. It only sets `gp+0x9D4 = 1` /
`gp+0x9D0 = rgb` (and clears `_DAT_8007B6CC`); the drain `FUN_80046978` scales each channel by
the scratchpad brightness byte at `0x1F800393`, clamps, clears the armed flag - so it is
one-shot per arm, which is why style `0` re-arms it every frame - and calls
`func_0x80024EE4(otlen - 1, 2, rgb)`: the farthest bucket, subtractive. It darkens what the
framebuffer already holds rather than filling it.

#### What the styles actually draw

**Styles 0 and 1 - particle fields.** The captured screen is cut into 8x8-pixel patches that fly
apart. Both walk `0x488` of the seeder's 1280 records (the last 120 are seeded and never
visited) and read the record the same way:

| Record offset | Meaning |
|---|---|
| `+0x04` | colour; a **non-zero top byte skips the particle entirely** |
| `+0x08..+0x0C` | Euler angles (into `FUN_80026988`, the rotation) |
| `+0x10..+0x14` | position (through `FUN_8003D344` into the translation slot) |
| `+0x18..+0x1C` | position velocity: radial drift + the fall rate on z, which flies the patch toward the camera |
| `+0x1E` | spawn delay, measured against the scaled entity clock |
| `+0x20..+0x24` | angular rate |
| `+0x28`, `+0x2A` | source patch `u` (low 6 bits) + page (`>> 6`), and `v` |

The pose assignment is from the per-record chain at `0x801CFF08..0x801CFF3C` /
`0x801D04E8..0x801D0524`: `SetRotMatrix(view)` → `FUN_8003D344(rec+0x10)` →
`FUN_80026988(rec+0x08)`. Style 1 additionally ramps each particle's position velocity by
`1.375x` per frame, decays its colour by `-0x50505`, pre-divides the position by 8 before the
transform, and links a moved particle one OT word nearer (`OT+396` vs the shared `OT+400`).

The packet (`0x801CFEA4..0x801CFF08` / `0x801D0440..0x801D04EC`) is a 10-word `POLY_FT4`: colour
code `0x2C` from the record tint, `|= 2` (semi-transparent; the page's ABR is 1, additive) once
the delay has expired, texture page `(rec[+0x28] >> 6) + 0x135` with `u = rec[+0x28] & 0x3F`,
`v = rec[+0x2A]`, corners `(u,v)..(u+8,v+8)`. Pages `0x135..=0x139` are 15bpp pages at
`(320+64k, 256)` - the captured field frame. At the seeded rest pose the projection
(`FUN_8005BAC8`, whose return is `SZ3 >> 2`) maps every cell back onto its own patch, which is
why the ticks stop at `0x488`: 40 columns x 29 rows of 8px covers the 320x240 frame, and the
unvisited 3 rows would sample below it. Style 0 also washes the screen with `0x101010`
(`FUN_8004695C`) on every frame after the first. Both styles latch the packet fields **before**
the integration block, so a particle draws its frame-entry pose and colour.

**Style 1's sub-emitter `FUN_801D1CFC`** runs after the particle loop with the pre-increment
clock: for `clock * 0xA0` in `1..=0x1000` it builds an annulus via the SCUS procedural mesh
generator `FUN_80028158(scratch, 0, 0x60, params)` - case-0 parameters: 96 segments, inner rim
radius `clock * 0xA0` at z 0, outer rim `+2` at z `0xC8`, x/y scale `0xE00`, colour `0x303030` -
staged at view translation `(0, 0, 0x800)`, and dispatches it with flag word `0x89000000` and
`a2 = phase`: an expanding shockwave ring behind the confetti that fades out (the depth-cue bank
against the flag word's zero ambient) as it grows.

**Style 2 - tile shatter.** The screen breaks into a `16 x 16` grid of tiles cut from a jittered
`17 x 17` corner lattice (only interior vertices are jittered, so the outline stays a clean
rectangle). A tile record carries eight `SVECTOR` corners - a front face at z `-0x80` and a back
face at z `+0x80` - and packs its velocities into **five of those vectors' pad halfwords**:

| Record offset | Meaning |
|---|---|
| `+0x02` | `tpage` |
| `+0x04` | **world position** (seeded with the tile's grid `(x, y, 0x880)`; `0x880 = GRID_Z + 0x80` puts the front face on the grid plane) |
| `+0x0C` | **Euler angle triple** |
| `+0x14` | the eight corner vectors |
| `+0x1A`, `+0x22`, `+0x2A` | linear velocities (in the corner pads) |
| `+0x3A`, `+0x42` | angular rates (in the corner pads) |
| `+0x54..+0x5B` | UVs, corner `k` at `+0x54 + 2k` |

Position versus rotation is pinned by the tick's per-tile call order at
`0x801D0DA0..0x801D0DD8`: load the view matrix from `0x1F8003C8`, push `rec+0x04` through
`MVMVA` (`cop2 0x480012`, rotation / `V0` / `+TR`) into `0x1F800348`, then run `RotMatrix` on
`rec+0x0C` into `0x1F800334`. `0x1F800348` is `0x1F800334 + 0x14`, which is `MATRIX.t[0]`. The
integration arithmetic looks correct with the two swapped, and only an emitter that consumes the
semantics inverts - `battle_intro_tiles` names the fields `pos` / `angles` and pins both
directions in `record_semantics`.

`FUN_801D0E54` doubles `+0x1A` / `+0x22` every frame, so a tile's radial drift accelerates
geometrically. `FUN_801D081C` writes `sin >> 5` / `cos >> 5` into `+0x1A` / `+0x22` and then
immediately zeroes both (`801d0bac` / `801d0bb0`), so only the `DAT_801D2464 == 2` sub-style
carries them at all.

**Style 3 - curtain.** It slices the screen twice. First `0xF0` horizontal strips, each drawn in
two halves (`0xC0 + 0x80 == 0x140`) at `y = (row - 120) * (clock + 28) / 28 + 120` - a vertical
stretch about the screen centre. Then `0x140` vertical strips, each warped the same way
horizontally, culled when the warp pushes them off-screen, and stretched vertically by
`(|col - 160| * clock) >> 5`. Both passes **patch the shared descriptor record in place** before
every `FUN_801CF1B0` call rather than carrying per-strip records.

**Style 4 - swirl.** A radial fan of the captured screen. Each of 16 bands samples the trig
tables at stride `0x80` - one entry every 64 units of a 4096-entry table, so `0x21` columns span
exactly half a turn - and the other half is written as an x-negated mirror, which is why a band
is `2 * 99` vertices rather than `65 * 3`. A band carries an inner radius `4 + b * 0x10` and an
outer `0x14 + b * 0x10`; the products are clamped to `+-0xA00` (x) and `+-0x760` (y), so the
outer bands stop being circular and become the screen rectangle.

- **The band scalar at `+0x08` is a view depth.** `FUN_801D1888` stages each band as identity
  rotation (`FUN_80026988` over a zero triple) with translation `(0, 0, scalar)`
  (`0x801D1904..0x801D195C`), and the `> 0x80` draw gate is a near-plane test. The alternating
  rate signs (`((band & 1) ? .. : -..) * 0x1400 + 0xA00`) fly alternating bands toward and away
  from the camera.
- **A band half is 64 `POLY_FT4` quads.** `FUN_801D1A20` uses the tile shatter's mechanism: a
  synthetic Legaia-TMD object at `_DAT_8007B85C + 0x5DC00` (group header `count = 0x40`,
  `flags = 0x22` - dispatch kind 17 - `ilen = 6`, `mode = 0x2C`), whose 32-iteration loop writes
  **two quads per column pair**: the ring quad `(p, p+1, p+3, p+4)` at colour `0x2C808080` and
  the darker wall quad `(p+2, p, p+5, p+3)` - the far-z copies joined to the near rim - at
  `0x2C404040`, texture page `0x117` (primary, the capture's right 320-column half) or `0x115`
  (mirrored, the left half).
- **Before frame `0x5A`** the submit goes to `FUN_80043390` with flag word `0x1880_8080`: bit 27
  selects the **double-sided** NCLIP mask (`0x7FFFFFFF`, the dispatcher's
  `0x80043520..0x80043540` decode), without which the x-mirrored half's reversed winding would
  cull, though an edge-on quad (`NCLIP` `0`) still drops. The flag word's non-zero top byte ORs
  `1` into the dispatcher's third argument (`0x800433C0..0x800433CC`), which selects the
  depth-cue bank: its byte `0x10` links each quad at its largest corner `SZ` instead of `AVSZ4`,
  a quad wholly off the screen drops (`FUN_80044798`), and `DPCS` toward the grey far colour at
  `IR0 = 1` leaves the colours as they are; the `0x808080` low bytes multiply nothing because
  the descriptor's `+0xC` word is zero.
- **From `0x5A` on** the submit swaps to the light-source TMD renderer,
  `FUN_80029888(desc, 0x8180_8080, 0, (clock - 0x3C) * 4)`, which stages a mid-grey far colour (`param_2`'s three bytes
  each `<< 4` into GTE control registers `21`/`22`/`23` at `0x800299EC..0x800299F4`) and builds
  an extra Euler rotation from the fourth argument. The rotation is **two axes**: `a3 << 4` goes
  into the X and Z angle halfwords and Y is zeroed (`sh v0,0x58(sp)` / `sh zero,0x5a(sp)` /
  `sh v0,0x5c(sp)` at `0x80029930..0x80029940`), and bit `0x10000` of `a3` zeroes all three.
  Before that it calls `FUN_8003D20C` to save GTE control regs `0..7` to `0x1F800334` and
  `FUN_8003D190`, whose three instructions are `ctc2 zero, cr5/cr6/cr7` - the **translation
  vector**, which makes the extra rotation act about the origin. Nothing in the routine writes a
  light register (`cr8..cr20`).
- The tick also washes the screen `0x101010` once the *previous* frame's clock has passed the
  bound.
- **Inbound bands are cut by the GPU, not by a clip.** The prim leaves hand the GPU the GTE's
  saturated `SXY`, and the GPU skips either triangle of a quad whose corners lie more than `1023`
  pixels apart across or `511` down ([renderer](renderer.md#the-gpu-polygon-size-limit)). A band
  flying at the lens carries the clamped screen-rectangle corners, so its quads saturate and
  vanish on the console well before the `> 0x80` gate drops the band. The port applies the same
  per-triangle rule to every intro quad (`battle_intro::gpu_span_cut`, shared with the tile
  shatter); short of it, the captured frame painted the screen at many times its size. A band in
  the last few hundred units before that cut still magnifies the capture several-fold, which is
  the console's behaviour too.
- The two texture pages pin the trig tables' phase: the primary half's `u = (x >> 4) + 0x20` and
  the mirrored half's `-0x61 - (x >> 4)` stay inside their capture halves only when x is
  non-negative over the sampled half turn, so `_DAT_8007B81C` (the x lane) is sine-phased and
  `_DAT_8007B7F8` cosine-phased - the transpose of the convention the particle-seeder port
  assumes for the same pair.

#### What style 2's emitter builds

`FUN_801D0E54` contains **zero** coprocessor instructions and exactly one `jal`, to
`0x80043390`. It is a *packet-descriptor builder*: it assembles a synthetic Legaia TMD object in
the scratch block at `_DAT_8007B85C + 0x5DC00` and hands it to the generic per-prim dispatcher.
All projection, culling, depth cue and OT linking happen inside the SCUS dispatch handler, which
the engine already models (`render-kernels::prim_dispatch` + `render-kernels::gte`). The emitter never
writes the tile record; the integration in the same function does.

The object: 8 vertices (the record's `+0x14` corner array), 10 primitives at `0x18` stride,
group header `count = 10`, `flags = 0x22` (dispatch kind `0x22 >> 1 = 17`, TMD descriptor row 4 -
a **flat textured quad**, emitted as `POLY_FT4`, tag `0x09000000`, 10 words), `ilen = 6`,
`mode = 0x2C`. Ten words past the body are zeroed - the group-chain terminator, since the
dispatcher re-reads a header at `body_end + 0x18` and bails on `count == 0`.

Six box faces become ten primitives because the four sides are emitted twice - once opaque with
the tile's own UVs, once semi-transparent over a fixed 64x64 shade page; the semi-transparent
set links last, so it lands on top within its OT bucket. Corner indices are byte offsets into
the 8-vector array, packed two per word at `+0x10` / `+0x14`:

| # | corners | code | rgb | UV source |
|---:|---|---|---|---|
| 0-3 | `1,5,3,7` / `4,0,6,2` / `4,5,0,1` / `2,3,6,7` | `0x2E` | `0x60` / `0x40` / `0x30` / `0x20` | shade page |
| 4 | `0,1,2,3` (front) | `0x2C` | `0x80` | record |
| 5-8 | the four sides again | `0x2C` | `0x60` | record |
| 9 | `6,7,4,5` (back) | `0x2C` | `0x20` | record |

Record UVs come from `+0x54..+0x5B`, `tpage` from `+0x02`, `clut` `0`. The shade set is three
literals: `uv0 = (0,0)` .. `uv3 = (0x40,0x40)`, `tpage 0x0027`, `clut 0x7641`.

The dispatcher then runs `RTPT` on corners 0-2, `NCLIP`, `RTPS` on corner 3, `NCLIP` again -
accepting unless `nclip1 <= 0 && nclip2 >= 0` - a near cutoff against `0x1F80037E`, and `AVSZ4`
for a per-primitive OT slot. The accept rule is **single-sided**: a planar quad's two strip
triangles wind oppositely, so the straight orientation passes and the reversed one rejects,
which is why the packet's back face reverses its corner order relative to the front (each culls
exactly when it faces away).

**All four inputs a port needs are pinned:**

| Input | Value | Pinned by |
|---|---|---|
| Corner table `0x801CE8BC` | `[0, 1, 17, 18]` | PROT 0979 at `+0xA4`; word 4 is `addiu sp,sp,-0x48`, which bounds it |
| GTE `OFX` / `OFY` | `160` / **`114`**, in 16.16 | the GTE control file of nine save states, across field, battle, load and minigame |
| GTE `H` | `0x80` | `0x801D0D30`: `li a0,0x80` into `FUN_8003D254` |
| The `(448, 0)` shade page | `field_char_textures` entry 0 (below) | mid-transition capture (`autorun_tile_shatter_page.lua`) |

`OFY = 114` is **not** `240 / 2`: a port that assumes the naive centre puts every screen-space
primitive six pixels low. Oracle: `crates/mednafen/tests/gte_projection_real.rs`.

**The shade page is disc data the engine already parses.** The 4bpp page at VRAM `(448, 0)` that
the four semi-transparent side faces stretch over is the top-left `64 x 64` texel corner of the
**field-character texture pack's entry 0** (`legaia_actor_formats::field_char_textures`, PROT 0874
section 2): a `256 x 256` 4bpp TIM whose declared destination is `(448, 0)`, uploaded at field
init and resident for the whole field session. `clut 0x7641` decodes to `(16, 473)` - CLUT index
1 of that entry's 16-CLUT block, which the field uploader lands as a `256 x 1` strip on row 473:
a 16-entry black-to-bright ramp (dark half black, bright half a blue-tinted grey ladder), every
entry STP-set in the TIM itself. Since `tpage 0x0027` carries ABR mode 1, the side faces **add**
those ramped texels over their opaque siblings - a glint cut from the resident player-texture
page, not a dedicated transition asset.

A scripted mid-transition capture (`scripts/pcsx-redux/autorun_tile_shatter_page.lua`:
breakpoint on `FUN_801D0D24`, save states on shatter frames 1 / 8 / 24, LoadImage/MoveImage rect
log) pins the rest:

- The rect and CLUT row are byte-identical to the pack entry before the encounter, mid-shatter,
  and across two different field scenes, and **no upload touches them during the transition**.
  The page is resident whenever a field scene is (a *battle*-load state lays those VRAM columns
  out differently).
- The scratch view matrix `0x1F8003C8` the per-tile loop loads is **identity rotation with zero
  translation** from the second shatter frame on, so the per-tile GTE translation is the
  record's position verbatim. On frame one it still holds the field camera's last value, which
  puts every tile behind the near plane: retail's first shatter frame draws no tiles, and
  `_DAT_8007B6CC` (`elapsed != 0`) is that same "not the first frame" signal.
- The FT4 handler's near cutoff reads scratch `0x1F80037E = 0x10`, applied to the `AVSZ4`
  result.
- `ZSF4` is `0x400` (shift word zero), so a primitive's OT depth is the plain four-corner SZ
  average.

**Port.** `battle_intro_tiles::tile_face_quads` is the ten-primitive packet,
`render-kernels::battle_intro::emit_tile` the projection + accept chain (with `euler_rot_psx` as the
`FUN_80026988` port), and the capture path re-lands pack entry 0 in the transition's cloned VRAM
page. A tile whose record has left progress `0` dispatches through the depth-cue bank: slot 17
is then `FUN_80044DC8`, which drops a quad wholly off the screen (`FUN_80044798`) and runs `DPCS`
toward the zeroed far colour with `IR0 = progress` (`0x80044F5C..0x80044F74`), so a flying tile
dims as it goes; `emit_tile` does the same.

## Script-cutscene helpers (`overlay_cutscene_dialogue`)

The actor-scripted `op*` / `ed*` scenes run in the overlay that shares the town field-VM binary.
These four per-frame steps in that overlay are byte-identical to the `overlay_cutscene_mapview`
capture (and `FUN_801D27E0` also to the world-map overlay), so they are shared scripted-scene
machinery rather than dialogue-only code.

| Address | Role |
|---|---|
| `FUN_801D27E0` | **party-leader swap** state machine (6 states, actor `+0x54`). It *changes* `DAT_80084597`; see below. |
| `FUN_801D5C08` | the hop-arc helper's tick: accumulates `+0x9c += (+0x9e) * DAT_1F800393`, evaluates the quadratic Bezier start (`+0x14`) / control (`+0x3C`, preloaded into `a0`) / end (`+0x24`) at `t = +0x9c` via `FUN_801E45BC`, writes the result onto the linked actor (`+0x90`) plus `-y` into its `+0x8E` unless it is the player context `_DAT_8007C364`, and snaps to the end + sets done bit `8` at `t >= 0x1000`. Ported as `field_ledge_hop_arc::advance_hop_arc` |
| `FUN_801D5D60` | the hop-arc release watcher: eases the follow camera (`FUN_801DB510` + `FUN_801DAA50`) when armed, and once the arc helper's done bit `8` is set clears mask `+0x74` out of the `+0x94` context's flags and, with `+0x50` set, the player's. Ported as `field_ledge_hop_arc::release_watcher_tick` |
| `FUN_801D6058` | ambient particle emitter (gated on `_DAT_8007B854`, optional `fog_set` trace): with actor `+0x1a == 0` occasionally spawns one particle at the actor position + random jitter via `FUN_801D629C`; otherwise loops 0x18 times spawning random bursts across the scene bounds (`DAT_1F8003E8..EB`) |

`see ghidra/scripts/funcs/overlay_cutscene_dialogue_<addr>.txt` for each.

**`FUN_801D6058` is a scene-wide field element, not a cutscene-only step.** It is the `+0x08`
handler word of the `0x18`-byte plain-template descriptor at `0x801F271C` in the *field*
overlay's template table - the same table and shape as the floor-ladder oscillator
(`0x801F27EC`), the eased move (`0x801F2840`) and the shutter bars (`0x801F2858`). Its one spawn
site is field MAIN INIT `FUN_801D6704`: `lui $a1,0x801f; addiu $a1,$a1,0x271c` then
`jal 0x80024c88` at `0x801D6FD8`, followed by `sh $s0,0x1a($v0)` - `+0x1A = 1`, the emitter's
**scene** arm. The whole site sits behind a `bnez` on `_DAT_8007B8B8` at `0x801D6FB0`, so it
runs once per scene entry while that global is clear. The port hosts it as an element channel
(`engine-core::world::cutscene_elements`), produced by `World::install_field_scene_elements`.

Its master gate `_DAT_8007B854` (`lw v0,-0x47ac(v0)` at `0x801D605C`) is **script-driven**. The
gate has six references disc-wide:

- two SCUS clears (`0x800259AC`, `0x8003B690`);
- one SCUS reader in the field render pass (`0x80026EBC`, which stages a 16-byte-stride table
  into scratchpad `0x1F8002D0` only when the game mode is `3` and the gate is set);
- the emitter's read;
- two field-VM writers, `0x801E0F38` (set) and `0x801E0F44` (clear) - the sub-`0` and sub-`1`
  arms of the op-`0x4C` outer-nibble-`3` jump table at `0x801CEEB8`
  ([`script-vm-menuctrl.md`](script-vm-menuctrl.md)).

So the emitter exists for the whole scene and the script decides when it emits.

**`FUN_801D5C08` and `FUN_801D5D60` belong to the ledge-hop / op-`0x43` arc family.** Every
spawn site is in `FUN_801D2404`, `FUN_801D25EC` or the unreferenced `FUN_801D5780`. Nothing
names the handler VAs directly; the field overlay names their `0x18`-byte templates
`0x801F227C` and `0x801F22AC`, as `lui 0x801F` + `addiu` pairs feeding
`FUN_80020DE0(descriptor, *(0x8007C34C))`: the arc helper at `0x801D245C`
(`addiu $a0,$a0,0x227c` in the delay slot), `0x801D2634` and `0x801D57C0`; the watcher at
`0x801D2760` (`addiu $a0,$a0,0x22ac`). Both sites store the driven object into the returned
actor's `+0x90` immediately afterwards - the linked-object back-link the handlers gate on. (A
word-form scan classifies those template hits as `incidental-code`, so a scan for the handler
addresses alone reports them unreferenced.)

### `FUN_801D27E0` swaps the party leader

This state machine does snap the camera onto the party actor `DAT_80084597` - but only after
writing a *new* index there. It is a leader swap, not a camera focus.

Story flags `0x10`, `0x11` and `0x12` are the leader encoding: `801d2b04`..`801d2b1c` clears all
three (`func_0x8003CE34`) and sets `0x10 + new` (`func_0x8003CE08`), while
`801d2aec`..`801d2b08` writes the same index to `_DAT_8007B8F8`, `DAT_80084597` and
`DAT_80084598`. The new index is found by stepping forward from the current one, wrapping at
three, until a presence flag `ctx[+0x50] + n` reads **clear**.

```mermaid
stateDiagram-v2
    [*] --> S0
    S0: 0 - cache party poses, arm gate
    S1: 1 - hold 0x20 frames, fade out
    S2: 2 - swap leader, re-anchor camera, spawn fade-in
    S3: 3 - release fade object
    S4: 4 - hold 0x20 frames, clear camera busy bit
    S5: 5 - retire
    S0 --> S1
    S1 --> S2
    S2 --> S3
    S3 --> S4
    S4 --> S5
    S5 --> [*]
```

- State `0` caches the three party actors' `x/y/z/facing` into the `0x800845E4` table and runs
  the arm gate. The gate refuses when all three presence flags are set - a full party has
  nothing to swap to - and when only two are set it additionally requires the leader's own flag.
  Arming raises the player's engaged bit `+0x10 & 0x80000` (`801d29b0..801d29c8`) before the
  fade-out spawns, so the player stands locked, and its follow ease idle, until state 4 lowers
  the bit (`801d2ce4..801d2cf8`). State 2's own `FUN_801DB8EC` snap is what moves the camera.
- State `2` performs the swap and re-anchors the camera and field grid on the incoming leader,
  then spawns the talk's own record: `FUN_8003BDE0(x, z, +0x72, 1)` at `801d2c58..801d2c78`.
  `+0x72` is the `43 02` instruction's record byte less the MAN header's first two partition
  counts (`FUN_801D2D38`, `801d2da8..801d2dd0`), and the spawner's index mode adds those counts
  back, so the record is the byte as a global index - the op-`0x44` space.
- State `4` clears the camera's busy bit `0x80000`.
- Both fades are kind `2`, `0x20` frames, black-to-white then white-to-black, so the swap
  happens behind a white flash.

Port: `legaia_engine_field::leader_swap::LeaderSwap` (defined in
`crates/engine-field`).

**The request is a pad edge, which makes it player-reachable.** `801d2998..801d29a8` is
`lw _DAT_8007B874; andi 0x80` - the newly-pressed word AND packed bit `0x80`, which is Square
(the same bit [`minigame-fishing.md`](minigame-fishing.md) pins as reel B). The engine reads it
inside `World::tick_three_actor_talk`, not in a host key handler: every host drives
`World::set_pad`, so one read reaches all three. `World::request_talk_leader_switch` remains for
callers with no pad word - scripted timelines, replay fixtures, tests.

Why it matters: in `nilboa` the `43 02` that arms the talk names `0x5F`, P2[17], which branches
on the leader flags `0x10` / `0x11` / `0x12` and installs *that leader's* ravine banner and tile
walls. The entry script spawns it once when the scene opens with the talk up; every swap spawns
it again. Its Fire Ravine arm re-seats the Three Tunnels boulders (`4C C3` on placements 13 / 14),
its Wind Ravine arm parks them at `(0x7F, 0x7F)`, so the boulders stand - and can be pushed - only
while the Fire Ravine member leads. The leader is the player's choice of where to go.

Port: the `SpawnFadeIn` arm of `World::tick_three_actor_talk` queues the byte as an op-`0x44`
spawn. Before it did, the dressing stayed whatever the entry spawn chose, and a scene entered under
the Wind Ravine leader kept the boulders off the map for good. Regression:
`a_leader_swap_redresses_the_three_tunnels_for_the_incoming_ravine` (`engine-core`, disc-gated).

The port's field **run** mask defaults to retail's `Cross | R1`
([`field-locomotion.md`](field-locomotion.md#base-step-selection-walk--run)), which does not
include the swap bit. Square is available as an alternate run binding; with it enabled, one
press inside an armed talk both runs and swaps.

### `FUN_801D5E20` rotates a mesh's own colour words

`FUN_801D8280` walks the resident-object table `DAT_8007C018` and calls `FUN_801D5E20` on each
object's primitive block. The routine is an HSV colour grade applied **destructively to the
TMD's packed colour words**: for every primitive it converts each colour to HSV
(`func_0x8001A78C`), adds the caller's `(dh, ds, dv)`, and converts back (`func_0x8001A6C8`).

- The hue folds modulo **`0x167`** (359), not 360, so a full turn of the shift walks the palette
  one step.
- How many colour words a primitive carries comes from a table at `0x801F26F0` indexed by
  `group.flags >> 1` - a *different* selector from the TMD renderer's per-mode table at
  `DAT_8007326C`, which uses `((flags >> 1) - 8) >> 1`. The table holds
  `[1, 1, 3, 4, 1, 1, 3, 4]` at indices `12..=19` and zero everywhere else, so the walker
  rewrites the baked-colour rows (flat, gouraud, flat-textured baked, gouraud-textured baked)
  and skips the light-source rows.
- The `ilen * 4` stride add runs once per primitive **and** once more after the group's loop
  (`801d5FF8` inside, `801d6010` after), and the `count == 0` arm jumps straight to the trailing
  add. That second add is the group's footer slot ([`tmd.md`](../formats/tmd.md#primitive-section)):
  walked this way, every object of every TMD on the disc sums its groups' counts to its
  `n_primitive`.
- Within a primitive the colour words are the record's first words, so a gouraud triangle's
  three are rewritten and its vertex indices are not. Each written channel is capped at `0xF8`
  by `FUN_8001A6C8`; the fourth byte of a colour word, the GP0 code, is left alone.

The disc's only callers are the prologue's six `4C E6` sites; what their two-op pair does to a
word is under [the sepia grade](#full-scene-sepia-grade-the-gold-prologue-look).

Port: `legaia_engine_field::primitive_colour_grade::shift_primitive_colours` for the object
walk and `shift_resident_tmds` for `FUN_801D8280`, both held to the routines over the disc's own
TMDs by the [retail kernel differential](../tooling/retail-kernel-differential.md); the
renderers' `prologue_sepia_word` is the two-op result in closed form.

### What the tween and the emitter do beyond the one-line role

Three details of these bodies are visible only in the disassembly; the port
(`legaia_engine_field::ambient_emitter`, `leader_swap` and
`primitive_colour_grade`) carries all three.

- **The tween's entry test is on the linked object.** `0x801D5C1C` loads `linked[+0x10]` and
  branches on bit `8`, and the taken branch lands on the store that sets the *element's own* bit
  `8`. An element whose target has already finished retires itself without writing a position.
  Every position write is accompanied by a facing/sort write - `linked[+0x8E] = -y` of the value
  just applied - except for the camera object, compared by pointer identity against
  `_DAT_8007C364` (`0x801D5CA8` and `0x801D5D38`). Both the blend arm and the snap arm do it.
- **The emitter picks between two parameter pairs** on `_DAT_1F800394 & 1` (`0x801D60A0`): bit
  clear leaves `(2, 1)`, bit set replaces them with `(6, 0x0E)`. The first is added to the
  scene's Y span before it is halved, the second is subtracted from each particle's Y offset -
  so the bit widens the band and shifts it. Only the scene-wide burst arm reads them.
- **The burst count is always `1..=4`.** The decompiled C reads
  `if ((uVar1 & 3) != 0xffffffff)`, a decompiler artifact: the disassembly is `addiu s2,v0,0x1`
  then `beq s2,zero`. Every burst that passes the one-in-sixteen gate spawns at least one
  particle.

## Open items

Answered elsewhere: the XA clip-table writer is `FUN_801CFA78` in PROT 0895 and the
`(clip_id, chan)` cue census is complete over `SCUS_942.54` and the static overlay corpus
([`audio/voice-clips.md`](audio/voice-clips.md),
[settled](../reference/re-settled-threads/audio.md#xa-clip-table-writer--clip_id-chan-cue-census));
the field-VM opcode's own literals are per-scene MAN data, named by their decode rule there.
`MOV15.STR` and `MV1A.STR` are dev path strings in the STR overlay that do not ship
([settled](../reference/re-settled-threads/title-boot-overlays.md)).

## Provenance

| Subject | Source |
|---|---|
| Master dispatch + return-scene hand-off | `FUN_801CEA3C`; `see ghidra/scripts/funcs/overlay_cutscene_str_0970_801cea3c.txt` |
| Play loop | `FUN_801CF098`; `see ghidra/scripts/funcs/str0970_801cf098.txt` |
| Frame-demux SM (St library) | `FUN_8005ECD4` / `FUN_8005F024`; `see ghidra/scripts/funcs/8005f024.txt` |
| StGetNext frame poll + end latch + display width | `FUN_801CF740`; `see ghidra/scripts/funcs/overlay_str_fmv_0x801CF740.txt` |
| MDEC decode watchdog / reset / DMA-out thunk | `FUN_801CFAD4` / `FUN_801CFC18` / `FUN_801CFE00`; `see ghidra/scripts/funcs/overlay_str_fmv_0x801CFAD4.txt` |
| Field->battle transition SM + style dispatch | `FUN_801CF5BC` (PROT 0979 `field_battle_intro`); `see ghidra/scripts/funcs/overlay_field_battle_intro_801cf5bc.txt` |
| Field->battle per-style GTE/GPU emitters | `FUN_801CFDA0` / `FUN_801D0370` / `FUN_801D0D24` / `FUN_801D11D0` / `FUN_801D1888` + helpers `FUN_801CF1B0` / `FUN_801D0E54` / `FUN_801D0164` / `FUN_801D1564` / `FUN_801D1A20` / `FUN_801D1CFC`; PROT 0979 `field_battle_intro` |
| Script-cutscene camera / tween / particle steps | `FUN_801D27E0` / `FUN_801D5C08` / `FUN_801D5D60` / `FUN_801D6058`; `see ghidra/scripts/funcs/overlay_cutscene_dialogue_<addr>.txt` |
| Iki / STRv2 bitstream decoders | `FUN_801D0378` / `FUN_801D070C` (+ LZSS `FUN_801D0604`); `see ghidra/scripts/funcs/overlay_str_fmv_0x801D0378.txt` |
| XA-clip channel selector (`CdlSetfilter`) | `FUN_8003D53C` / `FUN_8003D764`; `see ghidra/scripts/funcs/8003d764.txt` |
| Per-movie XA `(file 1, chan 0)` single track | raw-sector subheader scan of all six `MOV/MV*.STR` on the disc |
| STR sector header layout | `crates/mdec/src/str_sector.rs`; PSX-SPX §STR Video Files |
| Iki AC VLC table + LZSS qscale/DC table | `crates/mdec/src/lib.rs`; PSX-SPX BS-compression pages + jPSXdec `PlayStation1_STR_format.txt` (format docs) |
| IDCT + dequantize formula | `crates/mdec/src/lib.rs`; PSX-SPX §MDEC |
| BT.601 coefficients | `crates/mdec/src/lib.rs` |
| XA sector layout + demux | `crates/xa/src/demux.rs`; [`formats/xa.md`](../formats/xa.md) |
| Interleaved STR A/V decode + sync clock | `crates/engine-shell/src/cutscene_av.rs`; browser twin `crates/web-play/src/play_fmv.rs` |
| Audio-cursor playback clock | `crates/engine-audio/src/lib.rs` (`AudioOut::xa_cursor_secs`) |
| Game modes 26 / 27 | `crates/engine-mode/src/mode.rs` |
| `play-str` frame loop | `crates/engine-shell/src/window/str_player.rs` (`cmd_play_str` / `StrPlayerApp`) |

## See also

**Reference** -
[STR FMV table](../formats/str-fmv-table.md) ·
[XA audio](../formats/xa.md) ·
[Audio stack](audio.md) ·
[Field/event VM](script-vm.md)
