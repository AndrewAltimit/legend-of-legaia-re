# Getting started with the release tools

This guide is for someone who downloaded a release archive from the project's
GitHub Releases page. No Rust toolchain, no source checkout. The archive's
folder holds only what you double-click, plus the text files:

| In the archive folder | What it is |
|---|---|
| `Legend of Legaia` (`.exe` on Windows, `.app` on macOS) | The game |
| `Legaia Explorer` (`.exe` on Windows, `.app` on macOS) | The asset browser and extractor |
| `README-PLAY.txt` | How to start both, the controls |
| `LICENSE`, `LICENSE-MIT`, `THIRD-PARTY-LICENSES.txt` | The licenses |
| `packs/sample.lxpack` | *Sample Expansion Pack*, the project's expansion pack: new maps, quests and fights made for the port, no game data |
| `command-line-tools/` | Every command-line program - the engine `legaia-engine`, `legaia-extract`, `legaia-patcher`, the format tools - and a `README.txt` listing them |

The two programs at the top start the game from `command-line-tools/`, so
keep the folder beside them.

Pick your path:

| You want to | Do this |
|---|---|
| **Play the game** | Double-click `Legend of Legaia` (`Legend of Legaia.exe` on Windows, `Legend of Legaia.app` on macOS); it starts `command-line-tools/legaia-engine` with no arguments. It asks for your disc image once and remembers it; the launcher also sets the display options, then *Play* opens the title screen. [Playing and viewing](playing-and-viewing.md#0-the-launcher) has the controls; its [options table](playing-and-viewing.md#options) lists the enhancements, and *Look and feel* set to *Original* plays the game as it shipped. |
| **Play the Sample Expansion Pack** | In the launcher, click *Mods...* and press `Enter` on the bundled sample pack under *Installed, off* (the button then reads *Pack: Sample*); *Play* starts the game with it on the title screen. *Continue* a late save, or play a New Game: the sample pack's entrance in Rim Elm opens at party level 30, and the Journal (Select on the pause menu) tracks its quests and takes you back to its maps. *Delete* on the *Mods* button goes back to the original game. [Playing an expansion pack](playing-and-viewing.md#11-playing-an-expansion-pack) has the rest. |
| **Play on a phone or handheld** | Install `legend-of-legaia-<version>-android-arm64.apk` from the same release page; it chooses your disc with the system file picker and has touch controls. [Playing on Android](android.md) has the rest. |
| **Play without installing anything** | Open the project site's [play page](https://andrewaltimit.github.io/legend-of-legaia-re/play.html) and pick your disc image there; it runs the same engine in the browser, with the sample pack one click away. The image is read in the tab and never uploaded; saves stay in the browser. |
| **Get the assets out** | Without a terminal: open `Legaia Explorer`, open your disc image, and its *Extract* view runs the whole extraction into a folder you pick, with progress and *Cancel*. From a terminal: sections 1-3 below, then [extracting-assets.md](extracting-assets.md). |
| **Play with mods** | [installing-mods.md](installing-mods.md): drop an expansion pack or a `.ppf` patch on the launcher or the play page. |
| **Randomize, mod or translate** | Sections 1-2 below, then [modding-and-translation.md](modding-and-translation.md) or [translating.md](translating.md). |

Playing needs only the disc image: neither the game nor the play page reads
an extracted folder, so a player can stop here. The rest of this guide covers
the archive, the disc check and the one-shot extraction for the asset side,
and ends with a table of every tool.

One rule shapes everything here: **the project ships no Sony-owned bytes.**
The archive contains only the project's own compiled tools and the project's
own expansion pack, which points at your disc rather than carrying any of it. Every tool operates
on a disc image *you* supply - a raw Mode 2/2352 `.bin` dump of your own
*Legend of Legaia* disc: the USA release, `SCUS-94254`, or (as an experiment)
the French, German, Italian or Spanish one ([section 2](#2-check-your-disc-image)
says what each covers). A `.cue` sheet is accepted
anywhere a disc image is: the referenced `BINARY` track is resolved
automatically. To make one from the game disc, read it with a tool that keeps
whole 2352-byte sectors: ImgBurn's *Create image file from disc* on Windows,
`cdrdao read-cd --read-raw` then `toc2cue` on Linux and macOS. A 2048-byte
`.iso` leaves out the movie and voice sectors and is refused. The site's
[desktop apps guide](https://andrewaltimit.github.io/legend-of-legaia-re/guides/desktop-apps.html#disc-image)
has the full table of what each kind of file does.

Commands below use the bare `./tool` form, as run from a terminal inside the
archive's `command-line-tools` folder. If you build from source instead, the
same binaries land in `target/release/` (`cargo build --release`), so
substitute `./target/release/tool`.

## 1. Download and verify the archive

Each tagged release publishes one archive per platform plus a `SHA256SUMS`
manifest (see [releases.md](../tooling/releases.md) for how they are built):

- `legaia-tools-<version>-x86_64-unknown-linux-gnu.tar.gz` (Linux, glibc 2.28+)
- `legaia-tools-<version>-aarch64-unknown-linux-gnu.tar.gz` (Linux on ARM)
- `legaia-tools-<version>-x86_64-pc-windows-gnu.zip` (Windows)
- `legaia-tools-<version>-universal-apple-darwin.tar.gz` (macOS 11+, Apple
  silicon and Intel in one binary; on a Mac verify with
  `shasum -a 256 -c SHA256SUMS --ignore-missing`)

![The Assets list of the latest release on GitHub: the Linux ARM, macOS, Windows and Linux archives, the Android APK, SHA256SUMS and the source code, each with its size](../../site/img/guides/release-assets.jpg)

*The release page's Assets list. Take the one archive for your system (and
`SHA256SUMS`); the `.apk` is the [Android](android.md) app.*

Verify and unpack:

```bash
sha256sum -c SHA256SUMS --ignore-missing
tar -xzf legaia-tools-<version>-x86_64-unknown-linux-gnu.tar.gz
cd legaia-tools-<version>-x86_64-unknown-linux-gnu/command-line-tools
./legaia-extract --version
```

Every binary answers `--version` and `--help`; subcommand help
(`./asset monster-archive --help`) states where each input comes from.
`--version` names the release you downloaded (the launcher shows the same
number at its top right).

You download by hand only once: when a newer release is out, the launcher
shows an *Update to x.y.z* button beside *Play online*, and Legaia Explorer one
beside its *Play*. One click fetches this platform's archive, checks it against
`SHA256SUMS` and installs it over the unpacked folder, keeping settings and
saves ([updating in place](../tooling/releases.md#updating-in-place)).

![The launcher with the disc ready: Play, then Play online beside a gold Update 1.53.0 button, Change disc, Mods, Controls, Recent, Saves folder and Quit, and the option list on the right](../../site/img/guides/launcher-update.png)

*A newer release is out: the gold Update button beside Play online.*

## 2. Check your disc image

```bash
./disc-extract verify "/path/to/Legend of Legaia (USA).bin"
```

A good USA dump prints:

```
[ok] matches: Legend of Legaia (USA) - SCUS-94254 - Mode2/2352 .bin
```

The French, German, Italian and Spanish dumps the project measured print the
same line with their own release and serial, marked `(experimental)`. Any
other dump (another release, a re-track, a bad rip) prints an `[unknown]` line
with the computed SHA-256 instead of failing - the extraction tools still run
on it, but the fingerprints, offsets, and the randomizer's patches all target
the USA build. A file that is not a Mode 2/2352 image at all is rejected up
front with `not a Mode2/2352 disc image: <path>`.

Which disc does what:

- **The USA disc** (`SCUS-94254`) is the one the project is built and
  measured against: everything works on it.
- **The French, German, Italian and Spanish discs** (`SCES-01944` to
  `SCES-01947`) extract and view like the USA one, and play as an experiment
  on the desktop game, Legaia Explorer and the browser play page: in the
  disc's own language, with the PAL battle rewards, at the USA disc's pace
  (the *PAL speed (50 Hz)* option, listed with a PAL disc, for the PAL
  game's).
- **The English European and Japanese discs** are recognised by name and do
  not play.
- **The patcher, the randomizer, disc patches, translation packs and
  expansion packs** are made for the USA disc. A randomized or translated
  copy of the USA disc still plays.

What each PAL disc is checked for is on
[`pal-builds.md`](../reference/pal-builds.md#what-works).

## 3. Extract everything in one shot

```bash
./legaia-extract "/path/to/Legend of Legaia (USA).bin" --out extracted
```

On a modern machine this takes about five seconds and writes roughly 900 MB.
A disc-fingerprint check runs first, then eight numbered steps, each logged
as `step N/8`:

1. ISO9660 walk - the disc's 45 files.
2. `PROT.DAT` split - 1233 entries, named via `CDNAME.TXT`.
3. Per-entry format categorization.
4. Streaming sub-asset extraction.
5. Streaming-container TIMs → PNG.
6. CD-XA demux → per-channel WAVs (316 of them).
7. The TIM-catalog TSVs.
8. The dialog-font artifacts.

Skip flags exist for the verify pass and for each slow or optional step:
`--skip-verify`, `--skip-png`, `--skip-xa`, `--skip-catalog`, `--skip-font`.

What lands where:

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

Bulk texture export is not one of the eight steps: `--all-textures` adds it
as a ninth (every TIM, raw and LZS-compressed, as `.tim` + `.png` under
`tim_scan/`), and without it the final summary points at the equivalent
two-command step (`asset tim-scan` + `tim convert-dir`) covered in
[extracting-assets.md](extracting-assets.md).

Everything downstream - the [asset scenarios](extracting-assets.md), the
[engine and viewers](playing-and-viewing.md), the
[modding tools](modding-and-translation.md) - reads either this `extracted/`
tree or the disc image directly.

## 4. The tools at a glance

Every program below sits in the archive's `command-line-tools` folder except
Legaia Explorer, which is the archive's `Legaia Explorer` program.

Pipeline and per-format extractors:

| Binary | What it's for |
|---|---|
| `legaia-extract` | The one-shot pipeline: disc image → the whole `extracted/` tree. Start here. |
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

Game-data, playing, and modding:

| Binary | What it's for |
|---|---|
| `legaia-engine` | The from-scratch engine: play scenes, FMVs, record/replay, export scenes to `.glb` - straight from your disc. |
| `Legaia Explorer` (`legaia-explorer` in a source build) | Desktop app (no terminal): open the disc, browse it by scene, preview and export textures, models, audio, dialog and movies, run the full extraction. |
| `asset-viewer` | Windowed browser for textures, meshes, audio banks, and scene demos. |
| `legaia-patcher` | Disc patcher: randomizer, translation toolchain, and manual record edits; emits shareable PPF patches. |
| `legaia-mod` | Modding SDK: builds an expansion pack from a directory of text files, validates it with `file:line` diagnostics, and runs it headless against your disc ([modding-sdk.md](modding-sdk.md)). |
| `save-tool` | PSX memory-card / save inspector: character records, save-block diffs. |
| `gamedata-tool` | Curated game-data lookups (arts, items, shops, enemies, ...); needs no disc at all. |
| `cheat-tool` | GameShark cheat-database parser with the Legaia NTSC-U databases built in. |

Reverse-engineering aids (useful once you go deeper):

| Binary | What it's for |
|---|---|
| `asset field-disasm` | Field/event-VM script disassembler over `PROT.DAT` (a subcommand of `asset`). |
| `mes` | MES dialog-container inspector (for readable game text, use `legaia-patcher translate export` instead). |
| `anm` | ANM animation-container inspector. |
| `mdt` | Layout classifier for retail's "MOVE" buffer (the scene's animation clip bank). |
| `art` | Tactical Arts tables: action constants, arts names, Super/Miracle Art triggers. |
| `mednafen-state` | Mednafen save-state inspector: RAM diffs, VRAM dumps, SPU snapshots. |
| `pcsxr-state` | PCSX-Redux save-state reader: scene, game mode and player position; RAM windows; VRAM. Source build only - not in the release archive. |

## Related docs

- [extracting-assets.md](extracting-assets.md) - step-by-step asset scenarios.
- [playing-and-viewing.md](playing-and-viewing.md) - the engine and viewers.
- [installing-mods.md](installing-mods.md) - adding expansion packs and disc patches to the game.
- [contributing-mods.md](contributing-mods.md) - sharing a mod you made.
- [modding-and-translation.md](modding-and-translation.md) - randomizer, translation, saves.
- [translating.md](translating.md) - translate the game into your language, step by step.
- [docs/formats/overview.md](../formats/overview.md) - byte-level format specs behind every parser.
- [docs/tooling/extraction.md](../tooling/extraction.md) - per-stage pipeline reference.
