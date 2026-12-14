# legend-of-legaia-re

**Legend of Legaia** (PlayStation, 1998), running as a from-scratch Rust port you can play today - in a native window or in your browser - from your own disc image: the USA release (`SCUS-94254`), or, as an experiment, the French, German, Italian or Spanish one. Around the port sit a full asset extractor, a disc patcher (randomizer, translation packs, content mods), interactive viewers, and byte-level documentation of every format on the disc.

**Project site:** [andrewaltimit.github.io/legend-of-legaia-re](https://andrewaltimit.github.io/legend-of-legaia-re/) - play, browse and patch in the browser, nothing to install.

[![The port in motion: Rim Elm, the Drake Kingdom world map, a burst into the Caruban boss fight, Vahn's Somersault and Cyclone arts, a Gimard summon, a Viguro summon, the flight down to Snowdrift Cave after Caruban, the pause menu and status screen, the port's New Game setup and its randomizer tab, Noa's dance, the slot machine, fishing, Baka Fighter and the opening movie](site/assets/hero-montage.webp)](https://andrewaltimit.github.io/legend-of-legaia-re/)

**Watch the 72-second tour, with sound:** the port, the minigames, the desktop apps, the browser tools and the docs, all recorded from the project itself.

[![A tour of the project: the native port, the minigames, menus and movies, the New Game setup, Legaia Explorer, the browser port and viewers, the game-data pages, the documentation maps and the expansion workbench](site/img/teaser-poster-play.jpg)](https://andrewaltimit.github.io/legend-of-legaia-re/assets/teaser.mp4)

**Widescreen, on by default:** horizontal-plus, with the HUD, dialogue boxes and menus moved out toward the edges (the *Original* UI layout keeps them in the middle 4:3 picture).

![Rim Elm, the world map and a Gimard summon in the port, the picture easing from the original 4:3 out to 16:9 widescreen and back: the same frames, with more of the world at the sides; the clip keeps the HUD in the original's place (the Original UI layout), where the default Wide Large moves it toward the edges](site/img/widescreen-wipe.webp)

The [project site](https://andrewaltimit.github.io/legend-of-legaia-re/#status) has the same footage under a slider you drag between the two.

This repository is code and documentation only. **You bring the disc**: nothing Sony owns is committed or distributed, and everything browser-side reads your image locally in the tab - it is never uploaded. See [You bring the disc](#you-bring-the-disc).

## What you can do with it

| You want to | What ships | Where |
|---|---|---|
| **Play the game** | The port: title screen, New Game, towns, dungeons, world map, battles, menus, saves | [Browser play page](https://andrewaltimit.github.io/legend-of-legaia-re/play.html), or `legaia-engine` natively |
| **Play the minigames on their own** | Slot machine, Noa's dance, Baka Fighter, fishing, Muscle Dome | [Minigames page](https://andrewaltimit.github.io/legend-of-legaia-re/minigames.html) |
| **Get the assets out** | Textures, models, music, sound banks, dialog, FMVs, data tables | `legaia-extract` and a CLI per format; the [asset viewer](https://andrewaltimit.github.io/legend-of-legaia-re/viewer.html) and [media browser](https://andrewaltimit.github.io/legend-of-legaia-re/media.html) in the browser |
| **Randomize or mod your disc** | Shuffles, tuning sliders, MIPS code hooks, custom models and textures | `legaia-patcher`, or the [ROM patcher page](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/rom-patcher.html) |
| **Translate the game** | Export all text to YAML, edit, reimport in place | `legaia-patcher translate`, or the [translation workbench](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/translation-workbench.html) |
| **Look things up** | Enemies, characters, NPCs, magic, arts, shops, every town and kingdom in 3D | The site's data pages, starting at [enemies](https://andrewaltimit.github.io/legend-of-legaia-re/monsters.html) and the [world](https://andrewaltimit.github.io/legend-of-legaia-re/world.html) |
| **Export to Blender / Unity / VRChat** | Scenes, NPCs, props, equipment and the party as `.glb` | `legaia-engine export-glb` ([guide](docs/tooling/vrchat-world-export.md)) |
| **Understand how the game works** | Format specs, subsystem docs, traced functions, RAM map | [`docs/`](docs/overview.md) |

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="site/assets/pipeline-dark.svg">
    <img alt="From your disc to everything the project makes: the disc image is read into its files, PROT.DAT's entries and decoded assets, which feed the port, the viewers and exported files; legaia-patcher writes a patched image or a PPF that plays in the port or an emulator." src="site/assets/pipeline-light.svg" width="900">
  </picture>
</p>

## What it is, and is not

A **port**, in the [ScummVM](https://www.scummvm.org/) / [OpenRCT2](https://github.com/openrct2/OpenRCT2) / [OpenMW](https://github.com/OpenMW/openmw) / [OpenLara](https://github.com/XProger/OpenLara) sense: fresh Rust written from the project's own reverse-engineering record (Ghidra-traced function dumps and live emulator probes), reading the original game data at runtime. It is not a decompilation, not a byte-matching rebuild, and not a static recompilation of the executable. The `-re` in the name is both *reverse-engineering* and *re-implementation*.

**Retail is the ground truth, not a cage.** The traced disassembly and the parity oracles pin the original's arithmetic, RNG, script pacing and save layout, and a retail-faithful mode stays testable. On top of it the port adds things the original never had - widescreen, enhanced lighting, volumetric ground fog, see-through walls around the player, free-angle movement, an orbit camera, [VR](docs/subsystems/vr-mode.md) - as toggles, on by default where they are clearly better, with retail one switch away. Per-knob defaults: [`docs/subsystems/engine.md`](docs/subsystems/engine.md#fidelity-and-enhancements).

One engine runs behind every host. The simulation crates carry no GPU, windowing or audio-device dependency, so the same code ticks in a native window and as WebAssembly in the browser; [How it fits together](#how-it-fits-together) draws the whole stack.

## Three ways to port a PS1 game

Static recompilation has become a fast route to a PS1 port, and a strong one: the whole game runs early, with its retail behaviour nearly for free. Matching decompilation is the route that proves what the code says. This project takes the third route, **reimplementation**: a new engine that loads the game's data and ships none of the original code, held to retail by measurement. Part of that measurement runs the original's own routines, off your disc and inside the test suite, beside the Rust that ports them ([one routine, end to end](docs/porting-by-reimplementation.md#one-routine-end-to-end)).

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="site/assets/porting-routes-dark.svg">
    <img alt="Three ways to port a PS1 game. Decompilation starts from the executable rewritten as source, produces source that rebuilds the game, and its fidelity is proved by the byte match. Static recompilation translates the machine code, produces the original game running over a hardware model, and its fidelity is inherited. Reimplementation, this repository's route, starts from format docs and traced behaviour, produces a new engine that loads the game data, and its fidelity is measured against retail states." src="site/assets/porting-routes-light.svg" width="900">
  </picture>
</p>

A recomp gets you the game; a reimplementation, plus the oracles that measure it, gets you an engine for the game. That engine has no PS1 underneath, so it renders through wgpu, runs in the browser and in VR, takes mods as TOML expansion packs, and keeps every rule as a readable Rust kernel citing its retail address. The price is that fidelity is a long tail paid continuously. Every routine the port depends on has to be read accurately from the disassembly, but nothing has to be decompiled: no matching source, no reproduced compiler, no byte match, and the routines the port never relies on can stay unread.

- [Decomp, recomp, reimplementation](docs/decomp-recomp-reimplementation.md) - this engine and a static recomp of the same game as a case study ([on the site](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/decomp-recomp-reimplementation.html)).
- [Porting by reimplementation](docs/porting-by-reimplementation.md) - the three routes compared fairly, what this one costs and buys, and the method step by step ([on the site](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/porting-by-reimplementation.html)).
- [The retail-oracle method](docs/tooling/retail-oracle-method.md) - how fidelity is measured: retail save states, scored channels, ratchets; usable whichever route a port takes.
- [Reusing for other PS1 games](docs/tooling/reusing-for-other-ps1-games.md) - which crates and scripts carry to another title; the short table is [below](#reusable-for-other-ps1-games).

## What works

The whole game plays, New Game to the ending credits:

- **Boot and story.** Launcher, title screen, New Game through the opening (prologue, narration crawl, FMVs), Continue from a save. An automated [full-game ladder](docs/tooling/full-game-ladder.md) plays one New Game through every story milestone to the credits on pad input alone, reloading only its own saves, and also clears each story segment from the retail save at its milestone.
- **Field.** Every scene on the disc loads and runs its own scripts through the ported field VM: retail movement and collision, NPCs and branching dialogue, doors, chests, cutscene choreography, the world map.
- **Battle.** Random and story encounters into player-driven battles: the command ring, Tactical Arts with Super and Miracle Arts, Seru magic and summons, items, Spirit, running away, then spoils, level-ups and Seru capture.
- **Menus and towns.** The pause menu and the screens behind it (status, items, magic, equipment, options), shops, inns, the save screen.
- **Minigames.** Fishing, the casino slot machine, Noa's dance, Baka Fighter and the Muscle Dome, driven by the tables on your disc.
- **Audio and video.** Music through a from-scratch SPU and sequencer against each scene's own sound bank, sound effects, the CD-XA arts shouts, battle stings and Seru cast voices, and MDEC cutscenes with synced audio.
- **Saves.** The engine's own save files, plus real PSX memory-card images an emulator still accepts.
- **Tooling.** One-command extraction of the whole disc, the randomizer and content mods, language packs, and reproducible static analysis.

Known gaps:

- **Bug reports help.** If you hit a visual glitch, a mistimed animation or a stuck script, an [issue](https://github.com/AndrewAltimit/legend-of-legaia-re/issues) naming the scene and what you did is the fastest way to a fix.
- **Frame-for-frame parity is still closing.** The [retail comparison corpus](docs/tooling/retail-compare.md) scores the port against retail save states - RAM, camera, and the frame on screen - and ranks where it still differs.
- **The port targets the USA disc.** The French, German, Italian and Spanish discs play as an experiment, in their own language with the PAL battle rewards, at the USA disc's pace ([`docs/reference/pal-builds.md`](docs/reference/pal-builds.md)); the English European and Japanese discs are named and refused. The patcher, the randomizer, disc patches, translation packs, cheat-code lists and expansion packs are made for `SCUS-94254` only (a randomized or translated USA disc still plays), and an official PAL translation can be lifted into a USA language pack.
- **Open questions remain** in the reverse engineering itself: [open threads](docs/reference/open-rev-eng-threads.md).

## Quick start

### Play in the browser

Open the [play page](https://andrewaltimit.github.io/legend-of-legaia-re/play.html), pick your disc image, play - flat, or in VR over WebXR.

### Play natively

Download the archive for your platform from the [Releases page](https://github.com/AndrewAltimit/legend-of-legaia-re/releases) and double-click **Legend of Legaia** in the unpacked folder (`Legend of Legaia.exe` on Windows, `Legend of Legaia.app` on macOS). The launcher opens: choose your disc image once (it is checked and remembered), set the display options, and press Play for the title screen. When a newer release is out, an *Update* button above Play installs it in place, keeping settings and saves.

The game starts with the port's enhancements on: widescreen (horizontal-plus, the HUD and menus laid out for the wider picture; [what it widens and where it shows its 4:3 roots](docs/guides/playing-and-viewing.md#widescreen)), enhanced lighting, ambient occlusion (off by default on Android), see-through walls and free-angle movement among them. To play it as it shipped, set the launcher's first row, *Look and feel*, to *Original* (or pass `--retail` to `legaia-engine play-window`); each enhancement also has its own launcher row and in-game key ([the full list](docs/guides/playing-and-viewing.md#options)).

| Platform | Archive |
|---|---|
| Linux x86_64 (glibc 2.28+) | `legaia-tools-<version>-x86_64-unknown-linux-gnu.tar.gz` |
| Linux arm64 | `legaia-tools-<version>-aarch64-unknown-linux-gnu.tar.gz` |
| Windows x86_64 | `legaia-tools-<version>-x86_64-pc-windows-gnu.zip` |
| macOS 11+ (Apple silicon + Intel) | `legaia-tools-<version>-universal-apple-darwin.tar.gz` |
| Android 14+ (arm64 phones, tablets and handhelds) | `legend-of-legaia-<version>-android-arm64.apk`: install it, then pick your disc in the app ([Android guide](docs/guides/android.md)) |

```bash
sha256sum -c SHA256SUMS --ignore-missing       # optional: verify the download
tar -xzf legaia-tools-<version>-x86_64-unknown-linux-gnu.tar.gz
cd legaia-tools-<version>-x86_64-unknown-linux-gnu
./"Legend of Legaia"                            # launcher, then the title screen
```

The archive's top folder holds only the two programs to double-click - the game and Legaia Explorer - plus `README-PLAY.txt`, the licenses and `packs/` (the bundled Sample Expansion Pack); every command-line program, the engine `legaia-engine` among them, is in its `command-line-tools/` folder. `README-PLAY.txt` covers first launch, including the macOS Gatekeeper prompt; [`docs/tooling/releases.md`](docs/tooling/releases.md) covers what is in an archive and how it is built. The engine and `asset-viewer` want a GPU and, on Linux, ALSA.

Every archive also carries **Legaia Explorer**, a desktop app for the asset side: open your disc image, browse the archive by scene, preview textures, models, characters, monsters, audio, dialog and movies, and export them, or run the full extraction with a progress bar ([`crates/explorer`](crates/explorer/README.md)). The site's [desktop apps guide](https://andrewaltimit.github.io/legend-of-legaia-re/guides/desktop-apps.html) walks through downloading, the first start on each system, Explorer and the native port, with screenshots.

![Legaia Explorer previewing Gimard Lv3's textured battle model beside the monster list](site/assets/legaia-explorer.jpg)

### Build from source

Needs a current stable Rust toolchain; on Linux also ALSA and udev headers and `pkg-config` (Debian / Ubuntu: `apt install libasound2-dev libudev-dev pkg-config`).

```bash
cargo build --release          # every binary lands in target/release/
```

`legaia-relay`, `pcsxr-state`, `retail-exec` and `note-trace` are built here but not shipped in the release archives. The browser pages need their own build: [run the browser version locally](docs/guides/playing-and-viewing.md#10-run-the-browser-version-locally).

### The commands worth knowing

Paths below are for a source build; from a release archive run them in its `command-line-tools` folder, without the `target/release/` prefix.

```bash
DISC="/path/to/Legend of Legaia (USA).bin"     # a .cue works anywhere a .bin does

# Check the dump against the known fingerprint.
./target/release/disc-extract verify "$DISC"

# Play: the launcher, straight into a scene, or from the title screen.
./target/release/legaia-engine
./target/release/legaia-engine play-window --disc "$DISC" --scene town01
./target/release/legaia-engine play-window --disc "$DISC" --boot-ui
./target/release/legaia-engine list-scenes --disc "$DISC"

# Watch an FMV with its audio.
./target/release/legaia-engine play-str MOV/MV1.STR --disc "$DISC"

# Extract everything: disc files, PROT entries, sub-assets, PNGs, XA WAVs, font.
./target/release/legaia-extract "$DISC" --out extracted

# Browse what was extracted.
./target/release/asset-viewer prot extracted/PROT.DAT --cdname extracted/CDNAME.TXT

# Bake a scene (world, NPCs, animated props) to .glb.
./target/release/legaia-engine export-glb --scene town01 --out glb-export

# Randomizer and translation: each lists its feature flags under --help.
./target/release/legaia-patcher randomize --help
./target/release/legaia-patcher translate --help
```

Every binary answers `--help`, and `legaia-engine --help` groups its subcommands into playing, exploring and development diagnostics. The guides take each task end to end:

- [Getting started](docs/guides/getting-started.md) - from a release archive to an extracted disc, and every tool at a glance.
- [Playing and viewing](docs/guides/playing-and-viewing.md) - controls, enhancement toggles, cheats, minigames, saves, the browser build.
- [Extracting assets](docs/guides/extracting-assets.md) - textures, models, audio, movies, data tables.
- [Installing and using mods](docs/guides/installing-mods.md) - expansion packs and disc patches, on the desktop and in the browser.
- [Contributing a mod](docs/guides/contributing-mods.md) - what to share for each kind of mod, and what never to include.
- [Modding and translation](docs/guides/modding-and-translation.md) - randomizer, manual edits, texture replacement, saves.
- [Translating](docs/guides/translating.md) - a language pack, step by step.

## You bring the disc

**This project ships no Sony-owned bytes, ever.** There is no game executable, no asset data, and no ROM content in this repository or in any release archive. Everything here is code and documentation that operates on a disc image *you already own and supply yourself*.

Concretely, and non-negotiably:

- **You supply the disc image.** Every tool takes a path to your own `.bin`. Nothing is bundled and nothing is downloaded for you.
- **`extracted/` and `ghidra/projects/` are gitignored.** Extraction output is Sony-derived, so it stays on your machine. The same applies to per-function Ghidra dumps under `ghidra/scripts/funcs/` and to exported translation packs.
- **Disc-gated tests skip when `LEGAIA_DISC_BIN` is unset.** Tests that need real disc bytes skip *and pass* without it, so CI runs green with no disc data present. This gating is deliberate - don't remove it.
- **The licenses below cover this repository's code and docs only.** They do not, and cannot, grant you any rights to Sony's IP.

If you are adding code here, treat "no Sony bytes get committed" as the one hard constraint that outranks everything else - including decompiled C that carries literal asset data or text strings.

The reference dump:

| Disc | SHA-256 (Mode2/2352 .bin) |
|---|---|
| Legend of Legaia (USA), SCUS-94254 | `e6120a5d70716dd2f026a2da32d0171d52651971b52c4347a68541299f75258c` |
| Legend of Legaia (France), SCES-01944 (experimental) | `13e2971e518ecad0d01447cf70b810017e181a8f268bea681453dc57beb0c307` |
| Legend of Legaia (Germany), SCES-01945 (experimental) | `56a798ad58fa86def09e257d7f2fb8a16376a4f0d83b36779ff2aecd988f9931` |
| Legend of Legaia (Italy), SCES-01946 (experimental) | `7780f9c23fc4415c11aff7d177b292cdfa54e9b1064311ffeed700de6bfabdc1` |
| Legend of Legaia (Spain), SCES-01947 (experimental) | `a2023b98e3605f0d69968b54c81956590f781edfb775fe868a8e5310a22c26da` |

`disc-extract verify` names each of these. The hashes are a sanity check against the project author's dumps; different dumping tools can produce a different whole-image hash for the same disc. For canonical per-track verification, cross-check against [Redump](http://redump.org/disc/425/).

## Documentation

Start at [`docs/overview.md`](docs/overview.md): how the layers stack from disc to sub-asset, and where to read next for any task. [`docs/porting-by-reimplementation.md`](docs/porting-by-reimplementation.md) explains the general approach: why an engine reimplementation rather than a decompilation or a static recompilation, and the method from documenting the disc to measuring against retail.

| Section | Holds |
|---|---|
| [`docs/guides/`](docs/guides/getting-started.md) | Task-oriented walkthroughs for the shipped tools. |
| [`docs/formats/`](docs/formats/overview.md) | Byte-level specs for every format on the disc, each with a confidence level and Ghidra provenance. |
| [`docs/subsystems/`](docs/subsystems/engine.md) | How the runtime works - the VMs, battle, renderer, audio, field, menus, minigames - and the port's own architecture. |
| [`docs/tooling/`](docs/tooling/extraction.md) | Extraction CLIs, the [randomizer](docs/tooling/randomizer.md), [translation](docs/tooling/translation/index.md), Ghidra and emulator automation, and the parity instruments. |
| [`docs/reference/`](docs/reference/functions.md) | Traced functions, the RAM map, builds, curated game data, and the [open](docs/reference/open-rev-eng-threads.md) / [settled](docs/reference/re-settled-threads.md) / [falsified](docs/reference/re-do-not-re-walk.md) research threads. |

## How it fits together

The repository is one Cargo workspace of small crates, each with a one-page `README.md`. They stack in bands: a crate depends only on crates in its own band or a band below it, so the stack reads from the programs people run at the top down to the disc parsers at the bottom. Colour marks the track a crate belongs to.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="site/assets/crate-map-dark.svg">
    <img alt="The crate map: hosts and front ends at the top; then the session, presentation and tool crates; the World drivers; engine-core; the World-free kernels in ranks; the patcher and capture libraries; the format families; and the disc and per-format parsers at the bottom. Colour marks the engine, preservation, patcher and research-tooling tracks." src="site/assets/crate-map-light.svg" width="900">
  </picture>
</p>

**Explore it interactively on the [crate map](https://andrewaltimit.github.io/legend-of-legaia-re/crates.html):** hover a crate to light what it uses and what uses it, open its scope, binaries and modules, filter by track, and follow a scene from the disc to the screen. The page, this diagram and the layer list below are generated from the workspace itself (every `Cargo.toml`, the crate tables in [`crates/README.md`](crates/README.md) and the [layering table](scripts/ci/crate-layering.toml)) by [`scripts/ci/gen-crate-map.py`](scripts/ci/gen-crate-map.py), and a gate fails a commit that leaves them stale.

### Four tracks

| Track | What it is | Start at |
|---|---|---|
| **Preservation** | Reading the disc: the sector reader, the PROT archive, one parser per format, the Legaia-specific format families over them, and the tools that extract and document every asset. | [`legaia-extract`](crates/extract/README.md), [`asset`](crates/asset/README.md), [`docs/formats/`](docs/formats/overview.md) |
| **Engine** | The from-scratch port: the ported script VMs and rules engines as `World`-free kernels, the simulation in [`engine-core`](crates/engine-core/README.md), the session both play hosts tick, the wgpu renderer and the from-scratch SPU. | [`docs/subsystems/engine.md`](docs/subsystems/engine.md) |
| **Patcher** | Writing the disc: same-size PROT edits with EDC/ECC re-encode, MAN relocation, translation packs, MIPS code hooks, model and texture replacement - all behind [`legaia-patcher`](crates/patcher/README.md). | [`docs/tooling/randomizer.md`](docs/tooling/randomizer.md) |
| **Research tooling** | Measuring the port against retail: emulator save-state readers, the parity oracles and retail comparison corpus, and the curated reference labels. | [`docs/tooling/retail-compare.md`](docs/tooling/retail-compare.md) |

### The layers

Top of the stack first. Every crate name links its README.

<!-- crate-map:layers:begin (generated by scripts/ci/gen-crate-map.py; edit crate-map-layout.toml) -->

- **Hosts and front ends.** The programs people run. Each one is a thin shell over the crates below. \
  [`engine-shell`](crates/engine-shell/README.md), [`android`](crates/android/README.md), [`web-viewer`](crates/web-viewer/README.md), [`web-play-bundle`](crates/web-play-bundle/README.md), [`web-party`](crates/web-party/README.md),
  [`web-play`](crates/web-play/README.md), [`web-minigames`](crates/web-minigames/README.md), [`web-patcher`](crates/web-patcher/README.md), [`web-save-editor`](crates/web-save-editor/README.md), [`web-expansion`](crates/web-expansion/README.md),
  [`mod-sdk`](crates/mod-sdk/README.md), [`asset-viewer`](crates/asset-viewer/README.md), [`explorer`](crates/explorer/README.md), [`patcher`](crates/patcher/README.md), [`extract`](crates/extract/README.md),
  [`asset`](crates/asset/README.md)
- **Session, presentation, tools.** What both play hosts share above the simulation: the game session, the screens, the renderer, the audio stack and netplay; plus the tools that step a World from outside. \
  [`engine-session`](crates/engine-session/README.md), [`engine-screens`](crates/engine-screens/README.md), [`engine-render`](crates/engine-render/README.md), [`engine-audio`](crates/engine-audio/README.md), [`engine-export`](crates/engine-export/README.md),
  [`parity`](crates/parity/README.md), [`retail-exec`](crates/retail-exec/README.md), [`engine-capture`](crates/engine-capture/README.md), [`netplay`](crates/netplay/README.md), [`engine-netplay`](crates/engine-netplay/README.md)
- **World drivers.** Layers that hold a running World from outside: scene entry and tick, the pause menu, the battle HUD's and the field screens' reads, the cheats, the LGSF saves. \
  [`engine-scene-host`](crates/engine-scene-host/README.md), [`engine-menu-runtime`](crates/engine-menu-runtime/README.md), [`engine-battle-hud`](crates/engine-battle-hud/README.md), [`engine-world-views`](crates/engine-world-views/README.md), [`engine-cheats`](crates/engine-cheats/README.md),
  [`engine-save-state`](crates/engine-save-state/README.md)
- **Simulation.** engine-core owns World and its tick, and implements each VM's Host trait. Everything below it names no World. \
  [`engine-core`](crates/engine-core/README.md)
- **World-free kernels.** The ported VMs and rules engines, ranked by the committed layering table: a kernel depends only on kernels of a lower rank. \
  Rank 6: [`engine-battle-loop`](crates/engine-battle-loop/README.md), [`engine-minigame-scenes`](crates/engine-minigame-scenes/README.md) \
  Rank 5: [`engine-battle-menus`](crates/engine-battle-menus/README.md), [`engine-menus`](crates/engine-menus/README.md), [`engine-ui`](crates/engine-ui/README.md) \
  Rank 4: [`engine-expansion`](crates/engine-expansion/README.md), [`engine-fishing`](crates/engine-fishing/README.md), [`engine-minigames`](crates/engine-minigames/README.md), [`engine-scene`](crates/engine-scene/README.md) \
  Rank 3: [`engine-battle`](crates/engine-battle/README.md), [`engine-cast`](crates/engine-cast/README.md), [`engine-effects`](crates/engine-effects/README.md), [`engine-field`](crates/engine-field/README.md) \
  Rank 2: [`engine-battle-vm`](crates/engine-battle-vm/README.md), [`render-kernels`](crates/render-kernels/README.md) \
  Rank 1: [`engine-camera`](crates/engine-camera/README.md), [`engine-dev-menu`](crates/engine-dev-menu/README.md), [`engine-mode`](crates/engine-mode/README.md), [`engine-modes`](crates/engine-modes/README.md), [`engine-motion-vm`](crates/engine-motion-vm/README.md),
  [`engine-title`](crates/engine-title/README.md), [`engine-touch`](crates/engine-touch/README.md) \
  Rank 0: [`engine-dialog`](crates/engine-dialog/README.md), [`engine-run-rules`](crates/engine-run-rules/README.md), [`engine-system`](crates/engine-system/README.md), [`engine-vm`](crates/engine-vm/README.md)
- **Patcher and capture libraries.** The disc-writing layers under legaia-patcher, and the emulator save-state readers under the parity oracles. \
  [`disc-patch`](crates/disc-patch/README.md), [`randomizer`](crates/randomizer/README.md), [`translate`](crates/translate/README.md), [`code-hooks`](crates/code-hooks/README.md), [`arts-patch`](crates/arts-patch/README.md),
  [`texture-replace`](crates/texture-replace/README.md), [`party-swap`](crates/party-swap/README.md), [`delilas-party`](crates/delilas-party/README.md), [`delilas-challenge`](crates/delilas-challenge/README.md), [`ram-image`](crates/ram-image/README.md),
  [`mednafen`](crates/mednafen/README.md), [`pcsx-redux`](crates/pcsx-redux/README.md)
- **Format families.** The Legaia-specific layer over the parsers: containers, scenes, actors, minigames, the 2D interface, the static tables, code overlays. \
  [`container-formats`](crates/container-formats/README.md), [`scene-formats`](crates/scene-formats/README.md), [`actor-formats`](crates/actor-formats/README.md), [`minigame-formats`](crates/minigame-formats/README.md), [`ui-formats`](crates/ui-formats/README.md),
  [`game-tables`](crates/game-tables/README.md), [`overlay-images`](crates/overlay-images/README.md), [`disc-audit`](crates/disc-audit/README.md), [`expansion-format`](crates/expansion-format/README.md)
- **Disc and per-format parsers.** The foundation: sector reader, the PROT archive, LZS, and one small crate per file format. \
  [`iso`](crates/iso/README.md), [`prot`](crates/prot/README.md), [`lzs`](crates/lzs/README.md), [`bytes`](crates/bytes/README.md), [`tim`](crates/tim/README.md),
  [`tmd`](crates/tmd/README.md), [`vab`](crates/vab/README.md), [`seq`](crates/seq/README.md), [`xa`](crates/xa/README.md), [`mdec`](crates/mdec/README.md),
  [`mes`](crates/mes/README.md), [`anm`](crates/anm/README.md), [`mdt`](crates/mdt/README.md), [`art`](crates/art/README.md), [`font`](crates/font/README.md),
  [`save`](crates/save/README.md), [`gamedata`](crates/gamedata/README.md), [`cheats`](crates/cheats/README.md), [`app-theme`](crates/app-theme/README.md), [`release-version`](crates/release-version/README.md),
  [`updater`](crates/updater/README.md)

<!-- crate-map:layers:end -->

### Three hosts, one engine

| Host | Crate | Draws through |
|---|---|---|
| Native `play-window` | [`engine-shell`](crates/engine-shell/README.md) (the `legaia-engine` binary) | winit + wgpu ([`engine-render`](crates/engine-render/README.md)) + cpal ([`engine-audio`](crates/engine-audio/README.md)) |
| Browser play page | [`web-play`](crates/web-play/README.md), compiled to WebAssembly in [`web-play-bundle`](crates/web-play-bundle/README.md) | WebGL + WebAudio, from `site/js/play-app.js` |
| Browser minigames page | the same `web-play` crate and bundle | one JS module per minigame |

Both play hosts tick the same [`engine-session`](crates/engine-session/README.md) `BootSession` over the same `World`; the minigames page drives the `World`-free minigame rules engines directly. What differs is only the shell. [Host drift](docs/tooling/host-drift.md) covers the gates that keep a feature from reaching one host only.

A scene takes one path through the stack on every host: [`iso`](crates/iso/README.md) reads the sectors, [`prot`](crates/prot/README.md) finds the entry, [`lzs`](crates/lzs/README.md) decompresses it, [`container-formats`](crates/container-formats/README.md) and [`scene-formats`](crates/scene-formats/README.md) split the bundle, [`engine-scene`](crates/engine-scene/README.md) loads its resources, [`engine-core`](crates/engine-core/README.md)'s `World` ticks the ported VMs over it, [`engine-scene-host`](crates/engine-scene-host/README.md) and `engine-session` order the frame, [`render-kernels`](crates/render-kernels/README.md) and [`engine-ui`](crates/engine-ui/README.md) build the draws, and wgpu or WebGL puts them on screen.

### Around the crates

| Path | Holds |
|---|---|
| `docs/` | The technical reference: formats, subsystems, tooling, reference tables ([start here](docs/overview.md)). |
| `site/` | The project site's sources: page fragments, the browser hosts' JS, the generator `site/_gen.py`. |
| `data/` | Curated, non-Sony reference tables (game data mined from public walkthroughs, music and scene names). |
| `ghidra/`, `scripts/` | Analysis scripts (dumps are gitignored), CI gates, capture automation ([map](scripts/README.md)). |
| `extracted/` | Your disc's assets. Sony bytes, gitignored, never committed. |

[`CLAUDE.md`](CLAUDE.md) is the map of the repository - it points at the index page for each area of the docs and at [`crates/README.md`](crates/README.md), one row per crate - and [crate layering](docs/subsystems/engine.md#crate-layering) explains the rules the stack keeps and the gate that holds the engine's kernel ranks.

## Reusable for other PS1 games

Part of the stack describes the PlayStation rather than Legaia, and works on another game's disc. Take a crate as a git dependency with `default-features = false` (the default `cli` feature adds the command-line binary and its dependencies). [Reusing this repo for other PS1 games](docs/tooling/reusing-for-other-ps1-games.md) has the per-crate detail, every Legaia assumption by name, and the transferable method (the retail-compare oracle, evidence grading, the falsified-hypotheses register, disc-denominated coverage, determinism replay), which [the retail-oracle method](docs/tooling/retail-oracle-method.md) writes up engine-neutral. A worked example runs the generic crates on a made-up game built in code: `cargo run -p psx-pcsx-redux --example bring_your_own_game`.

| Crate | What it does | Generic? | Entry point |
|---|---|---|---|
| [`iso`](crates/iso/README.md) | Mode 2/2352 reader, ISO9660 walk, EDC/ECC re-encode, in-place file patch | Generic | `RawDisc::open`, `iso9660::walk_files`, `write::patch_file_logical` |
| [`xa`](crates/xa/README.md) | CD-XA ADPCM demux and decode to WAV | Generic | `demux::demux_raw_sectors`, `decode` |
| [`tim`](crates/tim/README.md) | TIM parse, PNG export, PNG-to-TIM encode, software VRAM | Quirk: `Vram::upload_tim` lands CLUTs as Legaia's loader does | `parse`, `decode_rgba8`, `encode::encode_replacement` |
| [`vab`](crates/vab/README.md) | VAB bank parse and VAG decode | Standalone VABs via `parse`; Legaia's two-chunk carriage has its own helpers | `parse`, `decode_vag` |
| [`seq`](crates/seq/README.md) | libsnd SEQ parser | `u32` version header, meta events with no length byte | `Seq::parse` |
| [`lzs`](crates/lzs/README.md) | LZSS (4 KB ring at `0xFEE`) decode and re-pack | Zero-filled ring, no size header, Legaia container | `decompress`, `compress` |
| [`mdec`](crates/mdec/README.md) | STR sector assembly, A/V demux, MDEC decode | Decoder is the Iki bitstream; STRv2 needs Legaia's VLC table | `str_av::demux_str_av`, `MdecDecoder` |
| [`mednafen`](crates/mednafen/README.md) | Mednafen state: RAM, VRAM, SPU | Library generic; several CLI subcommands are Legaia's | `SaveState::from_path` |
| [`pcsx-redux`](crates/pcsx-redux/README.md) | PCSX-Redux state: VRAM, scratchpad, RAM | Generic (all located structurally); the scene / mode accessors are Legaia's | `SaveState::from_path_structural`, `gpu::PcsxGpu` |
| [`ram-image`](crates/ram-image/README.md) | RAM diff, write bisection, GPU primitive-pool decode | Generic; game knowledge is a `GameProfile` parameter | `diff::diff_ram`, `prim_pool::decode`, `GameProfile` |
| [`engine-audio`](crates/engine-audio/README.md) | From-scratch SPU and libsnd-shaped sequencer | No pitch modulation / noise / FM; Legaia battle-audio modules beside it | `spu::Spu`, `Sequencer::new` |
| [`render-kernels`](crates/render-kernels/README.md) | `gte`: register-level GTE with every command and the UNR divide | Module generic, crate Legaia-bound: vendor `src/gte/` | `gte::Gte` |
| [`tmd`](crates/tmd/README.md) | Legaia's TMD variant | Legaia-only: rejects stock `0x41` TMDs | `parse` |

## Contributing

[`CONTRIBUTING.md`](CONTRIBUTING.md) has the rules of engagement and the gates. The short form:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --workspace -- -D warnings
cargo test --workspace --profile release-test
LEGAIA_DISC_BIN="/path/to/Legend of Legaia (USA).bin" cargo test --workspace --profile release-test
```

The last line turns on the disc-gated tests; without the variable they skip and pass. Reverse-engineering work additionally wants Docker for headless Ghidra ([setup](docs/tooling/ghidra.md)) and, for runtime capture, mednafen or PCSX-Redux.

## Status and license

**Status:** playable from New Game to the credits, natively and in the browser; [What works](#what-works) lists the known gaps. Prebuilt releases are on the [Releases page](https://github.com/AndrewAltimit/legend-of-legaia-re/releases).

**License:** dual-licensed at your option under either the [Unlicense](LICENSE) (public-domain dedication) or the [MIT License](LICENSE-MIT). Apache-2.0 is intentionally not offered - this project is meant to be as close to public domain as the law in your jurisdiction allows, with no patent-retaliation strings attached: copy it, fork it, sell it, patent improvements on it, just don't stop anyone else from doing the same.

These licenses apply *only* to the code and documentation in this repository. **Sony's IP - game executable, asset data, ROM contents - is not redistributed here and is not covered by them.** See [You bring the disc](#you-bring-the-disc) above.

## Acknowledgments

- [**Vancepants**](https://github.com/Vancepants) - playtesting and bug reports with screenshots and video, which found defects the automated ladder could not see. See [every issue they have reported](https://github.com/AndrewAltimit/legend-of-legaia-re/issues?q=is%3Aissue%20author%3AVancepants).
- **Public community research on unused content and builds** - developer attribution (Prokion / Contrail), debug-flag addresses, the catalog of 14 known builds.
- [**Sam Ste's PROT.DAT unpacker**](https://github.com/SamSteProjects/LegendOfLegaia_.Dat_unpacker) - early Python proof-of-concept that pointed at the right TOC slots and the TIM-pack heuristic.
- [**PSXRecomp**](https://github.com/mstan/psxrecomp) (mstan / [SamSteProjects](https://github.com/SamSteProjects)) - a PlayStation 1 static recompiler (MIPS R3000A -> C -> native, recompiled SCPH1001 BIOS as the kernel, no HLE), and the [Legend of Legaia recomp](https://github.com/SamSteProjects/legend-of-legaia-recomp) built on it, whose runtime work carries the game from boot through field, battle, and the CD/XA cutscene path. We run it as a live cross-reference oracle - a second, independent execution of the retail code to validate the from-scratch port against (GTE registers, overlay identity, render-dispatch and sound-driver behaviour) - never as a source of Sony bytes. Built on the [N64Recomp](https://github.com/N64Recomp/N64Recomp) static-recompilation model (RT64 team).
- [**ZetaPhoenix's "Legaia Arts Data" spreadsheet**](https://docs.google.com/spreadsheets/d/1_U_AKdEncylFwE0lXkvPG-OhMWpNXgUdoaSGZ6vSUg0/edit?usp=drive_link) - public Google Sheets catalog of the Tactical Arts / Miracle Arts / Super Arts trigger strings and finisher replacements. The `legaia-art` `MiracleMatcher` / `SuperMatcher` tables (`crates/art/src/miracle.rs`, `super_art.rs`) cross-reference and validate against it. His damage-formula analysis - the Offense Value / Defense Value shape, the per-command equipment selection and halving, and the Vahn vs Evil Fly worked example - organises [`docs/subsystems/battle-formulas.md`](docs/subsystems/battle-formulas.md), where each claim is checked against the disassembly.
- [**Meth962's "Legend of Legaia 100% Walkthrough"** (GameFAQs)](https://gamefaqs.gamespot.com/ps/197766-legend-of-legaia/faqs/53721) and his damage-formula threads on the old legendoflegaia.net forums (archived [thread 800](https://web.archive.org/web/20161205053304/https://www.legendoflegaia.net/forums/viewtopic.php?f=66&t=800&sid=b9049876cd2bcdd56c9eb66fe8614cf4&start=30), [thread 941](https://web.archive.org/web/20161203095801/https://www.legendoflegaia.net/forums/viewtopic.php?f=66&t=941&sid=10471c996f5bab205174f85853bf65e7)) - the original community damage analysis, and the v1.10 "all Enemy stats section" + Seru-magic + magic-leveling tables ground three layers of `legaia-gamedata`:
  - `enemies.toml` carries Meth's per-enemy HP / MP / EXP / Gold / ATK / SPD / UDF / LDF / INT / AGL / element columns for every entry (extracted from in-RAM memory, so fan-recorded values rather than retail-binary-extracted constants - useful as labels for the binary monster records `crates/actor-formats/src/monster_archive.rs` decodes from PROT 0867).
  - `bosses.toml` is rewritten around the per-fight layer (named attacks + MP cost, XP / gold / item rewards, recommended party level) for all 18 main-story B-code bosses plus the Lapis superboss.
  - `magic.toml` grows `absorb_lv1` / `absorb_lv2` / `absorb_lv3` integer-percent fields per Seru spell (Gimard 55/60/80, Gilium 1/1/1, the full 21-spell table); the per-cast XP curve and damage-scaling multipliers live in `legaia_gamedata::magic_leveling`.
- **ZetaPhoenix** - the **Super Arts Pack**, a mod adding five Super Arts per character with their own names, hit counts and animations, contributed as a 3764-byte RAM block. The disc patcher installs those bytes unmodified behind `--super-arts-pack` ([`crates/patcher/data`](crates/patcher/data/README.md), [randomizer.md](docs/tooling/randomizer/equipment-arts.md#super-arts-pack-by-zetaphoenix)). Same author as the "Legaia Arts Data" spreadsheet above.
- [**Henrique Stanke Scandelari (Stann0x)**](https://github.com/Stann0xus) - a music-track disambiguation that cross-references every BGM cue across its four naming spaces (the internal debug sound-test ID + working title, the in-game context it plays in, the official OST title, and a proposed relocalization title). Incorporated as [`docs/reference/music-tracks.md`](docs/reference/music-tracks.md) - the human-readable label layer for the extracted SEQ/BGM tracks, in the same curated-reference spirit as the game-data tables above.
  - Also a RAM / debug-code survey of the retail executable, verified against the disc before it went in. It found why the debug menu's `TMD TEST` crashes on a retail console (its draw buffers are hard-coded at `0x80400040` / `0x80419040`, which only the 8 MB development console has), that `TEST` hangs and `READ` jumps into an overlay that is no longer loaded ([`boot.md`](docs/subsystems/boot.md#two-debug-modes-that-cannot-run-on-a-retail-console)), and where unused RAM sits above the overlay slots, under the interrupt stack and in uncalled code ([memory map](docs/reference/memory-map.md#free-ram-and-stack-0x801fa9d8-0x801fffff)).
- **the_rabidsquirel** - community research on how the battle AP gauge fills, measured with save states on retail: the `+8` every character gains at the end of its own action (Spirit's `+32` replacing it), the AP a party member gains when an enemy's hit lands on them, the 9 AP a Miracle Art leaves, and that a level-9 Vera / Orb / Spoon heal doubles the target's AP. Checked against the disassembly in [`battle-formulas.md`](docs/subsystems/battle-formulas.md#the-battle-ap-gauge---every-writer), which also led the port to apply the doubling.
- The PSX scene generally - Sony PsyQ docs, Martin Korth's [PSX-SPX](https://problemkaputt.de/psx-spx.htm), and decades of accumulated TIM/TMD/SPU documentation.
- Reference projects whose legal pattern this repo follows: ScummVM, OpenRCT2, OpenMW, OpenLara.

This project does not redistribute Sony's IP. You bring your own disc image. Tooling co-authored with AI agents under human direction.
