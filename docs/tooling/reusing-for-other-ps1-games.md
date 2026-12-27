# Reusing the code for another PS1 game

Part of this project's code deals with the PlayStation in general and can be
used for other games. It covers the disc's sector layout, Sony's file formats
(TIM, VAB, SEQ, XA, STR), the GTE and SPU hardware (the geometry coprocessor and
the sound chip), and emulator save states. This page says which crates and
scripts can be reused for another title. It also lists the assumptions about
Legend of Legaia that would be wrong for a second game. [The porting
method](../porting-by-reimplementation.md) and [Checking a port against the
original](retail-oracle-method.md) describe the working method, which does not
depend on the game.

Every crate falls into one of three classes, according to its source code:

| Class | Means |
|---|---|
| **Generic PS1** | Works on any PSX disc or any file of that format. |
| **Generic, Legaia quirks** | Reads Sony's format or models Sony's hardware, but assumes something that Legaia does. Each of these quirks is named below. |
| **Legaia-only** | Handles Legaia's own containers, data or runtime. Useful as an example to read. |

The package name follows the class: the standalone Generic PS1 and
Generic-with-quirks crates are named `psx-*` (lib `psx_*`), everything else
`legaia-*`. The two engine crates with a generic core (`legaia-engine-audio`,
`legaia-render-kernels`) keep the engine's prefix. Directory names under
`crates/` have no prefix in either case.

## Depending on a crate

Nothing here is published to crates.io. Add a crate as a git dependency and
turn off its default `cli` feature so the command-line dependencies (`clap`,
and for some crates other Legaia crates) stay out of your build:

```toml
[dependencies]
psx-tim = { git = "https://github.com/AndrewAltimit/legend-of-legaia-re", default-features = false }
psx-iso = { git = "https://github.com/AndrewAltimit/legend-of-legaia-re", default-features = false }
```

Every crate is `MIT OR Unlicense`. The CLI binaries build with
`cargo build --release -p <crate>` and land in `target/release/`. None of them
contains Sony bytes. Unless noted, none needs a Legaia disc to run on another
game's files.

## The crates at a glance

| Crate | Class | Entry point | CLI (`cli` feature) |
|---|---|---|---|
| [`psx-iso`](../../crates/iso/README.md) | Generic PS1 | `raw::RawDisc::open`, `iso9660::{read_volume, walk_files}`, `image::walk_iso_files`, `write::encode_mode2_form1_sector` | `disc-extract list` / `extract` |
| [`psx-xa`](../../crates/xa/README.md) | Generic PS1 | `demux::demux_raw_sectors`, `decode`, `StreamingDecoder`, `write_wav` | `xa` |
| [`psx-bytes`](../../crates/bytes/README.md) | Generic PS1 | `u16_le` / `u32_le` / ... returning `Option` | - |
| [`psx-tim`](../../crates/tim/README.md) | Generic, Legaia quirks | `parse`, `parse_strict`, `decode_rgba8`, `encode::encode_replacement`, `vram::Vram` | `tim info` / `convert` / `convert-dir` |
| [`psx-vab`](../../crates/vab/README.md) | Generic, Legaia quirks | `parse`, `find_vabs`, `decode_vag`, `write_wav` | `vab list` / `extract` |
| [`psx-seq`](../../crates/seq/README.md) | Generic, Legaia quirks | `Seq::parse`, `parse_header_with_len`, `read_vlq` | `seq info` / `events` / `json` / `find` |
| [`psx-lzs`](../../crates/lzs/README.md) | Generic, Legaia quirks | `decompress`, `compress`, `compress_optimal` | `lzs-decode raw` / `scan` / ... |
| [`psx-mdec`](../../crates/mdec/README.md) | Generic, Legaia quirks | `MdecDecoder::decode_frame`, `str_sector::StrFrameAssembler`, `str_av::demux_str_av` | `mdec scan-str` / `decode-str` / ... |
| [`psx-mednafen`](../../crates/mednafen/README.md) | Generic, Legaia quirks | `SaveState::from_path`, `main_ram`, `gpu::PsxGpu`, `spu::PsxSpu` | `mednafen-state` |
| [`psx-pcsx-redux`](../../crates/pcsx-redux/README.md) | Generic, Legaia quirks | `SaveState::from_path_structural`, `gpu::PcsxGpu::from_path`, `fixture::SyntheticState` | `pcsxr-state --game generic` |
| [`psx-ram-image`](../../crates/ram-image/README.md) | Generic, Legaia quirks | `diff::diff_ram`, `bisect::bisect_first_bad`, `prim_pool::decode`, `ram_slice`, `GameProfile` | - |
| [`psx-retail-exec`](../../crates/retail-exec/README.md) | Generic PS1 | `Cpu::call`, `Cpu::hook`, `Cpu::calls`, `gte::Gte` (the hardware-exact GTE); the Legaia comparisons are only in its tests ([method](retail-kernel-differential.md)) | - |
| [`legaia-engine-audio`](../../crates/engine-audio/README.md) | Generic, Legaia quirks | `spu::Spu`, `Sequencer::new(seq, bank)`, `vab_bind::VabBank::upload` | `note-trace` |
| [`legaia-render-kernels`](../../crates/render-kernels/README.md) | Generic module in a Legaia crate | `gte::Gte`, `gte::Camera`, `gte::gte_divide`, `vram_capture` | - |
| [`legaia-tmd`](../../crates/tmd/README.md) | Legaia-only | `parse` (Legaia variant only) | `tmd` |
| [`legaia-container-formats`](../../crates/container-formats/README.md) | Legaia-only | `parse_streaming`, `pack`; `tim_scan` is generic | - |

Four more crates carry one generic module each inside a Legaia crate: the
memory-card walker `legaia_save::card` (a 128 KiB PSX card's directory frames
and block chains), the PPF 3.0 writer and applier `legaia_disc_patch::ppf`
(`diff_runs`, `write_ppf3`, `apply_ppf`), the R3000 instruction encoders and
small simulator `legaia_code_hooks::{mips, mips_sim}`, and the GameShark text
and Mednafen `.cht` parsers in `legaia-cheats` (its address classifier is
Legaia's RAM map). `disc-patch` and `code-hooks` depend on Legaia format
crates, so for those two, copying the module is lighter than depending on the
crate.

## Generic PS1 crates

### `psx-iso`

A raw Mode 2/2352 `.bin` (or its `.cue`) reader, an ISO9660 walker that
resolves names the way the console does (case-insensitive, `;1` stripped), and
the write side: `encode_mode2_form1_sector` recomputes EDC and P/Q ECC by the
ECMA-130 math, `encode_mode2_form2_sector` the Form 2 EDC, and
`patch_file_logical` rewrites bytes inside a file and re-encodes every touched
sector. `region::parse` reads the product code off `SYSTEM.CNF`; `sniff`
explains why a picked file is not a raw dump (`.iso`, `.chd`, `.pbp`, ECM).
`image` is the borrowed-slice reader with no `std::fs`, so it builds for
`wasm32`.

Four things name Legaia and are easy to step around:

- `image::extract_prot_dat`, `extract_cdname_txt` and `extract_scus` are
  shorthands for Legaia's root files. Use `iso9660::read_file_in_image(image,
  name)` or `find_path_in_image(image, "DIR/FILE.EXT")` instead.
- `disc-extract verify` knows only Legaia's image hash; pass `--expected`.
- `relayout::grow_prot_dat` grows one file by whole sectors and renumbers every
  ISO9660 reference after it. The mechanics are generic, but its safety rests
  on a fact proved for Legaia only: no executable carries an absolute LBA for a
  file after the grown one ([`disc.md`](../formats/disc.md#full-iso-relayout)).
  A game that seeks by hard-coded LBA breaks when its files move. Search its
  executable for the LBAs first.
- `grow_prot_dat_by_name` looks up `PROT.DAT` by name.

### `psx-xa`

CD-XA ADPCM: the 128-byte sound group, 4- and 8-bit units, mono and stereo,
37.8 / 18.9 kHz, decoded bit-identically to jPSXdec's reference decode.
`demux::demux_raw_sectors` splits interleaved raw sectors by file / channel
from their subheaders, `StreamingDecoder` decodes incrementally. The one
Legaia-shaped helper is `demux_disc_all`, which only visits files whose names
end in `.XA`; a game that interleaves its XA inside `.STR` files or a big
archive should feed `demux_raw_sectors` or `demux_disc_range` the raw sectors
itself.

### `psx-bytes`

Bounds-checked little-endian readers that return `Option`. No dependencies.

## Generic crates with Legaia quirks

### `psx-tim`

The TIM parser, PNG export and PNG-to-TIM encoder are Sony's format end to end.
`parse_strict` reproduces jPSXdec's TIM detector, which makes it a good carving
filter for any disc. One Legaia behaviour lives in the software VRAM model:

- **`Vram::upload_tim` lands a CLUT block as a linear run along row `fb_y`**,
  not as a `w x h` rectangle: palette `i` of a multi-row CLUT goes to
  `(fb_x + 16*i, fb_y)`. That is what Legaia's loader does, pinned against
  retail VRAM; a stock `LoadImage` of the same block writes a rectangle. For
  another game, upload its CLUTs with `Vram::write_block` until a capture says
  which layout its loader uses.
- `parse_strict` bounds-checks the image rectangle but not the CLUT one,
  because Legaia parks NPC palettes at the framebuffer's bottom edge. That only
  makes the filter more permissive.

### `psx-vab`

`parse(buf, offset)` reads a standard, contiguous VAB (`pBAV`, version 7,
128 program slots, 16 tones per program, the 1-indexed VAG size table) and its
VAG bodies; `decode_vag` decodes SPU ADPCM. The quirk is the carriage, not the
format: on Legaia's disc every VAB is split across two chunks of a DATA_FIELD
stream, with a 4-byte chunk header between the header part and the bodies.
`parse_in_stream` and `vag_body_origin` exist for that. On a standalone VAB,
`parse` is the right call and the stream helpers report an error, which is the
signal to keep `parse`'s spans. A game that ships separate `.VH` / `.VB` files
needs them concatenated first ([`vab.md`](../formats/vab.md)).

### `psx-seq`

SEQ is libsnd's sequence format. Two behaviours differ from the shape the
public PsyQ notes describe, and both break a MIDI-minded parser:

- the header's version field is a `u32` big-endian (15-byte header);
  `parse_header_with_len` detects it (`u32 == 1`) and falls back to the 13-byte
  `u16` shape otherwise;
- meta events carry no length byte: tempo is `FF 51 tt tt tt`, end of track is
  `FF 2F`, and a meta latches `FF` as running status. An unknown meta type
  stops the track.

Both are what the libsnd SsAPI reader statically linked into `SCUS_942.54`
consumes (event decoder `FUN_80063CEC`), so other titles built on libsnd most
likely ship the same shape. No other title's SEQ is tested here. A file that
does carry SMF-style length bytes would read its `03` as the first tempo byte;
check one tempo event by hand before trusting a parse
([`seq.md`](../formats/seq.md)).

### `psx-lzs`

The decompressor is the classic LZSS family (4096-byte ring, 18-byte maximum
match, threshold 2, write cursor starting at `0xFEE`, LSB-first flag bits, a
12-bit absolute ring position and a 4-bit length), traced from `FUN_8001A55C`.
What is Legaia's:

- the ring starts **zero-filled**; the textbook LZSS initialises it to spaces
  (`0x20`). A game whose decoder pre-fills spaces decodes differently in the
  first 4 KB;
- no length prefix or end marker: the output size comes from the caller;
- the `.lzs` container header (`decompress_container`) is Legaia's.

Compare the target's decompressor against these parameters before reusing the
crate. Because the zero ring turns most random input into plausible output,
"decompresses without error" proves nothing: magic-check the decoded bytes
([`lzs.md`](../formats/lzs.md)). `compress` / `compress_optimal` emit streams
any decoder with these parameters accepts.

### `psx-mdec`

`str_sector` parses the standard STR video-sector header (`0x0160` / `0x8001`)
and assembles multi-sector frames; `str_av::demux_str_av` pairs the frames with
the interleaved XA; `analyze_str_timing` recovers the frame rate from the
sector stride at the 2x CD rate. Those carry to any STR. The decoder does not:

- `MdecDecoder::decode_frame` decodes the **Iki** bitstream (an LZSS-packed
  per-block qscale/DC table ahead of an AC-only bitstream), which only a
  handful of titles use. Most PSX movies are STRv2/v3.
- A STRv2 frame shares Iki's `0x3800` word at `+2`, so `decode_frame` does not
  reject it: it reads the version field as an LZSS size and returns a blank or
  garbage frame without an error. Check `frame[6..8]` (2 or 3 means STRv2/v3)
  before calling it.
- `strv2_decode::decode_frame` does decode STRv2/v3, but against the VLC
  lookup table `strv2_table` unpacks out of Legaia's STR overlay (PROT 0970).
  Another game needs its own copy of that table.
- `st_ring` / `str_player` model how Legaia drives the `St` streaming library
  (ring size, segment windows of `MV3.STR`).

### Emulator save states: `psx-mednafen`, `psx-pcsx-redux`, `psx-ram-image`

The three crates split into a generic reader and a Legaia anchor layer.

- **Mednafen.** `SaveState::from_path` walks the `MDFNSVST` section index of
  any PSX state; `main_ram_structured()` returns `MAIN.MainRAM.data8`, and
  `PsxGpu` (VRAM, display registers) and `PsxSpu` (SPU RAM, voices, reverb)
  read their sections structurally. `main_ram()` falls back to a search for
  Legaia's strings when the entry is missing; `main_ram_with_anchors(exe,
  profile)` is that fallback with another game's executable and strings. The
  CLI binary, unlike the library, pulls in `legaia-actor-formats` and
  `legaia-cheats`, and its `identify`, `display-list`, `write-taxonomy`,
  `clut-trace`, `prim-dispatch-*` and `world-map-camera` subcommands are
  Legaia's; `extract`, `diff`, `bisect`, `trace`, `watch`, `vram-dump`, `spu`
  and `prim-trace` (given an explicit `--pool-base` / `--pool-end`) are not.
- **PCSX-Redux.** Main RAM, the GPU snapshot (`gpu::PcsxGpu`: VRAM plus the
  GP1 control log) and the hardware blob behind `SaveState::scratchpad` are
  all found by walking the state's protobuf for members of known length: RAM
  is the first member of at least 2 MiB in the one submessage that also holds
  the 64 KiB hardware region. That reads only the emulator's layout, so any
  game's state opens with no executable (`SaveState::from_path_structural`,
  or `pcsxr-state --game generic`). The Legaia anchor search survives as the
  fallback for a payload the walk does not recognise, and a disc-gated test
  checks that the two land on the same offset for every library state.
  `SaveState::from_sstate_bytes_with_anchors(bytes, exe, profile)` is that
  fallback for another game. The scene / mode / player accessors read
  Legaia's globals; `identity_with(profile)` asks a different profile.
- **`psx-ram-image`.** `diff::diff_ram` (the watchpoint-equivalent diff of
  two RAM images), `bisect::bisect_first_bad`, `ram_slice` and
  `prim_pool::decode` / `chain_walk` (the libgpu primitive pool and ordering
  table) take any 2 MiB image. What a reader needs to know about the game is
  a `profile::GameProfile`: the anchor strings for the fallback RAM search,
  how to identify a state from its globals, and the scenario manifest's
  default save-file name and directory variable. `GenericGame` knows none of
  them; `game_anchors::Legaia` is this project's, and every API that predates
  profiles uses it, so Legaia callers see no change.
  `extract::main_ram_via_exe_anchors(payload, exe, strings)` takes any game's
  strings and reads the load address from the `PS-X EXE` header, and
  `ScenarioManifest::parse_toml_for(text, profile)` fills an absent
  `[defaults]` field from the profile (a manifest may also set
  `mcs_dir_env` itself). `prim_dispatch` and `source_hunt` stay Legaia's.

### A worked example

[`crates/pcsx-redux/examples/bring_your_own_game.rs`](../../crates/pcsx-redux/examples/bring_your_own_game.rs)
runs the generic crates on inputs built in code, none of them from a game:
a 4-bit TIM with its CLUT through `parse_strict`, `decode_rgba8` and
`write_png`; a SEQ through `Seq::parse`; a two-directory ISO9660 image
mastered as Mode 2/2352 sectors with `write::encode_mode2_form1_sector` and
read back by both the in-memory walker and `RawDisc`; and a made-up game's
PCSX-Redux and mednafen states, opened structurally, diffed with `diff_ram`
and bisected for the capture where a value changed. `cargo run -p
psx-pcsx-redux --example bring_your_own_game -- <out_dir>` writes the PNG
and the `.bin`; the image lists and extracts under `xorriso` once its user
data is pulled out, so it is a real ISO9660 volume, not one only this reader
accepts. The test `tests/bring_your_own_game.rs` runs the same code in CI.

The SEQ step is the one to read closely. It builds the shape `psx-seq`
parses (a 13-byte header with a `u16` version, meta events without a length byte), the shape that libsnd's reader in Legaia's executable expects. No
other title's SEQ file is tested in this repository, so the step is not
evidence that a second game ships this shape. It also shows a common error: an SMF-style tempo event (`FF 51 03 tt tt tt`) does not read as the right
tempo, so check one tempo event of your own files by hand first.

### `legaia-engine-audio`

`spu::Spu` is a from-scratch SPU: 24 voices, 512 KiB SPU RAM with the transfer
engine, ADSR, Gaussian interpolation, the register-driven reverb network with
the libspu presets, CD input mixing. It does not model pitch modulation, noise
or FM, because Legaia never enables them; a game that does needs those added.
`Sequencer::new(seq, bank)` plays one libsnd SEQ against one `VabBank`
(`vab_bind::VabBank::upload` puts the VAG bodies into SPU RAM), with libsnd's
loop markers (controller 99, values 20 / 30) read from the stream, on an
integer clock. Those are libsnd-shaped, not Legaia-shaped.

The rest of the crate is Legaia's runtime: `battle_voice`, `shout`,
`xa_clip_bank`, `duck`, `bgm_tail`, `seq_slots`, `sfx_ring`, `spu_layout`. The
crate also lists `legaia-prot` as a plain dependency, although only the
`note-trace` binary names it, so a library build still compiles the PROT
reader. `AudioOut` is the cpal output; `WebAudioOut` sits behind the
`audio-webaudio` feature on `wasm32`.

### `legaia-render-kernels::gte`

`gte::Gte` is a register-level GTE: data and control registers with `mtc2` /
`mfc2` / `ctc2` / `cfc2` / `lwc2` / `swc2`, every command (`RTPS`, `RTPT`,
`NCLIP`, `MVMVA`, `NCS`, `NCT`, `NCDS`, `NCDT`, `NCCS`, `NCCT`, `CC`, `CDP`,
`DPCS`, `DPCT`, `DCPL`, `INTPL`, `SQR`, `OP`, `GPF`, `GPL`, `AVSZ3`, `AVSZ4`),
the FLAG bits, per-command cycle costs, and the Unsigned Newton-Raphson
perspective divide (`gte::divide`) the hardware really runs. Its divide,
`NCLIP`, `AVSZ`, `SQR`, `OP` and `MVMVA` match the hardware; its `RTPS` /
`RTPT` work in the struct's own q19.12 scale and its colour ops do not follow
the hardware's MAC / IR / FIFO steps, so a second title wanting a
register-exact GTE takes `psx-retail-exec`'s `gte` instead
([the comparison](retail-kernel-differential.md#the-gte)). `psx_sin` /
`psx_cos` reproduce the q3.12 trig values without the lookup table the executable carries.
`vram_capture` quantises an RGBA8 frame to BGR555 and blits it into a
`psx_tim::Vram` rect.

The module is generic; the crate is not. `render-kernels` depends on Legaia's
camera, VM and format crates, and `gte::camera_relative` uses Legaia's camera.
Vendoring `src/gte/` without `camera_relative.rs` is the practical route.

## Legaia-only crates

- **`legaia-tmd`** reads Legaia's TMD variant, not Sony's. `parse` requires
  bit 31 of the `id` word (Legaia's `0x80000002`) and rejects a stock
  `0x00000041` TMD, whose offset mode lives in the `flags` word instead; and
  the primitive walker `legaia_prims` reads Legaia's grouped primitives (an
  8-byte group header and a per-mode descriptor table), not stock packets. The
  object table and `SVECTOR` layout are shared, so the crate is a starting
  point for a stock reader, not one ([`tmd.md`](../formats/tmd.md)).
- **`legaia-container-formats`** is Legaia's container layer: the asset-type
  dispatcher, DATA_FIELD chunk streams, the pack format, the sound bundles. Its
  `tim_scan` (carve every TIM out of a buffer through `parse`) is generic but
  brings the crate's Legaia dependencies with it.
- `prot`, `mes`, `anm`, `mdt`, `art`, `font`, the format-family crates and
  every `engine-*` crate describe Legaia's own data and runtime.

## Emulator automation scripts

**PCSX-Redux probes** ([`pcsx-redux-automation.md`](pcsx-redux-automation.md)).
`scripts/pcsx-redux/lib/probe/` is a Lua library over PCSX-Redux's Lua API with
no Legaia knowledge in most of its modules: `mem` (RAM reads), `bp`
(breakpoints), `pad` (button overrides), `sstate` (load gzipped or bare
states), `sm` (the boot / arm / capture / quit driver every probe runs),
`step` (instruction trace and write attribution), `watch`, `csv`, `snapshot`,
`spu`, `prim_scan`, and `spec` / `toml` (declarative `.probe.toml` probes). The
Legaia parts are `version` (fingerprints USA `SCUS_942.54` code before a probe
arms), `battle_state`, the `symbols` table generated from this project's Ghidra
database, and the `LEGAIA_*` environment-variable names. `run_probe.sh`
launches the emulator with a BIOS, an image and an autorun script, and stages
the image in a private directory so a `.ppf` beside it is never applied by
accident; its defaults point at Legaia paths. The `autorun_*.lua` probes are
Legaia-specific worked examples of the pattern.

**Mednafen** ([`mednafen-automation.md`](mednafen-automation.md)).
`run-mednafen.sh` (launch with a state and an input movie),
`state-diff.py` and `watchpoint-bisect.py` wrap the generic `mednafen-state`
subcommands. The rest of `scripts/mednafen/` reads Legaia structures.

A probe with hard-coded addresses that runs on the wrong build or region returns
a CSV of plausible but wrong values, with no error. Check a few words of code
that is always in memory first, as the `version` guard does.

## Reusing the checks

The practices behind the checks do not depend on Legaia, and [Checking a port
against the original](retail-oracle-method.md) describes them for any game. The
code that carries them out can be reused only in part. Some of it is general to
the PlayStation or needs only git, and some of it contains this game's addresses
throughout.

| Check | Can be reused | Specific to Legaia |
|---|---|---|
| [Routine differential](retail-kernel-differential.md) | `psx-retail-exec` as a crate: the R3000 interpreter, its GTE, call hooks and the entry ledger | The image loaders for `SCUS_942.54` and the PROT overlays, the `differential!` macro in the crate's tests, every comparison |
| [State corpus](retail-compare.md) | The state readers, the manifest (`psx_ram_image::scenarios`), the seed-and-score method | `legaia-parity`: every observable's address, the seeding, the channels |
| [Films](cast-sequence-oracle.md) | The probe library, the rule of pairing frames on the game's own clock, the per-vsync seed log | The probes' addresses, the action-state and module-phase keys, the cue ring |
| [Sound](../subsystems/audio/state-sweep.md) | The SPU and sequencer models, the state readers' SPU side, recording the emulator's output | The libsnd record addresses, the keying and cue differentials |
| [Ratchet integrity](ratchet-integrity.md) | `check-baseline-loosening.py`'s mechanism and ledger, `disc-test-tally.py`'s skip count | The `RULES` table of this repository's baselines, the `LEGAIA_*` variable names |
| [Revert scan](build-and-test-speed.md#the-full-gate) | `revert-scan.py` as it is; it reads only git | Nothing |
| [Disc denominators](disc-coverage.md) | The counting method, `psx-iso` for the walk | The PROT archive, the overlay map, the format classes |
| [Port catalog, provenance](port-catalog.md) | The `// PORT:` tag convention, deriving status from the tree, gating the delta | The dump corpus layout and its address ranges |
| [Full-game ladder](full-game-ladder.md) | Tiers per story segment, a continuous run, a seed set | The scripted player, the milestones, the saves |
| [Determinism, soak](determinism-replay.md) | A pad-transition text file, the twice-run test, seeded random play with detectors | Both drive this engine's session |
| [Host pair, frame hash, cost ratchet](host-drift.md) | The methods: paired hosts, hashed frames, counted costs | The scripts drive this project's window and play page |
| [Doc and shell checks](doc-density.md) | `check-doc-density.py`, `check-md-links.py`, `check-shell-observer-traps.py` | The paths they scan |

Two of these are the best to start with:

- **The routine differential** needs only the executable's bytes and an
  interpreter, so it works before any engine runs, and `psx-retail-exec`
  contains nothing specific to Legaia.
- **The two rules for baselines** (a baseline may not loosen without a ledger
  entry, and a skipped test is not a pass) take an afternoon to set up and
  protect every score that comes after.

[The table of checks](porting-by-reimplementation-checks.md) lists every check
with the problem it finds.

<a id="traps-any-ps1-project-meets"></a>

### Common errors in PS1 projects

- Ghidra does not resolve MIPS `lui` / `addiu` pairs as references, so a search
  for references misses heavily used globals ([Ghidra in Docker](ghidra.md)).
- A save state keeps the memory of the disc that started it, and PCSX-Redux
  applies a `.ppf` file beside the image ([keeping save states
  trustworthy](retail-oracle-method.md#keeping-save-states-trustworthy)).
- A function with no caller in the executable is usually called from an overlay
  ([functions with no visible
  caller](retail-oracle-method.md#functions-with-no-visible-caller), [overlay
  capture](overlay-capture.md)).
- Ghidra's C is wrong in repeatable ways, all of them specific to MIPS and
  Ghidra and not to Legaia ([decompiler
  artifacts](ghidra.md#decompiler-artifacts-that-have-produced-false-claims)). A
  wrong overlay base also changes `jal` targets ([call-target
  integrity](call-target-integrity.md)) and printed addresses ([dump corpus
  integrity](dump-corpus-integrity.md)).
- A shell command that watches a process can mislead: a pipe returns the exit
  status of the wrong stage, and `pgrep -f` matches its own caller ([shell
  observer traps](shell-observer-traps.md)).
