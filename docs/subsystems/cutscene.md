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
- **Scripted scenes:** [In-engine 3D opening](#in-engine-3d-opening-the-five-scene-new-game-chain) · [narration](cutscene/narration.md#inline-narration-format) · [crawl roller](cutscene/narration.md#narration-playback---the-crawl-roller-fun_80037174) · [timeline execution](cutscene/timeline-model.md) · [pacing](cutscene/record-pacing.md) · [engine port](cutscene/timeline-port.md) · [actor channels](cutscene/vignette-actors.md) · [tint + effect colour](cutscene/tint-sepia.md#the-op-0x4c-0x12-tint-op-0x4c-0x12--the-effect-colour-op-0x34-sub-0) · [sepia grade](cutscene/tint-sepia.md#full-scene-sepia-grade-the-gold-prologue-look) · [script helpers](#script-cutscene-helpers-overlay_cutscene_dialogue) · [Rim Elm's day](#rim-elms-day-before-the-hunt)
- **Battle intro:** [Field-to-battle transition](#field-to-battle-transition-the-battle-intro-overlay)
- [Open items](#open-items) · [Provenance](#provenance)

The topic pages under `docs/subsystems/cutscene/`:

| Page | Covers |
|---|---|
| [The retail STR playback engine](cutscene/playback-engine.md) | The STR overlay's dispatch and play loop, the St library's demux, the ring and the bitstream feed, with their ports. |
| [XA channels, the Iki MDEC decoder and A/V sync](cutscene/decoders.md) | Which XA channel plays, the Iki bitstream step by step and interleaved audio. |
| [The field-VM FMV trigger](cutscene/fmv-trigger.md) | The op that starts a movie, every static site, the per-STR corpus and the port's trigger flow. |
| [The in-engine 3D opening](cutscene/opening.md) | The five-scene New Game chain, how its records spawn and the `opdeene` timeline record. |
| [Inline narration and the crawl roller](cutscene/narration.md) | The narration format and `FUN_80037174`'s crawl roller, its operands and the Seru caption. |
| [The timeline execution model](cutscene/timeline-model.md) | How retail runs a timeline: camera configure, the smooth camera, build census and roll. |
| [Record pacing on the 60 Hz sub-clock](cutscene/record-pacing.md) | The sub-clock that paces timeline records. |
| [Timeline execution in the port](cutscene/timeline-port.md) | How the port executes the timeline and why the ending vignettes refuse the pad. |
| [The credits hold for each scene load](cutscene/credits-hold.md) | The hold the credits run take for each scene load. |
| [Per-actor channels of the vignette actors](cutscene/vignette-actors.md) | The per-actor channels the vignette actors run. |
| [The op 0x4C 0x12 tint, the effect colour and the sepia grade](cutscene/tint-sepia.md) | The tint, op `0x34` sub-0's effect colour, the measured beat and the gold prologue grade. |
| [The field-to-battle transition](cutscene/battle-intro.md) | The transition tick and handoff, style choice and length, the frame it owns, the mode-8 window and the starburst. |
| [What the transition styles draw](cutscene/battle-intro-styles.md) | The per-style draws and style 2's emitter. |
| [Script-cutscene helpers](cutscene/script-helpers.md) | `overlay_cutscene_dialogue`: the leader swap, the colour-word rotation, the tween and the emitter. |

## Game modes

| Index | Name | param | next |
|---|---|---|---|
| 26 | `STR` (`StrInit`) | `0x80A` | - |
| 27 | `STR MODE` (`StrMode`) | `0x000` | `ConfigInit` |

`StrInit` opens the STR stream, initialises the MDEC and starts the XA audio. `StrMode` runs the
per-frame loop: read the next batch of sectors, decode a frame, blit it full-screen. Both map to
`SceneMode::Cutscene` in the port (`crates/engine-mode/src/mode.rs`). The mode table lists
`ConfigInit` (index 1) as mode 27's `next`; the hand-off a movie takes is written by the master
dispatch per `fmv_id` ([master dispatch - `FUN_801CEA3C` (overlay)](cutscene/playback-engine.md#master-dispatch---fun_801cea3c-overlay)).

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
[Iki frame header](cutscene/decoders.md#1-frame-header-10-bytes).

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

The STR overlay drives playback; the St streaming library in `SCUS_942.54` demuxes sectors into a ring the overlay decodes from.

- [Cutscene: the retail STR playback engine](cutscene/playback-engine.md) - the STR overlay's dispatch and play loop, the St library's demux, the ring and the bitstream feed, with their ports.

## XA channel selection

Each movie's audio is one XA channel of its file; the selection rule is on the decoder page.

- [Cutscene: XA channels, the Iki MDEC decoder and A/V sync](cutscene/decoders.md) - which XA channel plays, the Iki bitstream step by step and interleaved audio.

## MDEC decoder (Iki bitstream)

Legaia movies are the Iki bitstream (an LZSS qscale/DC table plus an AC-only stream), not STRv2.

- [Cutscene: XA channels, the Iki MDEC decoder and A/V sync](cutscene/decoders.md) - which XA channel plays, the Iki bitstream step by step and interleaved audio.

## XA audio

Cutscene audio is XA-ADPCM interleaved in the movie's sectors; the audio cursor is the master clock.

- [Cutscene: XA channels, the Iki MDEC decoder and A/V sync](cutscene/decoders.md) - which XA channel plays, the Iki bitstream step by step and interleaved audio.

## Playback loop (`play-str`)

`legaia-engine play-str` decodes and plays one movie in a window. It has two modes:

- **`play-str <file>`** (no disc): plays a raw filesystem STR file (2048-byte Form-1 sectors,
  the `legaia-extract` shape) as **video only** - the extract truncates the interleaved audio.
- **`play-str MOV/MV1.STR --disc <bin>`**: resolves the movie inside the disc image and plays it
  **with its interleaved XA audio** in sync (raw 2352-byte sectors).

The loop:

1. Read the stream once: the video frames as bitstreams and (disc mode) the decoded audio track
   (`cutscene_av::decode_str_av_from_disc` / `decode_str_video_only`). A frame's picture is decoded
   when it is due (`cutscene_av::MovieFrames`), in `play-window` too, so a movie starts at once.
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

A field script starts a movie through one op; the trigger assignment per scene is disc-sourced.

- [Cutscene: the field-VM FMV trigger](cutscene/fmv-trigger.md) - the op that starts a movie, every static site, the per-STR corpus and the port's trigger flow.

## In-engine 3D opening (the five-scene New-Game chain)

The New Game opening is five ordinary field scenes rendered in 3D, driven by their scripts:

- [Cutscene: the in-engine 3D opening](cutscene/opening.md) - the five-scene New Game chain, how its records spawn and the `opdeene` timeline record.
- [Cutscene: inline narration and the crawl roller](cutscene/narration.md) - the narration format and `FUN_80037174`'s crawl roller, its operands and the Seru caption.
- [Cutscene: the timeline execution model](cutscene/timeline-model.md) - how retail runs a timeline: camera configure, the smooth camera, build census and roll.
- [Cutscene: record pacing on the 60 Hz sub-clock](cutscene/record-pacing.md) - the sub-clock that paces timeline records.
- [Cutscene: timeline execution in the port](cutscene/timeline-port.md) - how the port executes the timeline and why the ending vignettes refuse the pad.
- [Cutscene: the credits hold for each scene load](cutscene/credits-hold.md) - the hold the credits run take for each scene load.
- [Cutscene: per-actor channels of the vignette actors](cutscene/vignette-actors.md) - the per-actor channels the vignette actors run.
- [Cutscene: the op 0x4C 0x12 tint, the effect colour and the sepia grade](cutscene/tint-sepia.md) - the tint, op `0x34` sub-0's effect colour, the measured beat and the gold prologue grade.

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

`P2[6]` ends by seating Vahn on tile `(92, 62)`, whose walk-on trigger starts `P2[20]`: the Elder
leaves Mei's house, then Val and Nene talk before its door.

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

The shatter / swirl between an encounter trigger and the battle scene runs in its own overlay:

- [Cutscene: the field-to-battle transition](cutscene/battle-intro.md) - the transition tick and handoff, style choice and length, the frame it owns, the mode-8 window and the starburst.
- [Cutscene: what the transition styles draw](cutscene/battle-intro-styles.md) - the per-style draws and style 2's emitter.

## Script-cutscene helpers (`overlay_cutscene_dialogue`)

The helper functions scripted cutscenes call from `overlay_cutscene_dialogue`.

- [Cutscene: script-cutscene helpers](cutscene/script-helpers.md) - `overlay_cutscene_dialogue`: the leader swap, the colour-word rotation, the tween and the emitter.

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
