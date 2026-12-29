# Getting started

How to download the desktop release, prepare a disc image and start the game,
and how to extract the textures, music and models from your disc. You do not
need to build anything from source.

## Choose a starting point

| You want to | Do this |
|---|---|
| Play without installing anything | Open the [play page](https://andrewaltimit.github.io/legend-of-legaia-re/play.html) and choose your disc image. It runs the same engine in your browser. |
| Play on a computer | [Download the release](#download-and-unpack), then [start the game](#start-the-game). |
| Play on a phone, tablet or handheld | Install the Android app: [Playing on Android](android.md). |
| Play with mods | [Installing and using mods](installing-mods.md). |
| Browse or extract the game's assets | Use [Legaia Explorer](https://andrewaltimit.github.io/legend-of-legaia-re/guides/legaia-explorer.html), which needs no terminal, or [the command-line extractor](#extract-the-assets). |
| Randomize, mod or translate your disc | [Modding and translation](modding-and-translation.md), or [Translating the game](translating.md). |

Everything on this list needs a [disc image](#your-disc-image) of the game,
which you supply.

The game works with a [controller](playing-and-viewing.md#controller) (Xbox,
PlayStation, Switch and others, by USB or Bluetooth) or a keyboard, on the
desktop and in the browser. Phones and tablets also have on-screen buttons.

<a id="1-download-and-verify-the-archive"></a>

## Download and unpack

Open the [Releases
page](https://github.com/AndrewAltimit/legend-of-legaia-re/releases) and
download the archive for your system:

- Windows: `legaia-tools-<version>-x86_64-pc-windows-gnu.zip`
- macOS 11 or later, Apple silicon and Intel:
  `legaia-tools-<version>-universal-apple-darwin.tar.gz`
- Linux (glibc 2.28 or later):
  `legaia-tools-<version>-x86_64-unknown-linux-gnu.tar.gz`
- Linux on ARM: `legaia-tools-<version>-aarch64-unknown-linux-gnu.tar.gz`

![The Assets list of the latest release on GitHub: the Linux ARM, macOS, Windows and Linux archives, the Android APK, SHA256SUMS and the source code, each with its size](../../site/img/guides/release-assets.jpg)

The *Assets* list on the release page. Take the archive for your system; the
`.apk` is the [Android](android.md) app, and `SHA256SUMS` is for checking the
download.

Unpack the archive. It contains one folder:

| In the folder | What it is |
|---|---|
| `Legend of Legaia` (`.exe` on Windows, `.app` on macOS) | The game |
| `Legaia Explorer` (`.exe` on Windows, `.app` on macOS) | The asset browser and extractor |
| `README-PLAY.txt` | How to start both programs, and the controls |
| `LICENSE`, `LICENSE-MIT`, `THIRD-PARTY-LICENSES.txt` | The licenses |
| `packs/sample.lxpack` | The [Sample Expansion Pack](https://andrewaltimit.github.io/legend-of-legaia-re/guides/sample-pack.html): new maps, quests and fights made for the port |
| `command-line-tools/` | The command-line programs, including the engine, `legaia-engine`, and a `README.txt` that lists them |

Keep `command-line-tools` beside the two programs, because they start the game
from it.

### Checking the download (optional)

Each release includes a `SHA256SUMS` file. Download it into the same folder as
the archive and run:

```bash
sha256sum -c SHA256SUMS --ignore-missing
```

On a Mac the command is `shasum -a 256 -c SHA256SUMS --ignore-missing`.
[Tagged releases](../tooling/releases.md) describes how the archives are
built.

## Start the game

1. Double-click `Legend of Legaia` (`Legend of Legaia.exe` on Windows, `Legend of
   Legaia.app` on macOS). If your system warns about an unknown program, see
   [the first start on each
   system](https://andrewaltimit.github.io/legend-of-legaia-re/guides/desktop-apps.html#unpack).
2. Choose your disc image. The launcher checks it and remembers it.
3. Press *Play*. The game opens on its title screen.

The game starts with the port's enhancements on. To play it as it shipped, set
the launcher's first row, *Look and feel*, to *Original*. [Playing and
viewing](playing-and-viewing.md) covers the controls, and the [options
page](playing-and-viewing-options.md) covers each setting.

### Playing the Sample Expansion Pack

In the launcher, click *Mods*, select the sample pack under *Installed,
off* and press `Enter`. The button then reads *Mods: 1 on*, and *Play*
starts the game with the pack. Its entrance is in Rim Elm and opens when the
party reaches level 30, so a save from late in the game is the quickest way
in. The Journal (Select on the pause menu) tracks its quests. To go back to
the original game, press `Delete` on the button. [Playing an expansion
pack](playing-and-viewing.md#playing-with-an-expansion-pack) has more.

### Updates

When a newer release is out, the launcher shows an *Update to x.y.z* button
beside *Play online*, and Legaia Explorer shows one beside its *Play*.
Clicking it downloads the archive for your system, checks it against
`SHA256SUMS` and installs it over the unpacked folder. Your settings and saves
are kept ([details](../tooling/releases.md#updating-in-place)).

![The launcher with the disc ready: Play, then Play online beside a blue Update 1.67.0 button, Change disc, Options, Mods, Controls, Recent, Saves folder and Quit, the help box, and the option list on the right; the header reads version 1.66.0](../../site/img/guides/launcher-update.png)

The launcher with an update available: the blue button beside *Play online*.

<a id="2-check-your-disc-image"></a>

## Your disc image

The project includes no data from the original game. Every program reads a
disc image that you make from your own copy of *Legend of Legaia*: a raw
`.bin` file with all 2352 bytes of each sector (Mode 2/2352). The desktop
programs also accept the matching `.cue` sheet; the website takes the `.bin`.

### Making the disc image

- Windows: in ImgBurn, choose *Create image file from disc*.
- Linux and macOS: run `cdrdao read-cd --read-raw`, then `toc2cue`.

An ordinary `.iso` file has 2048-byte sectors, which leave out the movies and
voices, so the programs refuse it. [Desktop
apps](https://andrewaltimit.github.io/legend-of-legaia-re/guides/desktop-apps.html#disc-image)
has the full commands and a table of file types.

### Supported discs

| Disc | What works |
|---|---|
| USA, `SCUS-94254` | Everything. The project is built and measured against this disc. |
| A randomized or translated copy of the USA disc | Plays like the USA disc. |
| A translation patch (`.ppf`, `.xdelta`) or language pack (`.yaml`) | Applied by the launcher to a copy of your disc ([Playing in another language](installing-mods.md#playing-in-another-language)). |
| French, German, Italian or Spanish, `SCES-01944` to `SCES-01947` | Extracts and views like the USA disc. Plays experimentally in the desktop game, Legaia Explorer and the browser. |
| English European or Japanese | Recognised by name, but does not play. |

The French, German, Italian and Spanish discs play in their own language with
the PAL battle rewards. They run at the USA disc's pace unless you turn on
*PAL speed (50 Hz)*, an option that appears with a PAL disc. [PAL
builds](../reference/pal-builds.md#supported-features) lists what has been checked on
each.

The patcher, the randomizer, language packs and expansion packs are made for
the USA disc.

### Checking the disc image from a terminal

The launcher checks the disc for you, and *Check the disc for damage* on its
*Recent* page checks it again. To check it from a terminal, open one in
`command-line-tools` and run:

```bash
./disc-extract verify "/path/to/Legend of Legaia (USA).bin"
```

`disc-extract verify` compares the image's SHA-256 with a short list of known
images, and every sector with its own checksum. `legaia-extract` makes the same
check at the start of an extraction. A known USA image prints:

```
[ok] all 198433 sectors match their checksums
[ok] matches: Legend of Legaia (USA) - SCUS-94254 - Mode2/2352 .bin
```

Known French, German, Italian and Spanish images print the same line with
their own release and serial, marked `(experimental)`. Other results:

- `[damaged]`, with the number of bad sectors and the first file they are in.
  [Make the image again](#making-the-disc-image).
- `[unknown]`, below the image's SHA-256: the image does not match a known one.
  It may be another release, a copy made by a different program, or a bad read.
  The extraction tools still run on it, but their fingerprints and offsets and
  the randomizer's patches are for the USA disc.
- `not a Mode2/2352 disc image: <path>`: the file does not have whole sectors.
  [Make the image again](#making-the-disc-image).

<a id="3-extract-everything-in-one-shot"></a>

## Extract the assets

You do not need this step to play. It writes the disc's textures, audio,
scripts and data tables to ordinary files.

Without a terminal, open your disc in **Legaia Explorer** and use its
*Extract* view
([how](https://andrewaltimit.github.io/legend-of-legaia-re/guides/legaia-explorer.html#explorer-extract)).
From a terminal in `command-line-tools`, run:

```bash
./legaia-extract "/path/to/Legend of Legaia (USA).bin" --out extracted
```

This takes about five seconds on a modern machine and writes roughly 900 MB:

```
extracted/
├── PROT.DAT                 - the game's main archive, raw copy
├── CDNAME.TXT               - entry name map
├── SCUS_942.54              - the game executable (data-table source)
├── DMY.DAT, SYSTEM.CNF       - the disc's remaining root files
├── MOV/                     - FMV movies (MV1.STR ...)
├── XA/                      - streamed audio, raw sectors
├── PROT/                    - one file per PROT entry, plus categorize.json
├── streaming/               - sub-assets unpacked from streaming containers
├── XA_WAV/                  - streamed audio, one WAV per channel
├── font/                    - dialog-font atlas + widths (engine + viewer read this)
├── prot_tim_catalog.tsv     - texture inventory (raw TIMs)
└── prot_tim_deep_catalog.tsv - texture inventory (TIMs inside LZS)
```

[Extracting assets](extracting-assets.md) shows how to get textures, models,
music and other files out of this folder. The [asset
viewer](playing-and-viewing.md) and the [modding
tools](modding-and-translation.md) read either this folder or the disc image.

### Extraction steps and options

The program prints the disc image's SHA-256 and region, then runs eight steps,
each logged as `step N/8`:

1. List and copy the disc's 45 files (an ISO9660 file system).
2. Split `PROT.DAT`, the game's main archive, into its 1233 entries, named from
   `CDNAME.TXT`.
3. Identify the format of each entry.
4. Unpack the sub-assets of the streaming entries.
5. Convert the streaming entries' textures (TIM files) to PNG.
6. Convert the streamed CD-XA audio to one WAV per channel (316 files).
7. Write the two texture catalogs (TSV files).
8. Write the dialog font.

To skip the SHA-256 or an optional step, pass `--skip-verify`,
`--skip-png`, `--skip-xa`, `--skip-catalog` or `--skip-font`.

The eight steps do not export every texture. `--all-textures` adds a ninth
step that writes each TIM, raw or LZS-compressed, as `.tim` and `.png` under
`tim_scan/`. You can also do this afterwards with `asset tim-scan` and `tim
convert-dir`, as [Extracting assets](extracting-assets.md) describes.

<a id="4-the-tools-at-a-glance"></a>

## Programs in the archive

Except for Legaia Explorer, these are in the `command-line-tools` folder. Each
one accepts `--help` and `--version`, and each subcommand has its own help
(for example `./asset monster-archive --help`). In a source build the same
programs are in `target/release/` after `cargo build --release`, so replace
`./tool` with `./target/release/tool`.

### Extraction

| Program | Purpose |
|---|---|
| `legaia-extract` | Extracts the whole disc image into the `extracted/` folder. |
| `disc-extract` | Verify a dump's fingerprint; list / extract the raw ISO9660 files. |
| `prot-extract` | Split `PROT.DAT` into its numbered entries with CDNAME-derived names. |
| `lzs-decode` | Decompress Legaia's LZS streams and `.lzs` containers. |
| `asset` | The format tool: categorize entries, extract sub-assets, dump readable game-data tables, export monsters to glTF. |
| `tim` | TIM textures → PNG. |
| `tmd` | Legaia TMD meshes → Wavefront OBJ. |
| `vab` | VAB sound banks → VAG samples / WAV. |
| `seq` | SEQ music inspector: headers, event disassembly, `find` for wrapped BGM. |
| `xa` | Streamed CD-XA audio → correctly-paced per-channel WAVs. |
| `mdec` | FMV decoder: STR movie data → per-frame PNGs. |
| `font-extract` | Dialog-font atlas + width table, straight from the disc. |

### Playing, modding and game data

| Program | Purpose |
|---|---|
| `legaia-engine` | The game engine. Plays scenes and FMVs from your disc, records and replays input, and exports scenes to `.glb`. |
| `legaia-explorer` | Desktop app for browsing, previewing, exporting and extracting the disc ([guide](https://andrewaltimit.github.io/legend-of-legaia-re/guides/legaia-explorer.html)). It is `Legaia Explorer` in the archive's top folder and `legaia-explorer` in a source build. |
| `asset-viewer` | Windowed browser for textures, meshes, audio banks, and scene demos. |
| `legaia-patcher` | Disc patcher: randomizer, translation toolchain, and manual record edits; emits shareable PPF patches. |
| `legaia-mod` | Modding SDK: builds an expansion pack from a directory of text files, validates it with `file:line` diagnostics, and runs it headless against your disc ([guide](modding-sdk.md)). |
| `save-tool` | PSX memory-card / save inspector: character records, save-block diffs. |
| `gamedata-tool` | Look up arts, items, shops, enemies and other game data. Needs no disc. |
| `cheat-tool` | GameShark cheat-database parser with the Legaia NTSC-U databases built in. |

### Reverse engineering

| Program | Purpose |
|---|---|
| `asset field-disasm` | Field/event-VM script disassembler over `PROT.DAT` (a subcommand of `asset`). |
| `mes` | MES dialog-container inspector (for readable game text, use `legaia-patcher translate export` instead). |
| `anm` | ANM animation-container inspector. |
| `mdt` | Layout classifier for retail’s “MOVE” buffer (the scene’s animation clip bank). |
| `art` | Tactical Arts tables: action constants, arts names, Super/Miracle Art triggers. |
| `mednafen-state` | Mednafen save-state inspector: RAM diffs, VRAM dumps, SPU snapshots. |
| `pcsxr-state` | PCSX-Redux save-state reader: scene, game mode and player position; RAM windows; VRAM. Source build only. |

## Related docs

- [extracting-assets.md](extracting-assets.md) - step-by-step asset scenarios.
- [playing-and-viewing.md](playing-and-viewing.md) - the engine and viewers.
- [installing-mods.md](installing-mods.md) - adding expansion packs, translations and disc patches to the game.
- [contributing-mods.md](contributing-mods.md) - sharing a mod you made.
- [modding-and-translation.md](modding-and-translation.md) - randomizer, translation, saves.
- [translating.md](translating.md) - translate the game into your language, step by step.
- [docs/formats/overview.md](../formats/overview.md) - byte-level format specs behind every parser.
- [docs/tooling/extraction.md](../tooling/extraction.md) - per-stage pipeline reference.
