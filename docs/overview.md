# Overview

Legend of Legaia is a 1998 PlayStation RPG by Contrail / Prokion / SCEI. This repository holds a playable from-scratch Rust port of it (native and in the browser), the tools that extract and patch the retail disc, and the reverse-engineering documentation both are based on. Everything runs from a disc image the user supplies; no Sony-owned bytes are committed or shipped (the root [`README.md`](../README.md#you-bring-the-disc) has the full position).

This page describes what the project consists of, how the disc's data is layered, and where to read next.

## The project in four parts

| Part | What it is | Entry point |
|---|---|---|
| **The port** | The game's engine re-implemented in Rust. Field, battle, menus, minigames, audio, cutscenes and saves run from the disc's own data, on a native window and in the browser. | [`guides/playing-and-viewing.md`](guides/playing-and-viewing.md), [`subsystems/engine.md`](subsystems/engine.md) |
| **Extraction** | Parsers and CLIs that turn the disc into PNG / WAV / OBJ / JSON / `.glb`, plus viewers. | [`guides/extracting-assets.md`](guides/extracting-assets.md), [`tooling/extraction.md`](tooling/extraction.md) |
| **The disc patcher** | Randomizer, translation packs, content mods and MIPS code hooks, applied to a user-supplied `.bin` or emitted as a PPF. | [`guides/modding-and-translation.md`](guides/modding-and-translation.md), [`tooling/randomizer.md`](tooling/randomizer.md) |
| **The reference** | Byte-level format specs, subsystem documentation, traced functions and the RAM map, with a source given for each claim. | [`formats/overview.md`](formats/overview.md), [`reference/functions.md`](reference/functions.md) |

The port is written in Rust from the format docs and the Ghidra-traced disassembly. It is not a decompilation or a static recompilation of `SCUS_942.54` ([how the three methods compare](decomp-recomp-reimplementation.md), and [the method this one follows](porting-by-reimplementation.md)). Retail behaviour is the measured reference and a retail-faithful mode stays testable, but the port also adds to it: enhanced lighting, volumetric fog, the camera-occlusion fade, precise movement and VR ship as toggles, several on by default ([`subsystems/engine.md`](subsystems/engine.md#fidelity-and-enhancements)).

## How the layers stack

Terms used throughout the docs: **PROT** is `PROT.DAT`, the game's main archive; **CDNAME** is `CDNAME.TXT`, the name map for its entries; **LZS** is the game's compression; an **overlay** is a block of code the game loads into RAM on demand; **SCUS** is `SCUS_942.54`, the main executable.

```mermaid
flowchart TD
    disc["PSX disc image<br/>Mode 2 / 2352-byte sectors"]
    files["ISO9660 files<br/>PROT.DAT, DMY.DAT, SCUS_942.54, MOV, XA, CDNAME.TXT"]
    entries["1233 PROT entries<br/>named through CDNAME.TXT"]
    contents["Entry contents<br/>LZS streams, packs, DATA_FIELD streams, scene bundles, code overlays"]
    subs["Sub-assets<br/>TIM, TMD, VAB, SEQ, MES, ANM, MDT, scripts, tables"]

    disc -- "crates/iso" --> files
    files -- "crates/prot" --> entries
    entries -- "crates/disc-audit: classify<br/>crates/container-formats: dispatch" --> contents
    contents -- "crates/lzs, the format-family crates" --> subs
```

| Layer | Crate | Spec |
|---|---|---|
| Raw sectors and the ISO9660 file listing; `RawDisc::read_sector(lba)` returns the 2048 user-data bytes | `iso` | [`formats/disc.md`](formats/disc.md) |
| PROT table of contents and entry sizes | `prot` | [`formats/prot.md`](formats/prot.md) |
| Entry names: `#define name N` marks a block start, names inherit forward | `prot` | [`formats/cdname.md`](formats/cdname.md) |
| LZS compression | `lzs` | [`formats/lzs.md`](formats/lzs.md) |
| Per-entry classification and the type-byte dispatch | `disc-audit`, `container-formats` | [`formats/asset-type.md`](formats/asset-type.md) |
| Streaming containers and packs | `container-formats`, `prot` | [`formats/data-field.md`](formats/data-field.md), [`formats/pack.md`](formats/pack.md), [`formats/tim-pack.md`](formats/tim-pack.md) |
| Per-scene bundles: meshes, textures, sound, scripts, tables | `scene-formats` | [`formats/scene-bundles.md`](formats/scene-bundles.md) |
| Effect 2-pack (`efect.dat`) and the `0x02018B0C` TMD-pack chunk | `container-formats` | [`formats/effect.md`](formats/effect.md) |
| Runtime code overlays | `overlay-images` | [`formats/mips-overlay.md`](formats/mips-overlay.md), [`tooling/static-overlay-pipeline.md`](tooling/static-overlay-pipeline.md) |
| Sound-driver outputs (`.MAP` / `.PCH` / `.spk` / `.dpk`) and VAB banks | `container-formats`, `vab` | [`formats/sound-driver.md`](formats/sound-driver.md), [`formats/vab.md`](formats/vab.md) |
| Sub-assets: textures, meshes, sound banks, music, dialog, animation | `tim`, `tmd`, `vab`, `seq`, `mes`, `anm`, `mdt` | The per-format pages under [`formats/`](formats/overview.md) |

Movies (`MOV/*.STR`) and streamed audio (`XA/*.XA`) sit outside PROT as ordinary disc files; `mdec` and `xa` decode them ([`subsystems/cutscene.md`](subsystems/cutscene.md), [`formats/xa.md`](formats/xa.md)).

## Where to start reading

Choose by what you are trying to do:

| You want to… | Read |
|---|---|
| Play the port, natively or in the browser | [`guides/playing-and-viewing.md`](guides/playing-and-viewing.md) |
| Install prebuilt binaries or build from source | Root [`README.md`](../README.md#quick-start), then [`guides/getting-started.md`](guides/getting-started.md) |
| Get assets off your disc | [`guides/extracting-assets.md`](guides/extracting-assets.md), then [`tooling/extraction.md`](tooling/extraction.md) |
| Patch your own disc (randomizer, mods) | [`guides/modding-and-translation.md`](guides/modding-and-translation.md), then [`tooling/randomizer.md`](tooling/randomizer.md) |
| Translate the game into your language | [`guides/translating.md`](guides/translating.md), then [`tooling/translation/`](tooling/translation/index.md) |
| Export scenes to Blender / Unity / VRChat | [`tooling/vrchat-world-export.md`](tooling/vrchat-world-export.md) |
| Understand a specific file format | [`formats/overview.md`](formats/overview.md) → per-format page |
| Understand how a runtime subsystem works | [`subsystems/`](subsystems/) - boot, asset loader, script VM, move VM, renderer, audio, battle, minigames |
| Understand why the port is a new engine, and how the routes compare | [`decomp-recomp-reimplementation.md`](decomp-recomp-reimplementation.md) |
| Follow the porting method, from the disc to a checked port | [`porting-by-reimplementation.md`](porting-by-reimplementation.md) |
| Understand the Rust port's architecture | [`subsystems/engine.md`](subsystems/engine.md) |
| Measure the port against retail | [`tooling/retail-compare.md`](tooling/retail-compare.md), [`tooling/full-game-ladder.md`](tooling/full-game-ladder.md), [`tooling/host-drift.md`](tooling/host-drift.md) |
| Reverse a new function in Ghidra | [`tooling/ghidra.md`](tooling/ghidra.md) |
| Reuse the parsers or the method on another PS1 game | [`tooling/reusing-for-other-ps1-games.md`](tooling/reusing-for-other-ps1-games.md), [`tooling/retail-oracle-method.md`](tooling/retail-oracle-method.md) |
| Capture a runtime overlay | [`tooling/overlay-capture.md`](tooling/overlay-capture.md) |
| Look up a key function or RAM address | [`reference/functions.md`](reference/functions.md), [`reference/memory-map.md`](reference/memory-map.md) |
| Cross-reference another region's build | [`reference/builds.md`](reference/builds.md) |
| Find an open question to work on | [`reference/open-rev-eng-threads.md`](reference/open-rev-eng-threads.md) |
| Look up an answered question and the strength of its evidence | [`reference/re-settled-threads.md`](reference/re-settled-threads.md) |
| Check whether a plausible reading was already disproved | [`reference/re-do-not-re-walk.md`](reference/re-do-not-re-walk.md) |

## Workspace

The repo is a Cargo workspace. Crate naming: package `legaia-foo`, lib `legaia_foo` for the game-specific crates, and `psx-foo` / `psx_foo` for the generic PS1 crates listed in [`reusing-for-other-ps1-games.md`](tooling/reusing-for-other-ps1-games.md); one library per crate, plus a command-line binary behind the crate's default-on `cli` feature where it has one. `asset` is the exception: it is only the `asset` binary. Every dependency is declared once in the root `[workspace.dependencies]`. Each crate's `README.md` documents its own scope and CLI.

```mermaid
flowchart TD
    subgraph formats["Formats and extraction"]
        container["iso, prot, lzs"]
        hub["format families<br/>container-formats, scene-formats, actor-formats,<br/>minigame-formats, ui-formats, game-tables, overlay-images"]
        perfmt["tim, tmd, vab, xa, seq, mes, anm, mdt, art, font, mdec, save"]
        audit["disc-audit: measures the whole disc"]
        extract["extract: legaia-extract<br/>asset: the asset CLI"]
        container --> hub --> audit --> extract
        perfmt --> hub
    end
    subgraph port["The port"]
        vm["engine-vm, engine-battle-vm, engine-cast, engine-motion-vm"]
        kernels["World-free kernels<br/>engine-system, engine-mode, engine-dialog, engine-camera, engine-dev-menu, engine-run-rules, engine-battle,<br/>engine-effects, engine-field, engine-fishing, engine-minigames, engine-modes, engine-expansion,<br/>engine-menus, engine-battle-menus, engine-title, engine-minigame-scenes, engine-battle-loop"]
        scene["engine-scene: scene resolution + loading"]
        core["engine-core: World and its tick"]
        drivers["World drivers<br/>engine-scene-host, engine-menu-runtime, engine-battle-hud,<br/>engine-world-views, engine-cheats, engine-save-state"]
        audio["engine-audio: SPU + sequencer"]
        session["engine-session: BootSession"]
        present["engine-screens<br/>over engine-ui + render-kernels"]
        native["engine-shell: legaia-engine<br/>engine-render (winit + wgpu)"]
        web["web-play: browser hosts<br/>in the two WASM bundles"]
        vm --> kernels
        kernels --> scene
        scene --> core
        core --> drivers
        drivers --> session
        audio --> session
        drivers --> present
        session --> native
        session --> web
        present --> native
        present --> web
    end
    subgraph mod["Disc patcher"]
        dp["disc-patch"]
        layers["translate, code-hooks, arts-patch, texture-replace,<br/>party-swap, delilas-party, delilas-challenge"]
        patcher["patcher: legaia-patcher"]
        dp --> layers --> patcher
    end
    hub --> vm
    hub --> dp
    patcher --> web
```

An arrow runs from a crate to the crates built on it. The exact edges, and the check that enforces them among the engine's kernel crates, are in [`subsystems/engine.md`](subsystems/engine.md#crate-layering).

**Formats and extraction.** The disc layer `iso`, `prot`, `lzs` uses the shared checked readers in `bytes`. The per-format parsers are `tim`, `tmd`, `vab`, `xa`, `seq`, `mes`, `anm`, `mdt`, `art`, `font`, `mdec` and `save`.

The format-family crates build on them: `container-formats` (asset dispatch, chunk stream, pack), `scene-formats` (field and world-map scenes), `actor-formats` (the character and monster model formats), `minigame-formats`, `ui-formats`, `game-tables` (the static data tables) and `overlay-images` (the code-overlay image formats). `disc-audit` measures the whole disc, `asset` is the command-line binary for it and the format families, and `extract` runs the whole pipeline. `mednafen` and `pcsx-redux` read emulator save states over the shared `ram-image`; `gamedata` and `cheats` are curated label sets.

**The port.** `engine-core` contains the `World` and its tick. Above it, the World drivers operate a running `World` from outside: `engine-scene-host` (scene entry and tick), `engine-menu-runtime` (the pause menu), `engine-battle-hud` and `engine-world-views` (the hosts' reads), `engine-cheats` and `engine-save-state` (LGSF saves).

Directly below `engine-core`, `engine-scene` reads from the disc: it resolves a scene to its PROT entries and loads the scene's data, and it does not use `World`.

Below that are the kernels, which do not use `World` - `engine-battle`, `engine-field`, `engine-menus` with its siblings `engine-battle-menus` (the battle command picker) and `engine-title` (the title front end), `engine-dialog`, `engine-effects`, `engine-system`, `engine-mode`, `engine-camera` (the shared GTE camera), `engine-dev-menu` (the developer-menu bodies), `engine-minigames` and `engine-fishing`, and `engine-minigame-scenes` over both, `engine-battle-loop` (the battle loop's state below `World`), `engine-run-rules` (difficulty presets, New Game+, the randomizer seed), `engine-modes` (the port's own game modes) and `engine-expansion` (an expansion pack's runtime) -
and the ported VMs in `engine-vm`, `engine-battle-vm` (the battle side, with the slot-B cast / summon modules one rank above it in `engine-cast`) and `engine-motion-vm`. No crate re-exports another, so a path's first segment is the crate that contains the code.

On the presentation side, `engine-ui` builds renderer-agnostic draw lists over the shared `render-kernels`; `engine-screens` composes the screens that both hosts draw (shop family, battle HUD, pause menu); `engine-session` is the `BootSession` and BGM director that every play host runs. `engine-render` (winit + wgpu) is the native renderer and `engine-audio` (SPU + sequencer; cpal natively, WebAudio in the browser) the audio stack both hosts link, `engine-shell` is the `legaia-engine` binary, `engine-export` the `.glb` exporter behind `export-glb`, and `parity` contains the retail comparisons, which use the capture seeds in `engine-capture`.

`asset-viewer`, the `web-play` browser hosts and the WASM modules that ship them (`web-play-bundle` for the play, minigames and game-modes pages, `web-viewer` for every other page, `web-party` loaded only when a pack names a party) are in the same layer. `engine-netplay` puts the `netplay` crate's rooms and lockstep cores into the play hosts.

**Mods and the desktop programs.** `expansion-format` is the expansion-pack format and `mod-sdk` (the `legaia-mod` binary) builds packs from text; `randomizer` contains the seeded planning that both the patcher and the run rules use. `explorer` (Legaia Explorer) and the game launcher share `app-theme` and `updater`, and `release-version` is the number every shipped program reports.

The port ships three hosts (programs that run the engine): the native `play-window`, the browser play page, and the browser minigames page. `engine-session`, `engine-screens` and `engine-ui` have no wgpu or winit dependency (and reach cpal only through `engine-audio` on native targets), so the same session code runs natively and in `wasm32`. The checks that keep the hosts consistent are in [`tooling/host-drift.md`](tooling/host-drift.md).

**The disc patcher.** `patcher` (the `legaia-patcher` binary) is built on `disc-patch` (sector write-back, PPF output, the free-space ledger), with `translate` (language packs), `party-swap` (the battle-model swap kernels), `texture-replace` (texture, battle-art and save-icon replacement), `code-hooks` (MIPS code injection), `arts-patch` (the Tactical Arts mods), `delilas-party` (the play-as-Delilas mod) and `delilas-challenge` (the Delilas Challenge dome course) as separate crates under it.

Build and test:

```bash
cargo build --release                             # every binary, into target/release/
cargo test --workspace --profile release-test     # CI's test profile: release opt-level, no LTO
cargo test -p <crate> --test integration foo::    # one tests/foo.rs of a crate
```

Each crate's `tests/*.rs` build as one `integration` binary, which is why a single file is selected by module path. `engine-core`, `engine-scene`, `engine-scene-host`, `engine-session`, `parity` and `web-play` are the exception: they mount them into the unit-test target, which compiles the crate once instead of twice, so there a file is `--lib integration::foo::` ([engine-core README](../crates/engine-core/README.md#tests)). Disc-gated tests skip when `LEGAIA_DISC_BIN` is unset - see [`tooling/extraction.md`](tooling/extraction.md).

## Public docs vs operational state

The documents under `docs/` and the pages under `site/` are technical reference. They describe the formats and subsystems as they are, and contain no roadmaps, status tables or session notes. Operational state (work-in-progress, "what to do next") is in git log and PR descriptions.
