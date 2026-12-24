# Asset extraction

`legaia-extract` turns your Legend of Legaia disc image into ordinary files:
textures as PNG, streamed audio as WAV, dialog data and the raw entries of the
game's archive. Other tools on this page convert models to OBJ and sound banks
to WAV. The project contains no game data, so the tools always need a disc you
supply.

```bash
cargo build --release
./target/release/legaia-extract "/path/to/Legend of Legaia (USA).bin" --out extracted
```

The input is a raw Mode 2/2352 `.bin` dump. A `.cue` sheet also works and is
resolved to the BINARY track it refers to. The output folder, `extracted/`, is
ignored by git.

## Top-level pipeline

`legaia-extract` (in [`crates/extract`](../../crates/extract/README.md)) runs
these stages in order. Each one reads what an earlier one wrote.

```mermaid
flowchart LR
    bin["disc .bin"] --> verify["print SHA-256"]
    verify --> disc["ISO 9660 walk"]
    disc --> prot["split PROT.DAT"]
    prot --> cat["categorize entries"]
    cat --> stream["extract streaming sub-assets"]
    stream --> png["TIM to PNG"]
    bin --> xa["CD-XA demux to WAV"]
    prot --> tsv["TIM catalogs"]
    prot --> font["dialog font"]
```

| Stage | Writes | Skip flag |
|---|---|---|
| Hash the image: print its SHA-256 and region. This stage does not say whether the hash is a known one; [`disc-extract verify`](../guides/getting-started.md#checking-the-disc-image-from-a-terminal) does | - | `--skip-verify` |
| Walk ISO 9660, copy every file | `PROT.DAT`, `CDNAME.TXT`, `SCUS_942.54`, `XA/`, ... | - |
| Split `PROT.DAT` into its 1233 entries | `PROT/####_<name>.BIN` | - |
| Categorize each entry by format | `PROT/categorize.json` | - |
| Extract DATA_FIELD streaming sub-assets | `streaming/####_<name>/chunk##_<TYPE>/` | - |
| Convert the streaming containers' TIMs to PNG | `.png` beside each `.tim` | `--skip-png` |
| Demux CD-XA audio per channel | `XA_WAV/` | `--skip-xa` |
| Write the texture inventories | `prot_tim_catalog.tsv`, `prot_tim_deep_catalog.tsv` | `--skip-catalog` |
| Build the dialog-font artifacts | `font/` | `--skip-font` |

`--verbose` prints one line per file written. `--all-textures` adds one
stage: every TIM in every PROT entry, raw or LZS-compressed, written as `.tim`
+ `.png` under `tim_scan/` (`asset tim-scan` and `tim convert-dir` in one step).

Output lands in `./extracted/` (gitignored):

```
extracted/
├── PROT.DAT                       - raw archive copy
├── CDNAME.TXT                     - entry name map
├── SCUS_942.54                    - executable
├── prot_tim_catalog.tsv           - flat TIM inventory (see `asset tim-catalog` below)
├── prot_tim_deep_catalog.tsv      - TIMs inside LZS-compressed sections
├── PROT/                          - per-PROT-entry files (1233 entries, named via CDNAME).
│                                     Each file is the entry's whole sector footprint,
│                                     so trailing-overlay tails (PROT 899's title-screen
│                                     overlay code) are present (see formats/prot.md).
│   ├── categorize.json            - per-class breakdown
│   └── ####_<name>.BIN
├── streaming/                     - DATA_FIELD streaming sub-assets, one dir per container
│   └── ####_<name>/               - chunk##_<TYPE>/ per chunk, plus _trailer.bin
│       ├── chunk##_TMD/####.tmd   - TMD/TMD2 chunks split into numbered meshes
│       ├── chunk##_TIM_LIST/####.tim  (+ .png unless --skip-png)
│       └── chunk##_<TYPE>/blob.bin    - opaque chunk types (MAN, MES, MOVE, VDF, ...)
├── font/                          - dialog-font artifacts (atlas/sheet PNGs, widths, metadata)
├── XA/                            - raw Form-1 .XA dumps (truncated audio; not listenable)
└── XA_WAV/                        - correctly-paced per-channel WAVs (one per (file_no, ch_no))
    └── XAn_fileN_chM.wav
```

The PNG step converts only the few textures that the streaming containers hold.
For the full set, export every texture and then convert them, with the two
commands that the summary at the end of a run prints (or use `--all-textures`):

```
asset tim-scan extracted/PROT --out extracted/tim_scan
tim convert-dir extracted/tim_scan
```

The `font/` step writes the files that `legaia-engine`, `asset-viewer field` and
`dialog`, and the site use to draw text. `font-extract --disc <bin-or-PROT.DAT>`
writes the same files on its own.

The CD-XA step reads the raw 2352-byte sectors of the disc image and writes one
WAV per `(file_no, ch_no)` channel, at the rate and stereo mode in each sector's
subheader. The files in `extracted/XA/` are not usable as audio. The disc-walk
step copies them as Form-1 files, which cuts every Form-2 audio sector from 2324
to 2048 bytes and mixes a file's channels into one stream. The USA disc has 34
files with 316 channels, all 4-bit at 37.8 kHz. The decoder is bit-exact. It
handles 4-bit groups only, and skips other channels with a warning.

## Per-stage tools

Each stage is also a separate program:

### Disc → files (`disc-extract`)

```bash
disc-extract extract /path/to/disc.bin extracted/
```

Walks ISO9660 and writes every file. See [disc + ISO9660](../formats/disc.md).

### PROT.DAT → entries (`prot-extract`)

```bash
prot-extract extract extracted/PROT.DAT extracted/PROT/ --cdname extracted/CDNAME.TXT
prot-extract list   extracted/PROT.DAT --cdname extracted/CDNAME.TXT
prot-extract locate extracted/PROT.DAT 0x17855 --in-entry 866 --cdname extracted/CDNAME.TXT
prot-extract retail-names extracted/CDNAME.TXT
prot-extract build-map --usa extracted --other extracted-fr -o SCES_019.44.map   # a PAL build's relocation map
```

`extract` splits PROT.DAT into its 1233 entries, with filenames from CDNAME, a
`manifest.json`, and an unpacked `tim/<entry>/` folder for each TIM pack. Each
`.BIN` holds exactly the entry's own sectors: `toc[p+3] - toc[p+2]`, the gap to
the next entry's start, which is the size the game's own routine returns. The
files cover the archive with no gaps and no overlaps. For example, the
title-screen overlay code of PROT 899 is inside its file. `--clamp-footprint` no
longer does anything and is accepted so that old commands keep working.

`list` prints the entry size beside `decl_span`, the older expression
`toc[p+5] - toc[p+3] + 4`, and marks with `ovr` the entries where that
expression reads into a neighbour (865 and 866 into the monster archive 867). An
offset measured with the older expression may name the wrong entry.

`locate` maps a byte offset (absolute, or inside a `.BIN` with `--in-entry`) to
the entry that contains it, and reports when the offset is past that entry's
end.

`retail-names` shows what the original game's loader reads from a `CDNAME.TXT`,
beside this project's more tolerant parse. Use it when editing that file. See
[CDNAME](../formats/cdname.md) and [PROT TOC](../formats/prot.md).

### LZS decode (`lzs-decode`)

```bash
lzs-decode raw --size N <file>          # standalone LZS body
lzs-decode container <file> <out_dir>   # multi-section player.lzs container, one file per section
```

See [LZS compression](../formats/lzs.md).

### TIM → PNG (`tim`)

```bash
tim info    <file>                      # header, CLUT block, image dims
tim convert <file> [-o out.png] [--clut N | --all-cluts]   # out defaults to <file>.png
tim convert-dir <dir> [-o <out_dir>]    # recursively convert every .tim under <dir>
```

### TMD analysis (`tmd`)

```bash
tmd info        <file>                    # header + object table
tmd dump-obj    <file> --out <file.obj>   # OBJ-with-faces export (one file, all objects)
tmd validate-prims <DIR>                  # bulk-walk every prim group, sanity-check
```

### VAB extraction (`vab`)

```bash
vab list    <file>                                  # find + describe every VAB
vab extract <file> --out <out_dir> [--wav] [--sample-rate 22050]   # VAG bodies (+ optional WAV)
```

### CD-XA demux → WAV (`xa`)

The decoder for streamed audio (`XA*.XA`). The pipeline uses `demux-disc-all`:

```bash
xa demux-disc-all <disc.bin> --out extracted/XA_WAV   # every .XA → per-channel WAV
xa demux-disc <disc.bin> --lba L --size S --out <dir>  # one .XA by LBA/size
xa info    <file.xa> [--channels stereo] [--sample-rate 37800]
xa convert <file.xa> [-o out.wav]                       # single Form-1 dump (must guess rate)
```

Use `demux-disc-all` instead of `convert` or `convert-dir`. It reads the raw
2352-byte sectors, splits them by `(file_no, ch_no)`, and takes the rate and
channel mode from each sector's CD-XA subheader instead of guessing one rate for
the file. See [XA audio](../formats/xa.md).

### Sub-asset extraction (`asset`)

This program identifies the format of each entry and extracts what is inside it:

```bash
asset categorize     <DIR> [--out categorize.json]    # per-class breakdown
asset disc-map       <disc.bin> [--out f.json]        # layout map (files, PROT entries, classes) for site/disc-map.json
asset extract        <file> --out <out_dir>           # streaming-format chunks → individual files
asset stream         <file>                           # walk DATA_FIELD chunks, no extraction
asset describe       <file>                           # container TOC (player.lzs-style descriptor header)
asset effect-bundle  <file>
asset tmd-scan       <DIR>                            # bulk byte-search for TMD magic
asset tim-scan       <DIR>                            # bulk byte-search for TIM magic (per-entry, lenient)
asset tim-catalog    <PROT.DAT> [--out f.tsv|f.json]  # flat strict-validated TIM catalog (jPSXdec parity)
asset tim-deep-catalog <PROT.DAT> [--out f.tsv|f.json] # TIMs inside LZS-compressed sections
asset slot-art       <0975_*.BIN> <1200_*.BIN> --out <dir>  # casino slot machine art + manifest
```

`tim-catalog` scans the whole `PROT.DAT` image and checks each TIM strictly (see
[`formats/tim.md`](../formats/tim.md#strict-validation-what-counts-as-a-tim)).
It maps each one to the PROT entry and offset that contain it, or to the
system-UI area that no entry covers. It finds the same set as an independent
reference decoder, and a disc-gated test compares it with the committed catalog.
`--rollup` prints the count and digest that the test checks.

`tim-deep-catalog` finds the textures that the first catalog cannot: it
decompresses every entry and lists the TIMs inside each decoded section. Most
character and scene textures are stored that way. Each row is identified by
`(entry, LZS section, offset-in-section)`. A row is accepted only when the
decompressed bytes parse strictly and also decode to RGBA, because LZS decoding
without an error does not show that the input was valid (the ring buffer starts
as zeros). It has its own committed catalog and disc-gated test. See
[`formats/tim.md`](../formats/tim.md#deep-catalog-tims-inside-lzs-compressed-sections).

`slot-art` decodes the casino slot machine's graphics and scene data from the
slot overlay (PROT 0975) and its art pack (PROT 1200). It writes the 10 reel
symbols and 10 bonus numerals (each through its own CLUT column), the payline
lamps, medallions, reel-stop pedestals and marquee billboards, the 21 dot-matrix
messages, the paytable board and the digit strip. `slot-machine.json` holds the
payout table, the geometry tables and the original projection constants
([`minigame-slot-machine.md`](../subsystems/minigame-slot-machine.md)). The
VRChat world kit's cabinet builder uses these files
([`scripts/vrchat-world/`](../../scripts/vrchat-world/README.md)). The output is
game data and is never committed.

### Dialog text (`mes`)

```bash
mes info     <file>                # a decompressed scene MAN
mes disasm   <file> --start 0x...
mes boxes    <file> --start 0x...
```

### Move tables (`mdt`)

```bash
mdt classify <file>                       # detect runtime-buffer vs flat-record layout
mdt records  <file> --limit 8
mdt slots    <file> --limit 8
```

`asset` also has analysis subcommands with their own pages: `asset account`
([byte accounting](byte-accounting.md)), `asset overlay` ([static overlay
pipeline](static-overlay-pipeline.md)) and `asset field-op-census` ([field-op
census](field-op-census.md)).

## Disc-gated tests

The extraction layer's integration tests touch a real disc and only run when `LEGAIA_DISC_BIN` points at a valid `.bin`:

- `crates/iso/tests/disc_pipeline.rs`: the disc walk, the file count and the SHA-256 of key files.
- `crates/iso/tests/ecc_real.rs`: rewritten sectors keep valid EDC/ECC.
- `crates/prot/tests/archive_tiling_real.rs`: the entries cover PROT.DAT exactly.
- `crates/extract/tests/validation_suite.rs`: the full pipeline, the PROT entry count, sub-asset totals and a TIM round trip.

```bash
LEGAIA_DISC_BIN="/path/to/Legend of Legaia (USA).bin" cargo test --workspace
```

Without the variable, each of them skips and passes, so that CI works without
game data. Do not change that. The same pattern covers the rest of the
workspace's disc tests; list them with
`grep -rl LEGAIA_DISC_BIN crates/*/tests`.

## Asset viewer

`asset-viewer` opens the extracted files:

```bash
# Single TIM (a `tim-scan` hit, or a PROT entry starting with a TIM)
asset-viewer tim extracted/tim_scan/<entry>/raw_off<HEX>_<W>x<H>_<BPP>bpp.tim

# TIM at a non-zero offset within a larger file. Use this for TIMs in
# the unindexed pre-`init_data` gap of PROT.DAT (system-UI sprite
# sheet, menu-glyph atlas, etc.) - these aren't reachable through
# the `prot` browser because no TOC entry covers them.
asset-viewer tim extracted/PROT.DAT --offset 0x018E0 --clut 2   # system-UI panel CLUT
asset-viewer tim extracted/PROT.DAT --offset 0x018E0 --clut 7   # system-UI cursor CLUT
asset-viewer tim extracted/PROT.DAT --offset 0x11218 --clut 13  # menu-glyph atlas, "Load" text CLUT

# A Legaia TMD as a 3D mesh (auto-rotating)
asset-viewer tmd extracted/streaming/<entry>/chunk##_TMD/####.tmd

# Directory of TMDs (N/P/PgDn/PgUp to cycle)
asset-viewer tmd extracted/streaming

# Battle bundle (paired TIMs auto-loaded for correct CLUTs)
asset-viewer tmd extracted/streaming/<character> --bundle battle

# A VAB sample
asset-viewer vab extracted/PROT/<entry>.BIN --offset 0xN --sample N

# PROT entry browser (auto-detects format per entry)
asset-viewer prot extracted/PROT.DAT --cdname extracted/CDNAME.TXT
```

See [`subsystems/engine.md`](../subsystems/engine.md) for the engine port architecture.
