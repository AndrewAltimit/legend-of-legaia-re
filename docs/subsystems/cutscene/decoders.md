# Cutscene: XA channels, the Iki MDEC decoder and A/V sync

Part of [cutscenes](../cutscene.md): which XA channel plays, the Iki bitstream step by step and interleaved audio.

## XA channel selection

Retail plays XA audio in two ways, and the STR overlay has **no** channel selector in either.

<a id="str-movies-no-channel-selection-at-all"></a>
### STR movies

A movie plays every audio sector in its file, so it selects no channel. The streaming read runs
Setmode `0xE0`: `CdlModeRT` (play XA-ADPCM sectors in hardware) *without* `CdlModeSF` (sector
filter). With the filter off the drive plays **every** ADPCM-flagged sector it passes, and each
`MV*.STR` interleaves exactly one XA track - `(file 1, chan 0)`, stereo 37.8 kHz 4-bit, 1 audio
sector per 8 (verified across all six movies' raw subheaders). The audio is routed through the SPU
CD input (opened and muted by the play loop), never through the data path. Audio selection *is*
file + frame-range selection via the dispatch table. (The `\DATA\MOV.STR` path string is a dev
leftover; that file is not on the retail disc.)

### XA clips

The clips in `XA1.XA..XA34.XA` (voice banks and streamed music) are selected by file and channel
through `CdlSetfilter`.

- The SCUS-static clip starter `FUN_8003D53C(clip_id, chan, duration_sectors)` reads the 8-byte
  `[CdlLOC][u32 byte_len]` clip table at `0x801C6ED8`. **Slot `i` = file `XA<i+1>`** (34 slots,
  runtime-built from the ISO file list; title-capture-pinned, lengths byte-exact vs the disc
  files).
- Its CdSync-callback state machine `FUN_8003D764` sequences the drive: `CdlSeekL` -> Setmode
  **`0xC8`** (`Speed | RT | SF` - filter on) -> `CdlSetloc` -> **`CdlSetfilter` with
  `{file = 1, chan = <caller's chan>}`** (filter struct at `0x8007BBC0` / `0x8007BBC1`) ->
  `CdlReadS` -> `CdlNop` / `CdlGetlocP` polling until the end LBA (`gp+0x974`).
- Every XA sector on the disc carries `file_no = 1` (subheader-verified), matching the hard-coded
  file byte; the **channel is caller-supplied**. The menu voice dispatcher `FUN_8004FCC8` derives
  `clip slot = (id - 0x100) >> 3` (remapped `1/3/5 -> 0x1A/0x1B/0x1C`) and `chan = id & 7`.
- `FUN_8003EAE4` is the by-index sibling starter; `FUN_8003ED04` the stop.
  `see ghidra/scripts/funcs/8003d764.txt` / `8003d53c.txt`.

### Port

The pure computations of that chain are in
[`legaia_engine_shell::xa_clip`](../../../crates/engine-shell/src/xa_clip.rs): the id ->
`(clip_slot, channel)` mapping, the length-field -> `duration_sectors` scale `(len*60+99)/100`,
and the starter's end-LBA offset `(duration*150+149)/60` clamped at `0x2A30`. The callback ring
`FUN_8003D764` is decoded in `legaia_engine_audio::xa_transport::xa_transport_step`; the CD
control around it stays hardware-side (scope row `[cd_transport_shims]`).
`legaia-engine xa-cue <ids> [--xa-dir extracted/XA]` runs the mapping for a set of cue ids and
reports the `XA<n>.XA` bank, the filter channel and the duration / end-LBA arithmetic, checking
each resolved bank against the extracted files.

In summary, a **movie** has one track per file at `(1, 0)`, selected by
`fmv_id -> MVn.STR + frame range`, and an **XA file** holds `(1, chan)` tracks inside
`XA<clip_id + 1>.XA`, with `chan` picked per cue by the caller. The per-`(file, chan)` content is
extractable via `xa demux-disc-all` (316 channels across the 34 files - 16-channel mono voice
banks and 8-channel stereo music). Which game systems fire which `(clip_id, chan)` cues beyond the
menu voice path is per-caller data, not a single table - an open census, tracked in
[`open-rev-eng-threads.md`](../../reference/open-rev-eng-threads.md).

## MDEC decoder (Iki bitstream)

`MdecDecoder::decode_frame(frame)` converts a complete demuxed frame into an RGBA8 pixel buffer,
in retail's two steps: `psx_mdec::iki_mdec_codes` (the port of `FUN_801D0378`) writes the MDEC
command-word list the overlay DMAs, and `psx_mdec::decode_mdec_codes` stands in for the MDEC
hardware that list feeds. The STRv2 decoder's list goes through the same pixel stage. The list half
is held word for word to the overlay by the [retail kernel differential](../../tooling/retail-kernel-differential.md);
the pixel half is written from the MDEC documentation and has no routine on the disc to compare with.

Legaia's movies use the PSX **"Iki"** bitstream variant, not the common STRv2 layout. In Iki the
per-block DC and quantization scale are outside the entropy bitstream: they are in a separate
LZSS-compressed table right after the frame header, and the bitstream carries only AC
coefficients. STRv2 would put a per-frame qscale in the header and each block's DC inside the
bitstream; Legaia overwrites STRv2's header qscale/version fields with the frame
width/height, and a strict STRv2 parser rejects the result.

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

See [`formats/xa.md`](../../formats/xa.md) for the sector layout, coding-info bits, filter
coefficients, the per-sound-group decode and the demuxer invocation.

### Interleaved cutscene audio (A/V sync)

The six `MOV/MV*.STR` movies **interleave** their audio with the video at the sector level: the
video sectors (Form 1, magic `0x0160`) and one XA track (Form 2, `(1, 0)`, stereo 37.8 kHz
4-bit) share the same LBA range. The audio needs no name-based pairing - it comes from the same
sector stream as the video.

The Form-1 extract written to `extracted/MOV/*.STR` keeps the video sectors intact but truncates
each Form-2 audio sector from 2324 to 2048 bytes, corrupting the audio. Faithful playback reads
the raw 2352-byte sectors **straight off the disc image**:

- [`legaia_engine_shell::cutscene_av::decode_str_av_from_disc`](../../../crates/engine-shell/src/cutscene_av.rs)
  makes one pass over the sectors through the shared demuxer
  [`psx_mdec::str_av::StrAvDemuxer`](../../../crates/mdec/src/str_av.rs), routing Form-2 audio
  to a per-`(file_no, ch_no)` buffer and the rest to the `StrFrameAssembler`, then decodes the
  dominant audio channel to PCM and the video to RGBA frames.
- The browser play page opens a movie through the same demuxer (`play_fmv.rs`). Both hosts index
  frames by assembled frame (a frame that later fails to decode keeps its slot), derive the
  frame rate from the same sector stride and pick the same soundtrack channel. They differ only
  in when a frame is decoded: the native window decodes all of them up front, the page one per
  request.

<a id="the-audio-cursor-is-the-master-clock"></a>
#### Playback clock

The audio cursor is the master clock. The decoded PCM is staged into the audio output
(`AudioOut::play_xa`) and the visible frame is `audio_position / frame_period`
(`cutscene_av::due_video_frame` over `AudioOut::xa_cursor_secs`), so the picture stays locked to
the soundtrack instead of free-running on a wall-clock timer that drifts against the hardware
audio rate. With no audio track the same function falls back to a wall-clock position.

The picture runs six vsyncs behind the sound (`MOVIE_PICTURE_LAG_SECS`), as in retail. The drive
plays a frame's XA sectors as it reads them, but each pass of `FUN_801CF098` starts the MDEC on
frame `n`, then waits for frame `n + 1` to arrive and unpacks it, and only then swaps the display
to `n` (`0x801CF2F0..0x801CF4BC`). Recorded in mednafen with
[`movie-av.py`](../../tooling/mednafen-automation.md#timing-a-movies-picture-against-its-sound),
frame `n` of each of the nine movies first shows `0.099..0.109` s after sample `n / 15 s` of its
track. The track plays at full level: `0.68` on a recorder whose own scale is `0.75`, through the
CD resampler's `0.907`.

The end frame of a dispatch record is never shown. Fetching it raises the latch at `0x801CF788`,
and the pass that fetched it shows the frame before and leaves, muting the CD input. A segment is
therefore `[start_frame, end_frame)` (`fmv_dispatch::fmv_segment_window`).
