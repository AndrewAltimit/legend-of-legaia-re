# Engine reimplementation

The engine is a from-scratch Rust port of Legend of Legaia (NA, `SCUS-94254`). You give it your own disc image; it reads every asset straight off that image (`--disc`, no extraction step) and runs the game through its own ports of the retail runtime: the script VMs, field movement, battle, menus, minigames, audio and movies. It runs natively (winit + wgpu) and in the browser (WASM), and both run the same simulation code.

Most of the game works on both hosts: the title and opening, field and town scenes with their event scripts and dialogue, the world map, battles with Tactical Arts and Seru magic, the pause menu and shops, the five minigames, sequenced music and sound effects, FMV movies, and saves (the engine's own format and real memory-card blocks).

The rough edge is parity detail: residual differences against retail frames and RAM are measured and ranked by the [retail comparison corpus](../tooling/retail-compare.md). The [full-game ladder](../tooling/full-game-ladder.md) clears every story segment from a retail save at its milestone, and one New Game played straight through on pad input, reloading only its own saves after a wipe, reaches the credits as well - the ladder's [continuous run](../tooling/full-game-ladder.md#the-continuous-run), measured on several dealt hands of the rand stream; a different deal meets different fights, so that figure is a ratchet, not a guarantee.

The code is written from the project's own reverse-engineering record - Ghidra disassembly dumps and live emulator probes - not translated from the executable. See [Legal posture](#legal-posture).

## At a glance

| Question | Answer |
|---|---|
| What runs it | `legaia-engine` (native: launcher, `play-window`, headless `play`) and the site's play and minigames pages (WASM). |
| What it needs | A user-supplied disc image. No Sony bytes ship in the repo or in any release. |
| Simulation | One `World::tick` per retail vsync, fixed 60 Hz, deterministic; shared by every host. |
| Rendering | Native: wgpu with a software PSX VRAM. Browser: the site's WebGL renderer, fed by the same wgpu-free draw kernels. |
| Audio | A from-scratch 24-voice SPU model plus an SsAPI-shaped sequencer; cpal natively, WebAudio in the browser. |
| Retail vs. enhanced | Retail behaviour is measured ground truth and stays one toggle away; enhancements ship on by default where they are clearly better. See [Fidelity and enhancements](#fidelity-and-enhancements). |
| How it is checked | Parity oracles against emulator save states, a record / replay determinism format, a soak harness, and host-drift gates. |

## Goals and non-goals

**Goal:** a playable port of the NA release on modern systems, native and in the browser. The engine targets the NA disc; other regions are not supported by it yet. (The official PAL discs matter to the [translation toolchain](../tooling/pal-localizations.md), which works on the disc.)

"Port" is grounded in retail, not bound by it. The dumps, the format docs and the parity oracles pin what the original does - damage arithmetic, RNG, script pacing, save-record layout - and the engine reproduces it in its retail-faithful mode. That ground truth is a measuring stick, not a ceiling.

**Non-goals:**

- **Decompilation or static recompilation of `SCUS_942.54`.** No byte-matching decompile is attempted and nothing is auto-translated from the MIPS.
- **Losing retail.** The port departs from retail freely, but never silently: departures live behind toggles and the oracles keep "faithful" a testable claim. A quirk is behaviour to preserve in the faithful mode and fair game to improve outside it.
- **Re-authoring the game's assets.** Every texture, mesh, sample and sequence comes off the user's disc at runtime. Nothing is upscaled, redrawn or bundled.

Modding and translation are not on that list. The [randomizer](../tooling/randomizer.md) and [language packs](../tooling/translation/index.md) are shipped tracks of this repo. They patch a user-supplied `.bin` and do not touch the engine, but what the patcher proves out against retail - randomizer logic, softlock fixes, tuning sliders - is expected to graduate into engine toggles.

**Expansion packs** are the engine-side counterpart: new content made for the port - maps, fights and bosses, a level curve, quests, trading cards, game modes - loaded beside the user's disc and naming disc content only by coordinate ([expansion-pack](../formats/expansion-pack.md)). With no pack loaded every hook is the identity, so the retail game plays bit for bit. The port's own game modes ([expansion-modes](expansion-modes.md)) and [netplay](netplay.md) build on the same seat.

## Crate layering

The site's [crate map](https://andrewaltimit.github.io/legend-of-legaia-re/crates.html) draws the whole workspace interactively - every crate in its band, what it uses and what uses it, and the path a scene takes from the disc to the screen. Its data, the README's crate diagram and the README's layer list are generated by [`gen-crate-map.py`](../../scripts/ci/gen-crate-map.py) from the manifests, `CLAUDE.md` and the layering table below; `--check` fails when any of them is stale.

The workspace is two stacks that meet at the format parsers. The preservation stack turns the disc into typed data; the engine stack turns typed data into a running game. Arrows point from a crate to what it depends on, with transitive edges omitted.

```mermaid
flowchart BT
    FMT["per-format crates<br/>iso prot lzs tim tmd vab xa seq mes anm art font save"]
    FAM["format-family crates<br/>container-formats scene-formats actor-formats<br/>minigame-formats ui-formats game-tables overlay-images"]
    ESYS["engine-system"]
    EMODE["engine-mode"]
    EDLG["engine-dialog"]
    ECAM["engine-camera"]
    EDEV["engine-dev-menu"]
    EBV["engine-battle-vm"]
    ECAST["engine-cast"]
    EMV["engine-motion-vm"]
    EVM["engine-vm"]
    EB["engine-battle"]
    RK["render-kernels"]
    EFX["engine-effects"]
    EFIELD["engine-field"]
    EFISH["engine-fishing"]
    EMG["engine-minigames"]
    EMENU["engine-menus"]
    ETTL["engine-title"]
    EBMENU["engine-battle-menus"]
    EBL["engine-battle-loop<br/>BattleState, CastFxState"]
    EMGS["engine-minigame-scenes"]
    ESCN["engine-scene<br/>Scene, ProtIndex"]
    CORE["engine-core<br/>World"]
    SH["engine-scene-host<br/>SceneHost"]
    MR["engine-menu-runtime<br/>MenuRuntime"]
    BHUD["engine-battle-hud<br/>HUD reads"]
    WV["engine-world-views<br/>field reads"]
    ECHT["engine-cheats<br/>WorldCheats"]
    ESAV["engine-save-state<br/>WorldSaveState"]
    EUI["engine-ui"]
    EREN["engine-render<br/>wgpu"]
    EAUD["engine-audio<br/>SPU + sequencer"]
    SESS["engine-session<br/>BootSession"]
    SCR["engine-screens"]
    EXP["engine-export"]
    PAR["parity"]
    SHELL["engine-shell<br/>native host"]
    WEBP["web-play<br/>browser play page"]
    WEBM["web-minigames<br/>browser minigames page"]
    WEB["web-viewer<br/>wasm bundle + site tools"]

    FAM --> FMT
    EDLG --> FMT
    EMODE --> ESYS
    ECAM --> ESYS
    EDEV --> ESYS
    ETTL --> ESYS
    ETTL --> FAM
    EBV --> ECAM
    EBV --> FAM
    EMV --> ESYS
    EMV --> FAM
    EVM --> FAM
    EB --> EBV
    ECAST --> EBV
    ECAST --> RK
    EB --> RK
    RK --> ECAM
    RK --> EVM
    EFX --> RK
    EFX --> EB
    EFIELD --> EMODE
    EFIELD --> EDEV
    EFIELD --> EMV
    EFIELD --> EDLG
    EFIELD --> RK
    EMENU --> EB
    EMENU --> EDEV
    EFISH --> EFIELD
    EMG --> EFISH
    EMENU --> EMG
    EBMENU --> EB
    EBMENU --> EMG
    EMGS --> EBMENU
    EMGS --> ESCN
    ESCN --> EFIELD
    EBL --> EBMENU
    EBL --> EMENU
    EBL --> ECAST
    EBL --> EFX
    CORE --> EBL
    CORE --> ESCN
    CORE --> EFX
    CORE --> EMGS
    EUI --> RK
    EUI --> EBV
    EREN --> EUI
    EAUD --> FMT
    SH --> CORE
    MR --> SH
    BHUD --> CORE
    WV --> CORE
    SH --> WV
    ECHT --> CORE
    ESAV --> CORE
    SESS --> MR
    SESS --> BHUD
    SESS --> EAUD
    SCR --> MR
    SCR --> EUI
    SCR --> BHUD
    SCR --> WV
    PAR --> BHUD
    PAR --> SESS
    SHELL --> PAR
    SHELL --> SCR
    SHELL --> ECHT
    SHELL --> ESAV
    SHELL --> EXP
    EXP --> CORE
    SHELL --> EREN
    WEBP --> SESS
    WEBP --> SCR
    WEBP --> ECHT
    WEBP --> ESAV
    WEB --> WEBP
    WEBP --> WEBM
    WEBM --> SESS
```

The shape to read off it:

- **Every crate names the crate that owns the code it uses.** No crate re-exports another workspace crate, so the first segment of a path is where the code is.
- **The format-family crates are the top of the preservation stack.** `container-formats`, `scene-formats`, `actor-formats`, `minigame-formats`, `ui-formats`, `game-tables` and `overlay-images` hold the Legaia-specific formats over the per-format parsers. `asset` is the `asset` command-line binary over them and `disc-audit`; it has no library.
- **`engine-system`, `engine-dialog`, `engine-camera` and the VM crates are the bottom of the engine stack.** `engine-battle-vm`, `engine-motion-vm` and `engine-vm` hold the bytecode interpreters and state machines. They know nothing about GPU, audio or the `World`; each reaches the rest of the engine through a `Host` trait. The three VM crates are siblings: `engine-vm` depends on no engine crate at all, `engine-motion-vm` only on `engine-system`, `engine-battle-vm` on `engine-system` and `engine-camera`, and none of them names another.
- **`engine-camera` is the shared GTE camera** (build, projection, the op-`0x45` mover, shake, the camera-relative glide, the follow camera's distance preset) that the battle camera script, the field camera, the Baka Fighter duel and the draw kernels all run on.
- **`engine-dev-menu` is the field overlay's developer-menu bodies,** held below both the field kernels and the menu front end: the field's op-`0x49` submode hub and panel code run its row kernels, and the dev menu screen and the pause menu's equip session run the same kernels and the equip applier.
- **`engine-cast` sits one rank above `engine-battle-vm`.** It holds the slot-B cast / summon module bodies the battle action SM pages in; they call the action SM's helpers, the formulas and the camera script, and nothing below names them. A draw packet a module body records for the hosts sits in `render-kernels`, so the draw-list builders project it without naming a module.
- **A ring of `World`-free kernel crates sits above them** (`engine-mode`, `engine-battle`, `engine-effects`, `engine-field`, `engine-fishing`, `engine-minigames`, `engine-menus`, `engine-battle-menus`, `engine-battle-loop`, `engine-title`, `engine-scene`, `engine-minigame-scenes`). Each holds rules and state that never touch the `World` struct, so it can be unit-tested alone.
- **`engine-scene` is the disc-facing half of scene handling.** It resolves a CDNAME scene to its PROT entries (`Scene`, `ProtIndex`), decodes what the scene is built from (`SceneResources`, `SceneAssets`, the model bank, the environment draw resolver and assembly kernel) and holds the virtual filesystem. It names no `World`, so a tool that only reads scenes links it without the simulation, and it is a row of the layering table like the other kernels: `engine-minigame-scenes` builds the dance and fishing venues on it.
- **`engine-battle-loop` is the battle loop's state, one rank below `engine-core`.** It holds the two battle sub-structs of `World` (`BattleState`, `CastFxState`) with the round flow and the frame clock, and every step that reads or writes that state and nothing else: the per-seat stat block and buffs, the status gates, the command-flow byte and the sparring tutorial's boxes, the HUD glides, the clip-tag ladder, the module stagers. A step that also needs the actor table, the party, the disc tables or the RNG stays an `impl World`; an inherent `impl` sits beside its type, so the loop driver, the action SM's host and the cast band's module runs stay in `engine-core` until the state they share moves down with them.
- **`engine-core` is where they meet.** It owns `World` and implements the per-VM `Host` traits. A module there that shares its name with a kernel module (`dance`, `mode`, `camera`, ...) holds only the functions that read a `World` or a `Scene`; the rules are in the kernel crate.
- **Presentation is a separate branch.** `render-kernels` -> `engine-ui` -> `engine-render` and `engine-audio` do not depend on `engine-core`; the hosts compose them with it. `render-kernels` is also what the effect, field and minigame kernels link for GTE math.
- **Two layers drive a `World` from outside, directly above `engine-core`.** `engine-scene-host` holds `SceneHost` (scene entry and tick, BGM routing, the FMV hand-off, save resume, the live-scene preview); `engine-menu-runtime` holds the pause menu over the world (`MenuRuntime`, the field-menu dispatcher). Nothing in `engine-core` names either, so a `World` change rebuilds them but a scene-host or menu change does not rebuild the simulation. The `World` fields the scene entry seeds are `pub` for that reason.
- **The battle HUD's reads of `World` are their own crate above `engine-core`.** `engine-battle-hud` answers what the in-battle screen shows off the battle state (phase word, command chips, commit log, plaques and their glides, banners, badges, the Magic / Item window models, the spoils and loss windows) and fills the `BattleHud` model. The simulation names none of it: the two battle-screen facts the battle loop decides on, the Ra-Seru refusal and the result windows' raise glide, are `BattleState` methods in `engine-battle-loop`, over the glide step `LogLaunch::seat_dy` in `engine-battle-vm` that both sides share.
- **The hosts' other reads of `World` are a sibling crate.** `engine-world-views` holds what a host draws off the live world, the battle HUD aside: the per-frame camera resolution (`camera_view`), the visible-tile crop policy, scene staging (placed-draw liveness, the story-hidden set, `assemble_field_scene`), the world-map markers and sky, the field party HUD, the battle bodies' draw reads (`battle_draws`: ghosts, weapon trail, ground shadow, floor clip), and the shop / pause / tile-board / timed-fight / Muscle Dome view models. The simulation names none of it.
- **Cheats are a crate above `engine-core` too.** `engine-cheats` holds the player cheat list (`PlayerCheat`, applied through the `WorldCheats` extension trait on `World`) and the GameShark code applier. They write a `World` the host owns and nothing in the simulation calls them.
- **LGSF saves are a crate above `engine-core`.** `engine-save-state` holds the full save-file round trip (`WorldSaveState::save_full` / `load_full`, the story-flag half a card load hydrates first, and the option words a save carries), applied through an extension trait on `World` the way the cheats are. The simulation never saves a file; the per-record half it does run (`World::save_party` / `load_party`, which the tick and New Game call) stays in `engine-core`. The round-trip tests live with the crate.
- **`engine-session` and `engine-screens` are the host-shared top.** `BootSession` (scene host + per-frame order + BGM director), the boot front end (`FrontEnd`: logos, title, attract hand-off) and the shop-family screens are written once and ticked by both play hosts.
- **`engine-export` is a tool layer above `engine-core`, not a host layer.** The `.glb` world exporter steps a scratch `World` to bake animation and traversal data, so it needs the simulation; nothing in the simulation needs it, and only the native binary links it.

### Dependency table

Internal dependencies as declared in each crate's `Cargo.toml`. "Format-family crates" means the seven in the diagram.

| Crate | Depends on | Role |
|---|---|---|
| `bytes`, `iso`, `prot`, `lzs`, `tim`, `mes`, `anm`, `mdt`, `art`, `font`, `save`, `seq`, `vab`, `cheats`, `gamedata`, `ram-image` | - | Leaf crates: per-format parsers, label sets, RAM-image analysis. |
| `tmd` | `tim` | Legaia TMD meshes. |
| `xa` | `iso` | XA-ADPCM. |
| `mdec` | `xa` | Movie decoder. |
| `overlay-images` | `lzs`, `bytes` | Code-overlay images: detection, load bases, slot-B module layout. |
| `game-tables` | `overlay-images`, `bytes`, `font` | Decoded data tables in `SCUS_942.54` and the overlays. |
| `container-formats` | `anm`, `lzs`, `tim`, `tmd`, `bytes` | Asset-type dispatcher, descriptor, DATA_FIELD chunk stream, pack. |
| `scene-formats` | `container-formats`, `overlay-images`, `lzs`, `tim`, `tmd`, `bytes` | Field and world-map scene formats, the field-VM disassembler. |
| `actor-formats` | `container-formats`, `game-tables`, `lzs`, `prot`, `tim`, `tmd`, `bytes`, `art`, `font` | Character and monster model formats + glTF export. |
| `minigame-formats` | `container-formats`, `lzs`, `prot`, `tim`, `tmd`, `vab` | The minigames' disc data. |
| `ui-formats` | `container-formats`, `prot`, `tim`, `overlay-images` | The formats the 2D interface is drawn from. |
| `disc-audit` | the format-family crates + `anm`, `lzs`, `mdec`, `mes`, `prot`, `tim`, `vab`, `bytes` | Tooling that measures the whole disc rather than parsing one format. |
| `asset` | `disc-audit` + the format-family crates | The `asset` binary. |
| `extract` | `iso`, `prot`, `container-formats`, `disc-audit`, `tim`, `xa`, `font` | Disc -> files pipeline. |
| `mednafen` | `ram-image`, `actor-formats`, `cheats` | Mednafen save-state reader. |
| `pcsx-redux` | `ram-image` | PCSX-Redux save-state reader. |
| `disc-patch` | `iso`, `prot`, `lzs`, `actor-formats`, `scene-formats` | `DiscPatcher`, PPF, space ledger. |
| `translate` | `disc-patch`, `art`, `font`, `lzs`, `prot`, `actor-formats`, `container-formats`, `game-tables`, `scene-formats` | Language packs. |
| `party-swap` | `actor-formats`, `container-formats`, `lzs`, `tim`, `tmd`, `bytes` | Battle-model swap kernels. |
| `texture-replace` | `disc-patch`, `disc-audit`, `actor-formats`, `game-tables`, `ui-formats`, `iso`, `lzs`, `tim` | Image replacement. |
| `code-hooks` | `actor-formats`, `game-tables` | MIPS encoders, simulator, hook mods. |
| `arts-patch` | `code-hooks`, `randomizer`, `game-tables`, `art`, `iso`, `lzs` | Tactical Arts mods: combo randomizer, art power, AP hooks, Super Art list. |
| `delilas-party` | `party-swap`, `arts-patch`, `code-hooks`, `texture-replace`, `translate`, `disc-patch`, `actor-formats`, `game-tables`, `art`, `lzs`, `vab`, `xa`, `randomizer` | The play-as-Delilas mod. |
| `delilas-challenge` | `code-hooks`, `disc-patch`, `game-tables`, `scene-formats`, `lzs`, `mes` | The Delilas Challenge dome course and custom items. |
| `patcher` | the eight above + format-family and parser crates | The `legaia-patcher` CLI. |
| `web-patcher` | `patcher`, its layer crates + format-family and parser crates | The site's ROM patcher, texture replacer and language workbench as wasm exports; names no engine crate. |
| `engine-system` | `cheats`, `gamedata` | Input, fades, streaming, sound state. |
| `engine-mode` | `engine-system`, `game-tables`, `bytes` | The game-mode seat. |
| `engine-dialog` | `font`, `mes` | Dialog pager, dialog window, text balloon. |
| `engine-camera` | `engine-system` | The shared GTE camera: build, projection, mover, shake, camera-relative glide, distance preset. |
| `engine-dev-menu` | `engine-system`, `overlay-images` | The field overlay's dev-menu bodies: row model, value steps, flag editor, equip applier, row-action dispatcher. |
| `engine-battle-vm` | `engine-camera`, `engine-system`, `actor-formats`, `game-tables`, `overlay-images`, `scene-formats`, `art` | Battle action SM, formulas, battle camera script, battle-overlay leaves. |
| `engine-cast` | `engine-battle-vm`, `engine-camera`, `engine-system`, `render-kernels`, `game-tables`, `overlay-images` | Slot-B cast / summon module ticks, their camera and countdown, cast-arm kernels. |
| `engine-motion-vm` | `engine-system`, `scene-formats` | The two per-actor motion VMs. |
| `engine-vm` | `scene-formats`, `minigame-formats`, `anm` | Field, move, effect and window-widget VMs; no GPU or audio deps. |
| `engine-battle` | `engine-battle-vm`, `engine-system`, `render-kernels`, `actor-formats`, `game-tables`, `scene-formats`, `ui-formats`, `art`, `anm`, `save`, `tim`, `tmd`, `bytes` | `World`-free battle kernels. |
| `render-kernels` | `engine-camera`, `engine-vm`, `actor-formats`, `overlay-images`, `scene-formats`, `tim`, `tmd`, `font` | GTE math, screen prims, VRAM capture, effect emitters, the battle-intro model; no wgpu. |
| `engine-effects` | `engine-battle-vm`, `engine-system`, `engine-vm`, `render-kernels`, `actor-formats`, `overlay-images`, `tmd` | Effect kernels. |
| `engine-field` | `engine-mode`, `engine-motion-vm`, `engine-dialog`, `engine-camera`, `engine-dev-menu`, `engine-system`, `engine-vm`, `render-kernels`, `actor-formats`, `minigame-formats`, `overlay-images`, `scene-formats`, `anm`, `mes`, `save`, `tmd` | Field kernels: actor programs, camera, cue routers. |
| `engine-fishing` | `engine-field`, `engine-system`, `render-kernels`, `game-tables`, `minigame-formats`, `scene-formats`, `tmd` | Fishing rules engine. |
| `engine-minigames` | `engine-field`, `engine-battle-vm`, `engine-camera`, `engine-system`, `engine-vm`, `render-kernels`, `actor-formats`, `game-tables`, `minigame-formats`, `scene-formats`, `save` | Minigame rules engines. |
| `engine-title` | `engine-system`, `ui-formats`, `tim` | Publisher logos, the title state machine and the title overlay tick. |
| `engine-menus` | `engine-minigames`, `engine-dev-menu`, `engine-camera`, `engine-dialog`, `engine-battle`, `engine-battle-vm`, `engine-system`, `engine-vm`, `actor-formats`, `game-tables`, `scene-formats`, `ui-formats`, `art`, `font`, `save`, `tim` | Menu and memory-card front end. |
| `engine-battle-menus` | `engine-minigames`, `engine-battle`, `engine-battle-vm`, `engine-system`, `actor-formats`, `game-tables`, `minigame-formats`, `ui-formats`, `art`, `save` | Battle command input, command-flow byte, open banner, timed fight, Muscle Dome match session. |
| `engine-minigame-scenes` | `engine-scene`, `engine-battle-menus`, `engine-minigames`, `engine-fishing`, `engine-field`, `engine-battle`, `engine-battle-vm`, `engine-camera`, `engine-mode`, `engine-system`, `engine-vm`, `render-kernels`, `actor-formats`, `container-formats`, `game-tables`, `minigame-formats`, `overlay-images`, `scene-formats`, `prot`, `tim`, `tmd` | The minigames' 3D scene surfaces, venues and the `World`'s minigame seat. |
| `engine-scene` | `engine-field`, `engine-camera`, `engine-dialog`, `engine-system`, `engine-vm`, `render-kernels`, `disc-audit` + the format-family and parser crates | Scene resolution and loading, environment draws, virtual filesystem; no `World`. |
| `engine-battle-loop` | `engine-battle-menus`, `engine-menus`, `engine-cast`, `engine-effects`, `engine-field`, `engine-battle`, `engine-battle-vm`, `engine-mode`, `engine-system`, `render-kernels`, `art`, `game-tables`, `overlay-images`, `ui-formats` | The battle loop's state and the steps over it alone: `BattleState`, `CastFxState`, round flow, frame clock, HUD glides, clip ladder, module stagers. |
| `engine-core` | `engine-scene`, every `engine-*` kernel crate above, `render-kernels` + the format-family and parser crates | `World`, the tick, battle loop, saves. |
| `engine-scene-host` | `engine-world-views`, `engine-core`, `engine-scene`, the kernel crates it enters scenes through + format-family and parser crates | `SceneHost`: scene entry and tick, BGM routing, resume, live preview. |
| `engine-menu-runtime` | `engine-scene-host`, `engine-core`, `engine-scene`, `engine-menus`, `engine-battle`, `engine-battle-vm`, `engine-dev-menu`, `engine-field`, `engine-minigames`, `engine-system`, `art`, `game-tables`, `save`, `ui-formats`, `engine-save-state`, `engine-expansion`, `engine-run-rules` | The pause menu over `World`, the memory-card Save writer, the dev menu's `World` seam. |
| `engine-battle-hud` | `engine-core`, `engine-battle`, `engine-battle-vm`, `engine-battle-menus`, `engine-cast`, `engine-menus`, `engine-mode`, `engine-system`, `art`, `font`, `ui-formats`, `engine-battle-loop` | The battle HUD's reads of `World`, the Magic / Item window models and the result windows. |
| `engine-world-views` | `engine-core`, `engine-scene`, `engine-battle`, `engine-battle-vm`, `engine-camera`, `engine-effects`, `engine-field`, `engine-menus`, `engine-battle-menus`, `engine-minigames`, `engine-mode`, `engine-system`, `render-kernels`, `scene-formats`, `ui-formats`, `tmd` | The hosts' reads of `World` but the battle HUD: per-frame camera, crop policy, scene staging, world-map markers and sky, field party HUD, effect draw lists, battle body draws, menu and minigame view models. |
| `engine-cheats` | `engine-core`, `engine-battle`, `engine-battle-vm`, `engine-menus`, `engine-system`, `cheats`, `game-tables`, `save` | The player cheat list and the GameShark code applier over `World`. |
| `engine-save-state` | `engine-core`, `engine-battle`, `engine-menus`, `engine-mode`, `engine-system`, `save` | The LGSF save-file round trip over `World` (`WorldSaveState`). |
| `engine-ui` | `render-kernels`, `engine-battle-vm`, `game-tables`, `minigame-formats`, `ui-formats`, `tim`, `font` | Draw-list builders; no wgpu. |
| `engine-render` | `engine-ui`, `render-kernels`, `engine-camera`, `tim`, `font` | wgpu renderer. |
| `engine-audio` | `xa`, `vab`, `seq`, `prot` | SPU model, sequencer, output backends. |
| `engine-session` | `engine-battle-hud`, `engine-world-views`, `engine-menu-runtime`, `engine-scene-host`, `engine-core`, `engine-scene`, `engine-audio`, `engine-menus`, `engine-title`, `engine-minigame-scenes`, `engine-battle`, `engine-battle-vm`, `engine-effects`, `engine-field`, `engine-mode`, `engine-system`, `engine-vm`, `render-kernels` + format-family and parser crates | `BootSession` + BGM director + boot front end; no wgpu or winit. |
| `engine-screens` | `engine-battle-hud`, `engine-world-views`, `engine-menu-runtime`, `engine-scene-host`, `engine-core`, `engine-scene`, `engine-ui`, `engine-battle`, `engine-battle-vm`, `engine-dev-menu`, `engine-dialog`, `engine-effects`, `engine-field`, `engine-fishing`, `engine-menus`, `engine-battle-menus`, `engine-title`, `engine-minigame-scenes`, `engine-minigames`, `engine-mode`, `engine-system`, `render-kernels`, `game-tables`, `minigame-formats`, `font` | The screens both hosts draw: shop family, battle HUD, pause menu, dialog box. |
| `engine-export` | `engine-core`, `engine-scene`, `engine-field`, `engine-vm`, `actor-formats`, `game-tables`, `scene-formats`, `tim`, `tmd` | The `.glb` world exporter behind `export-glb`. |
| `engine-capture` | `engine-scene-host`, `engine-core`, `engine-battle`, `engine-battle-vm`, `engine-camera`, `engine-cast`, `engine-dialog`, `engine-effects`, `engine-field`, `engine-battle-menus`, `engine-mode`, `engine-system`, `art`, `save`, `scene-formats`, `engine-battle-loop` | Capture seeds, gates and pad drives shared by `parity` and the native capture child. |
| `parity` | `engine-capture`, `engine-battle-hud`, `engine-session`, `engine-menu-runtime`, `engine-scene-host`, `engine-core`, `engine-scene`, `engine-audio`, `engine-ui`, the kernel crates it measures, `mednafen`, `pcsx-redux`, `ram-image` + parser crates | Parity oracles + retail comparison. |
| `engine-shell` | `parity` (optional, the `oracles` feature), `engine-capture`, `engine-session`, `engine-screens`, `engine-battle-hud`, `engine-world-views`, `engine-cheats`, `engine-export`, `engine-menu-runtime`, `engine-scene-host`, `engine-core`, `engine-scene`, `engine-render`, `engine-ui`, `engine-audio`, the kernel crates + format-family and parser crates | The native host. |
| `web-play` | `engine-session`, `engine-screens`, `engine-battle-hud`, `engine-world-views`, `engine-cheats`, `engine-menu-runtime`, `engine-scene-host`, `engine-core`, `engine-scene`, `engine-ui`, `engine-audio`, `web-minigames`, the kernel crates + format-family and parser crates | The browser play page's runtime. |
| `web-minigames` | `engine-session` (one audio constant), `engine-minigame-scenes`, `engine-scene`, `engine-ui`, `engine-audio`, the minigame kernel crates + format-family and parser crates | The browser minigames page's runtime; no `engine-core`. |
| `web-viewer` | `web-play`, `web-patcher`, `engine-world-views`, `engine-scene-host`, `engine-scene`, `engine-audio`, the kernel crates the viewer pages read + format-family and parser crates | The wasm bundle (`cdylib` over `web-play` and `web-patcher`) and the asset inspectors. |
| `web-play-bundle` | `web-play`, `web-minigames` | The wasm module of the play, minigames and game-modes pages. |
| `web-expansion` | `actor-formats`, `art`, `engine-battle-vm`, `engine-battle`, `engine-expansion`, `engine-scene`, `expansion-format`, `font`, `game-tables`, `gamedata`, `iso`, `scene-formats`, `tmd` | The site's expansion workbench. |
| `explorer` | `actor-formats`, `app-theme`, `art`, `container-formats`, `disc-audit`, `engine-audio`, `engine-scene`, `extract`, `font`, `gamedata`, `game-tables`, `iso`, `lzs`, `mdec`, `mes`, `prot`, `scene-formats`, `seq`, `tim`, `tmd`, `translate`, `vab`, `xa`, `app-theme` | Legaia Explorer, the desktop asset browser. |
| `engine-expansion` | `expansion-format`, `engine-battle`, `engine-system`, `engine-mode`, `engine-modes` | An expansion pack's `World`-free runtime. |
| `engine-modes` | `engine-system`, `expansion-format` | The port's own game modes and card economy. |
| `engine-run-rules` | `randomizer` | The New Game rules, `World`-free. |
| `engine-netplay` | `anm`, `engine-core`, `engine-expansion`, `engine-mode`, `engine-modes`, `engine-scene-host`, `engine-system`, `engine-ui`, `font`, `render-kernels`, `expansion-format`, `netplay`, `tmd` | Netplay in the play hosts. |
| `netplay` | - | Wire protocol, session cores, transports, relay. |
| `retail-exec` | - | R3000 interpreter for retail kernels off the disc. |
| `randomizer` | - | The randomizer's planning logic. |
| `expansion-format` | `art` | The expansion-pack format. |
| `asset-viewer` | `engine-core`, `engine-scene`, `engine-vm`, `engine-battle-vm`, `engine-dialog`, `engine-field`, `engine-mode`, `engine-system`, `engine-ui`, `engine-render`, `engine-audio`, `disc-audit` + format-family and parser crates | Standalone asset viewer. |
| `app-theme` | - | The desktop programs' shared palette (dark and light) and spacing: Explorer, the launcher, the play window's chrome. |

### The layering gate

The edges among the `World`-free kernel crates are a committed table, [`scripts/ci/crate-layering.toml`](../../scripts/ci/crate-layering.toml), and [`check-crate-layering.py`](../../scripts/ci/check-crate-layering.py) fails a `Cargo.toml` that departs from it in either direction: an engine-layer dependency the crate's row does not list, or a listed one the manifest no longer declares. A crate's rank is derived from its row (one more than the highest rank it depends on), so the table has to stay acyclic; `--ranks` prints the stack:

| Rank | Crates |
|---|---|
| 0 | `engine-system`, `engine-dialog`, `engine-vm` |
| 1 | `engine-camera`, `engine-dev-menu`, `engine-mode`, `engine-motion-vm`, `engine-title` |
| 2 | `engine-battle-vm`, `render-kernels` |
| 3 | `engine-battle`, `engine-cast`, `engine-effects`, `engine-field`, `engine-ui` |
| 4 | `engine-fishing`, `engine-minigames`, `engine-scene` |
| 5 | `engine-battle-menus`, `engine-menus` |
| 6 | `engine-battle-loop`, `engine-minigame-scenes` |

Three more rules ride on the same table. A kernel crate depends only on kernel crates, so nothing in it can reach `engine-core`, the session, the renderer or a host. A crate outside the engine layer (a format, tool or patcher crate) never depends on an engine-layer crate. And `engine-system` carries a `foreign` set: the only workspace crates it names are the two label crates `cheats` and `gamedata`.

Most rows follow from the crates' roles. The ones that do not are listed in the table as `[[coupling]]` rows, each naming the items that hold the edge and why it stands. A coupling is an edge that moving a few items would not cut:

- **`engine-battle -> render-kernels` is one constant,** the encounter session's default transition length `battle_intro_styles::INTRO_DURATION_FRAMES`: the battle-intro model sits with its draw half.
- **`engine-minigames -> engine-battle-vm` is the ringside still.** The contest hub picks the still a battle end leaves resident through `panel_backread_loader`; `battle_formulas` is the Muscle Dome's by role.
- **`engine-fishing -> engine-field` is the shared minigame floor** (`minigame_floor`, over `field_regions`): a venue floor is a field `.MAP` walk grid with tile triggers.
- **`engine-minigames -> engine-field` is the dance step markers** (`dance_marker`), tile actors the same floor spawns. Fishing and the other minigames are siblings: the effect parts fishing produces carry their own pool seat, so neither crate names the other.
- **`engine-ui -> engine-battle-vm` is the battle HUD model** (`battle_party_panel`, `battle_commit_log`, the value readout): the draw-list builders project types defined beside the kernels that fill them. The model cannot move below the action SM - its flash ramp stamps the readout's glyph page and the commit log stages off the cursor pose - and the edge points down a rank.

Some edges look thin by item count and stand because the role explains them, or because cutting them would cost more than the edge: `engine-camera` and `engine-motion-vm` reach `engine-system` only for its BIOS `rand` (the leaf's role; a rand-only leaf would move every `rand` call site in the engine), `engine-fishing -> render-kernels` is one GTE divide (render-kernels' role, and already below it through `engine-field`).

Adding an edge means editing the table, which is the point: the row is where the reason goes. A test that exercises another crate's code belongs in that crate's `tests/`, so a `[dev-dependencies]` edge needs its own `dev` entry.

Notes on the split lines:

- **Format crates stay engine-agnostic.** They produce typed in-memory data; the engine turns that into GPU resources and audio buffers.
- **`engine-ui` is the wgpu-free draw layer under `engine-render`.** It builds renderer-agnostic draw lists (`TextDraw` / `SpriteDraw`), which is what lets the browser consume them without linking wgpu. It is not a leaf of the graph: it sits on `render-kernels` and on the battle HUD model in `engine-battle-vm`. It never names a cast module: a draw packet a module body fills and a builder here projects (PROT 0904's `cast_theeder_packet::TheederPacket`) sits in `render-kernels`, below both.
- **`engine-ui` does not link `engine-core`,** so projecting engine state into its builders is a layer of its own. `engine-screens` is that layer for the shop-family screens (`shop_overlay_frame`), the battle HUD and its chrome (`battle_screens`) and the pause menu's sub-screens (`pause_screens`): both play hosts call the same entries and keep only input assembly, stage scale and upload.
- **Battle splits four ways.** The action state machine and the arithmetic kernels it calls are in `engine-battle-vm` ([README](../../crates/engine-battle-vm/README.md) has the split line), and the slot-B cast module bodies it pages in are in [`engine-cast`](../../crates/engine-cast/README.md). The `World`-free kernels (monster AI script, catalogs, encounters, level-up, per-frame passes) are in `engine-battle`. The battle state and its own steps are in [`engine-battle-loop`](../../crates/engine-battle-loop/README.md); the steps that reach the rest of `World` (round loop, command flow, cast band, monster turn picker) are in `engine-core`.
- **Minigames split the same way.** Rules engines are in `engine-minigames` / `engine-fishing` ([README](../../crates/engine-minigames/README.md)); `World` glue and scene assembly stay in `engine-core`. The two 3D surfaces that load through a `read_prot` closure rather than a `Scene` (the Baka Fighter duel, the Muscle Dome arena) are in [`engine-minigame-scenes`](../../crates/engine-minigame-scenes/README.md).
- **Sequenced music** is `crates/seq` (parser) plus the `engine-audio` `Sequencer`; the `.dpk` / `.MAP` / `.PCH` family decodes through `legaia_container_formats::sound_pack`.

## Hosts

Three interactive hosts run one engine. None of them carries a second implementation of the game: each hands the engine a PSX pad word, ticks it, and draws what it reports.

```mermaid
flowchart LR
    subgraph hosts ["hosts"]
        PW["play-window<br/>(native, wgpu + cpal)"]
        PP["play page<br/>(WASM, WebGL + WebAudio)"]
        MP["minigames page<br/>(WASM)"]
        HL["headless: play, replay,<br/>parity oracles, tests"]
    end
    subgraph shared ["shared engine"]
        BS["BootSession<br/>engine-session"]
        SCR["engine-screens"]
        W["World + SceneHost<br/>engine-core, engine-scene-host"]
        MG["minigame rules<br/>engine-minigames"]
        UI["draw kernels<br/>engine-ui"]
    end
    PW --> BS
    PP --> BS
    HL --> BS
    PW --> SCR
    PP --> SCR
    BS --> W
    SCR --> W
    SCR --> UI
    PW --> UI
    PP --> UI
    MP --> MG
    MP --> UI
    W --> MG
```

| Host | Crate | Renders through | Notes |
|---|---|---|---|
| Native window | `engine-shell` (`legaia-engine play-window`) | `engine-render` (wgpu) | With no subcommand, `legaia-engine` runs a launcher that remembers the disc, edits the enhancement options and starts `play-window` on *Play*. |
| Browser play page | `web-play` (`runtime.rs` + `play_*.rs`) | the site's WebGL renderer | Runs the same `SceneHost`; see [The browser host](#the-browser-host). |
| Browser minigames page | `web-minigames` | the site's WebGL / canvas modules | Drives the minigame rules engines directly, outside a scene. |
| Headless | `engine-shell` (`play`, `record` / `replay`, `scenarios`), `parity`, test binaries | none, or an offscreen renderer | Same `BootSession`; this is what the oracles and replays measure. |

A feature wired into one host and not another is a defect class of its own. The [host-drift](../tooling/host-drift.md) gates police it.

### The browser host

`legaia_web_play::runtime::LegaiaRuntime` owns a real [`SceneHost`](../../crates/engine-scene-host/src/scene_host.rs), so the browser executes the same field / event VM, free-movement controller, floor sampler, NPC motion VMs, interaction probe and inline-dialogue runner as the native window. The per-frame contract is small: hand the engine a pad word, tell it the camera azimuth (so the d-pad remaps camera-relative), tick it, draw what it reports. Rendering goes through the site's shared WebGL TMD renderer rather than `engine-render`'s wgpu path.

It reaches field and town scenes (map, player, NPCs, doors, dialogue), live battles (`play_battle*`), the title and opening chain (`boot_title`, `play_cutscene`, `play_fmv`), the pause menu and shops (`play_menu`, `play_shop`), the minigames (`play_minigames`, `play_fishing`) and audio (`play_bgm`, `play_sfx`, `play_xa`). Each screen is drawn from engine state through the shared `engine-ui` builders.

Three responsibilities fall to any host that enters a scene without a door to arrive through - the browser's scene picker is the case that exists:

- **Seating.** A picker entry seats the party where the disc's doors land them. Both hosts' scene selectors call `SceneHost::arm_picker_story_entry` before entering a picked scene (the page's `enter_field`, the native `--scene` entry and `F12` Scenes page): a scene with an [entry beat](#selector-entry-beats) seats on that arrival, every other scene takes the first ranked door arrival its walkability grid accepts (`SceneHost::arm_picker_entry_seat`, which the viewer's live preview calls directly). See [Picker door arrivals](#picker-door-arrivals) for the rule. A scene no door leads into, or whose every arrival is rejected, falls back to the cold seat below.
- **Story state.** A pick has no playthrough behind it, so both hosts' selectors stage it through `World::stage_picker_entry`: a field scene takes the free-roam baseline (`seed_free_roam_story_baseline`: the entry-window BGM pause dropped, the story-twin flags of `FREE_ROAM_TWIN_SEEDS`), and an overworld pick takes the flag half alone (`seed_picker_story_flags`).
  Every pick but the pre-departure ones (`PRE_DEPARTURE_PICKS`: the opening, `town01`, `town0b`) also raises Rim Elm's departure flags `0x147` (the Mist attack) and `0x141` (the village tree revived), which retail carries on every visit past the village.
  They matter on the way back: `map01` `P2[0]` enters `town0c` with no flag test, and `town0c`'s Genesis Tree (`P1[41]`) runs out of the hide box into the plaza only while `0x141` is set, beside the south gate's `0x147` + `0x141` test. Disc pin: [`rim_elm_tree_picker_routes_disc.rs`](../../crates/engine-scene-host/tests/rim_elm_tree_picker_routes_disc.rs).
- **The cold seat.** `enter_field_scene` seeds the player at the retail cold-boot spawn (`FIELD_COLD_SPAWN_XZ`), which is authored for `town01`, the one scene retail cold-boots into. Every other scene expects a door warp to override X/Z. `World::resolve_cold_field_spawn` then resolves a cold entry:
  - the retail seat is kept only when it is standable, inside the scene's **largest** connected walkable component (4-connected flood fill over the 64-unit sub-cell lattice: walk-visible floor, clear of the wall bits), and not a `.MAP` kind-0 teleport tile;
  - otherwise the spawn relocates to a kind-0 door-arrival destination inside that component, or to the component's centroid. A warp arrival still overrides X/Z afterwards.
  - Hosts seating a player by hand should also avoid gate-1 walk-on trigger tiles (`SceneHost::tile_has_walk_on_trigger`): the first tick would fire it and warp the scene away.
  - If an entry-spawned record ends with the player parked inside a wall (a first-visit record's `MoveTo` choreography, e.g. izumi's spring), the helper-context teardown re-seats them at the resolved spawn (`World::step_helper_contexts`).
- **Framing.** Both hosts run the engine's retail follow camera ([`camera_view`](../../crates/engine-world-views/src/camera_view.rs)) and neither culls geometry. A wall or roof between the lens and the player is handled by the camera-occlusion fade, which the browser stages through `play_occlusion_fade`.

### Picker door arrivals

Every retail scene change carries its arrival: the field VM's `0x3F` op names the destination scene, the entry tile and a facing sector. `legaia_engine_scene::scene_arrivals::ArrivalCatalog` walks every scene's MAN for those ops (`man_edit::scene_change_sites`, the enumeration the door randomizer edits) and keys them by destination. The catalog is built once per `SceneHost`, on the first picker entry. Each arrival is classed:

- **Entrance** - an overworld (`map01..03`) entrance into the scene, the town or dungeon gate: a walk-on tile, or an object-bound mouth whose partition-0 record a gate-0 trigger binds (`man_edit::site_record_slots`; `map01` `P0[6]` is the Garmel mouth, [world-map.md](world-map.md#scenes-and-entrances));
- **Walk door** - a field-scene door whose carrying partition-2 record a `.MAP` gate-1 walk-on trigger spawns (`man_edit::site_p2_slots` joined to the source scene's trigger table);
- **Scripted** - any other `0x3F`, a scene change a script or cutscene runs.

`ArrivalCatalog::ranked` orders one scene's arrivals:

1. Class first: entrance, then walk door, then scripted.
2. Then the arrival tile more inbound sites share.
3. Then disc order: source scene in CDNAME order, then the op's offset. Arrivals that share a tile collapse onto the first.

The entry seat is the first ranked arrival that `World::picker_arrival_seat` accepts once the scene's grids are loaded. A seat must be clear of the wall bits, off a kind-0 teleport pad and a gate-1 walk-on trigger, and one the player can walk off. It must also stand in a room: an open region reaching fewer than three map edges, of at least `PICKER_ARRIVAL_MIN_REGION_SUBCELLS`. That rejects the open space around a map, where cutscene hops park the party at tile `(0x7F, 0x7F)`, and sealed pockets. The arrival itself is taken when either rule accepts it:

1. Retail's standing rule, the collision grid's wall bits alone (the wall-bit regions `World::picker_arrival_seat` builds). This seats the arrivals the port's walk-visible floor filter leaves off its authored area, Rim Elm's gate among them.
2. The authored-floor rule the cold seat uses (`field_spawn_is_valid`). This covers the towns whose wall grid leaves the land beyond their gates open to the map edges.

A door tile is often a wall cell (a door is a gap in a wall) or a trigger, so an arrival neither rule takes is rescued within the seat-rescue radius, strictest first: the nearest whole tile whose four sub-cells pass both rules, seated at its centre `(tile << 7) + 0x40` as retail seats; then the nearest sub-cell passing both; then the wall rule alone; then the floor rule alone. The whole-tile tier keeps a rescue off the door frame. `garmel`'s entrance tile `(0x14, 0x09)` is the gate-1 trigger of its arrival beat `P2[10]`, with the exit-to-`map01` row one tile north; a sub-cell of the jamb beside it passes the wall rule, and the whole-tile tier seats the party one tile into the hall instead.

Unlike the cold seat, an arrival need not be in the scene's largest region: a dungeon whose floors are disconnected rooms is entered through a door into one of them. The party faces along the arrival's sector, as through the door itself.

When every arrival is rejected, or nothing lands in the scene, the scene's own scripts name the next seats: a `MOVE_TO` aimed at the player (`A3 F8 xb zb`) or a `4C 51` run-to-tile poke on it (`CC F8 51 xb zb ..`), in disc order (`ArrivalCatalog::own_seats`, class `OwnSeat`). They are tried the same way, but only when retail's cold seat `FIELD_COLD_SPAWN_XZ` does not stand there; where it does (`town0b`, a Rim Elm variant) the cold seat is kept.

`town0e`, the ending's Rim Elm, is the scene this serves: retail enters it only from FMV 8's hand-off, which writes no entry tile, and its epilogue `P2[5]` stands the hero at `(0x20, 0x5A)` with `CC F8 51 20 DA`, the seat a picker visit takes. The cold resolver would relocate it to a corner one tile above the walk-out trigger row of `P2[6]`, whose record selects `2001` and leaves for `map01`. An own seat inherits no home track: it is no door.

Rim Elm (`town01`) is the exception: it is the one scene retail enters without a door, at the New Game seat in Vahn's yard, so a picked Rim Elm keeps the cold seat. The arm stands down when an entry operand is already armed (a door, a card load's saved seat), and while the opening chain or a cutscene timeline owns the entry. `SceneHost::picker_seat` reports the outcome: the arrival used (an own seat included), an override row, or the cold fallback. The browser's page-side relocation (`LegaiaRuntime::seat_player`) runs only on a fallback.

The disc-gated sweep `crates/engine-scene-host/tests/picker_door_arrival_disc.rs` enters every scene the play page lists and holds every seat, whatever chose it, to one test: off the wall bits, not walled in, off every gate-1 trigger and kind-0 pad (`taiku2` and `rugi` seat on their beat's trigger by design; the selectors' [entry beats](#selector-entry-beats) are a separate arm the sweep does not take), still in the scene after the first ticks, and, for a seat away from its arrival's tile, not boxed into a pocket by walls and trigger rows. The last check is the one `garmel`'s former reviewed seat fails: two tiles of walled path north of its exit row. It prints the scenes that fall back to the cold seat.

### Reviewed picker seats

A few scenes defeat the ranked rule, and `PICKER_SEAT_OVERRIDES` (`engine-scene-host`, `scene_entry::entry_seat`) seats them instead. Each row is one scene, a `PickerSeatRule` and a comment saying why the default fails and where the seat comes from:

- `Arrival { from, tile, step }` - a named `0x3F` arrival from the catalog, stepped whole tiles, taken without the enclosure and trigger tests. The party faces the arrival's sector and inherits the home track, as on a ranked arrival. A row whose arrival the disc does not carry falls through to the ranked rule.
- `ManMoveTo { tile }` - a tile the scene's own MAN moves the player to (`A3 F8 xb zb`), for the dream scenes, whose only arrival is the map-centre placeholder `(0x40, 0x40)`.
- `Tile { tile }` - a tile read off the walkability grid, for a scene whose only arrival is the `(0x7F, 0x7F)` hide box and whose own scripts seat the player nowhere usable.

The failures the rows answer come in four shapes. A door that lands behind a closed grille (`conc`) passes the grid's tests, because the grille is a prop body, not a wall bit. An arrival on its own gate-1 trigger is stepped off by the ranked rule, sometimes across a warp or exit row (`geremi`), sometimes skipping the arrival beat the door plays (`rugi`, which the override seats on the door so the first tick fires it). A room whose doorway opens onto the unwalled map edge fails the enclosure test (`koin1b`). And a placeholder arrival is accepted by the grid but lands somewhere unplayable (`urudre2`, `urudre3`). The sweep checks every row seats its scene on a standable tile that is not walled in, at its floor height, and stays there.

### Selector entry beats

The ranked rule steps off every gate-1 trigger and raises no door's flags, so a picked scene never opens on the cutscene a door plays there. For the play hosts' selectors that is the wrong first impression: walking into Garmel, the Rogue's Tower or Noaru through the story entrance opens on a beat. Retail starts a scene's opening beat in one of three ways, and the selector stages each:

| `BeatTrigger` | How retail starts it | How the selector stages it |
|---|---|---|
| `ArrivalTile` | The door's entry tile is a gate-1 trigger; the first post-arrival frame's stale-tile compare spawns its record | Seats the party on the tile, faced along the arrival |
| `EntryScript` | The entry script tests a flag the door's record raised before its `0x3F` and spawns a record with `0x44` | Raises the door's flags; the party takes the default seat |
| `NearArrival` | A gate-1 trigger a step or two past the entry tile, on the party's first steps | Seats the party on that trigger |

The walk-on path is `FUN_801D1EC4` -> `FUN_801D5630` -> `FUN_8003BDE0`, and `FUN_8003BDE0` gates every spawned record on its C1 (any set blocks) and C2 (all must be set) flag lists. The entry-script path is how the Uru Mais dreams and the Bio Castle's last room open. `uru` `P2[33]` raises `0x3F7` and changes scene to `urudre2`, whose entry script tests `0x3F7`, clears it and spawns `P2[9]` (`44 37`), King Nebular naming his daughter. `jouind`'s door raises `0x512`, and `jouine`'s entry script spawns `P2[5]` behind it.

`SceneHost::arm_picker_story_entry` stages a scene listed in `PICKER_ENTRY_BEATS` (`engine-scene-host`, `scene_entry::entry_beats`) by its row (`SceneHost::arm_picker_beat`). It takes the seat the row's trigger names, reported as `PickerSeat::EntryBeat`, and raises the row's flags through `World::seed_picker_beat_flags`. Those flags are the arriving door's hand-off flags (the `0x5x` sets its record makes before the `0x3F`) and the record's C2 flags the staging does not hold.

Only flags that were clear are raised, and the next picker staging clears them again, so a pick never leaks its beat into the next one. Whether the beat plays is still the record's own gate against the live flags: a session past it sees nothing fire, as in retail. Both hosts make the same two calls (`World::stage_picker_entry`, then the arm), and `crates/web-play/tests/scene_select_cutscene_page.rs` holds the page and the window to the same seat, flags and first-tick beat.

The table is generated, not curated. The disc-gated `crates/engine-scene-host/tests/picker_entry_beats_disc.rs` walks every selector scene's ranked arrivals and builds candidates of the three kinds, every `ArrivalTile` candidate before any `EntryScript` candidate and those before any `NearArrival` one. A trigger record that carries a `0x3F` is a door, not a beat. It stages a fresh picker visit on each in turn and takes the first that passes four tests:

- **It engages the player on the first ticks.** The test is `World::script_context_engages_player`: a walk-on trigger installs the modal timeline, an entry-script spawn a helper context that holds the player.
- **It runs its own record.** The running context's body is matched against the partition-2 records.
- **It is a story beat.** It runs at least 20 ticks, and it speaks or runs 300. A silent record shorter than that is a door or lift animation (`kor3`'s lift, `jouinc`'s door).
- **It hands control back in the scene.** The exceptions are the scenes in `PICKER_BEATS_THAT_LEAVE`, the one curated input: cutscene scenes retail never hands the player control in. `urudre2`'s `P2[9]` ends in an unconditional `0x3F` to `map01`, and every arm of `dream`'s return record `P2[5]` ends in a `0x3F` back to the inn its `0x58x` flag names.

An `EntryScript` candidate is only built for a scene the overworld does not enter. A scene with an overworld entrance has its story entrance there, and a beat its entry script plays behind another door's hand-off is a later return: `rikuroa` from `noaru`, `bylon` from `garmel`. The test fails when the committed block and the disc disagree, and `LEGAIA_PICKER_BEATS_WRITE=1` rewrites it. A second test stages every row through the hosts' arm and checks its record engages the player on the first ticks, and `crates/engine-scene-host/tests/scene_selector_cutscenes_disc.rs` follows one scene of each kind (`bubu1`, `bubu2`, `jouine`, `urudre2`, `juui2`) through its whole beat.

The party a beat runs with is the selector's own (Vahn, Noa and Gala, Vahn leading), and that is retail's for every row. No record on the way into a row's scene changes the party: the disc's party ops (`0x3C` add, `0x3D` remove, `4C 0x` leader) sit in a handful of story records. The last of them before these scenes leaves the three together, Vahn first: `uru` `P2[30]` / `P2[32]` / `P2[34]` after each Uru Mais dream and `nilboa` `P2[28]` after the Nivora split. Each op keeps its presence flag in step (`0x10..0x12`).

Retail memory-card saves loaded in `noaru`, `rugi`, `jouind`, `deene` and `conc2` read the same three members, Vahn leading, in the party word at `0x80084594`. A line addressed to Noa (Terra's in `juui2`) speaks to a member of that party, since the field draws only the leader. A row whose own scripts change the lead keeps that change: Noa's Dreams' entry script hands Noa the lead (`4C 01`). The two tests above assert the leader and party list at each beat on both hosts.

Candidates the selector does not stage sit in `PICKER_ENTRY_BEATS_HELD` with a `HeldReason`, and their scenes keep the ranked seat:

- **Blocked by flag `7`.** The MAN loader's always-set flag, which marks developer leftovers: `rayman2`'s `tunnela` door, `rikuroa`'s `rikuroa2` door and the triggers beside it, `izumi`'s near trigger.
- **Leaves the scene.** The beat ends in a scene change that carries the party on: `korout`'s `kor` door, the hand-offs into `taiku2`, `koin1b` and `juui1`.
- **Does not end.** `town01`'s gate record `P2[3]` is the New Game opening, which runs on into name entry; a picked Rim Elm keeps Vahn's yard. `urudre3`'s dream waits on the player.
- **Does not play.** The trigger's record installs nothing, ends at once, or is no story beat from a fresh state (`bylon`, `balden2`, `stone`, `jagaroom`, `ropeway2`, `retockin`'s `jagaroom` door, `rikuroa`'s `noaru` door).

### Pass-through scenes

A scene can be a passage rather than a place: every arrival lands on a gate-1 walk-on trigger whose partition-2 record carries a `0x3F` out of the scene. Retail hands the player no control there. The first post-arrival frame's stale-tile compare (`FUN_801D1EC4` -> `FUN_8003BDE0`) spawns the beat, and the beat ends in the scene change. `SceneHost::picker_pass_through` recognises the shape from the disc, and a picker visit to such a scene seats on the first arrival as the door seats it, unrescued and on its trigger, so the first tick plays the beat.

`taiku2` (Zora's Floating Castle, second form) is the disc's one pass-through. Its only inbound `0x3F` is Sol Tower's door (`korout` `P2[2]`, entry tile `(0x2F, 0x15)`), which is the trigger for `P2[0]`: the castle banner, the throne-room scene with Songi and Zora, then `0x3F` to `MAP03`. The retail `taiku2_field_door_hop` state runs exactly that from the arrival. The scene reuses `taiku`'s map, but its pack replaces every room mesh the beat never frames with a three-vertex stub ([renderer.md](renderer/culling.md#a-cutscene-scenes-stub-meshes)), so the ranked rule's step off the trigger would leave a picked `taiku2` walking floors with no walls.

Pinned by `crates/engine-scene-host/tests/picker_pass_through_disc.rs`: the seat is the arrival, `P2[0]` installs on the first tick, and the paged beat leaves for `MAP03`.

A relocated picker seat is snapped onto its floor after the scene's floor-height ladder is installed, not before: sampled earlier, the grid's tier nibbles read through no ladder and a seat on a raised tier landed at the wrong height, gliding onto the floor over its first frames.

## Fidelity and enhancements

The port draws a hard line between the retail-faithful mode and everything layered on top, so that "faithful" stays a testable claim.

**The retail simulation is the measured ground truth.** In the faithful mode no toggle changes damage, drop rolls, AP costs, encounter rates or story-flag behaviour, and the oracles hold it there: [engine scenarios](#engine-integration-scenarios) hash the resulting save bytes against a blessed baseline, the [VRAM diff harness](#vram-diff-harness) diffs engine uploads against VRAM captured from save states, and the [record / replay](../tooling/determinism-replay.md) format requires the same input file to produce bit-identical state traces twice. Every parity measurement runs against that mode.

**The port is not bound to that mode.** Enhancements land as explicit toggles that leave the faithful mode bit-identical when off, which is why flipping one never touches replays or the oracles. Defaults follow the better experience: where an enhancement is clearly better it ships enabled; a knob that still defaults to retail marks an enhanced side that is maturing, not a policy of restraint.

```mermaid
flowchart LR
    SIM["retail simulation<br/>(damage, RNG, scripts, saves)"] --> FAITH["faithful frame"]
    FAITH --> ENH["enhancement toggles<br/>(lighting, fog, occlusion fade,<br/>camera, precise movement)"]
    ENH --> PLAY["what play hosts show"]
    FAITH --> ORA["parity oracles,<br/>replays, retail-compare"]
```

### One definition of retail-faithful

The knobs below live in three places: the persisted options
(`OptionsState`), the world's toggles (`WorldToggles`) and the native
window's launch flags. Each has one function that sets its share to retail and
one that reads back what is off it:

| Where | Pin | Reading |
|---|---|---|
| persisted options | `OptionsState::pin_retail` | `OptionsState::retail_deviations` |
| world toggles | `WorldToggles::pin_retail` | `WorldToggles::retail_deviations` |
| `play-window` launch | `--retail` (`LaunchFidelity::retail`) | - |

`--retail` turns every enhancement off and applies both pins for the session,
writing nothing back: the options pin, and the world pin through the
session switch set both hosts share
(`legaia_engine_session::session_switches::SessionSwitches::apply`, which the
browser's retail mode calls too). Both hosts also take it live: the page's
No enhancements box and the window's `F12` *No enhancements* row pin or
release the options and re-apply the launch's switch set with `retail`
flipped; the page's tweak boxes and the window's tweak rows re-apply it with
the switch changed. Released, the set gives back what the pin lowered - the launch
switches their launch values, the two port guards no switch carries (the hop
landing guard, the off-axis battle entry) the engine default
(`retail_released_returns_every_switch_it_lowered`). The window logs
`WorldToggles::retail_deviations` once the launch has landed, and under
`--retail` the list is empty. It is what the retail-compare image child
runs under, so a new enhancement that is added to `LaunchFidelity::retail`
is off in the comparison without anyone remembering a `--no-*` flag.

The engine crates read no process environment for a gameplay switch: a
`wasm32` build has none, so a switch read there is one the browser can never
throw. A native session raises its environment switches onto `WorldToggles`
in one place (`legaia_engine_session::native::apply_env_world_toggles`, on
every native session open); the play page has a setter for each player-facing
one (`set_battle_frame_cadence`, `set_arts_saved_list`, `set_smart_monsters`,
`set_world_map_markers`). The frame-cost measurement switches
(`LEGAIA_BATTLE_FRAME_SPAN`, `LEGAIA_BATTLE_POLY_COST`,
`LEGAIA_BATTLE_PARTY_STEP`, `LEGAIA_BATTLE_GPU_COST`,
`LEGAIA_BATTLE_POLY_SOURCE`, `LEGAIA_BATTLE_CD_TIMING`,
`LEGAIA_FIELD_FRAME_COST`, `LEGAIA_FISHING_FRAME_COST`) have no page setter: the page runs each at its
`WorldToggles::new` value. Tier 15
of the [host-drift gate](../tooling/host-drift.md#tier-15---engine-environment-reads)
fails on a new read.

A bare `World` is **not** retail-pinned: `WorldToggles::new` holds every
`World::toggles` knob below at its listed default - the photosensitivity slew,
the entry pulse, the load-hold skip, the immediate pad, the smooth walk and map
display and the default-on tweaks among them - so a host that never plumbs
options is safe by default. A headless comparison against retail calls
`pin_retail`.

### Current knobs and defaults

| Knob | Default | Effect |
|---|---|---|
| `Renderer::set_dynamic_lighting` - enhanced lighting (`I` on both hosts, `--dynamic-lighting` / `--no-dynamic-lighting` force it; "Enhanced lighting" checkbox on the browser play page; persisted `OptionsState::enhanced_lighting`) | **on** in `play-window` + browser play page | A time-of-day mood over the baked shading, point lights at the scene's glowing props, emissive surfaces (the Genesis Tree), lit town windows at dusk and night and additive halos, from the one `legaia_render_kernels::scene_lighting` kernel on both hosts ([renderer](renderer/enhanced-lighting.md)). Off is pixel-identical to the faithful render; replays and `retail-compare` force it off. |
| `Renderer::set_dyn_shadows` (`--no-dyn-shadows` disables for the session, `Y` on both hosts; persisted `OptionsState::light_shadows`) | on | PCF shadow maps for the enhanced-lighting point lights, on both hosts (the page's "Lamp shadows" box). Shadows only: off, the lamps still light the scene. Inert while enhanced lighting is off. |
| `OptionsState::lighting_time_of_day` (`F8` on both hosts; the launcher's Time of day row, the page's time-of-day selector) | `auto` | The mood enhanced lighting lights under: `auto` follows the scene (daylight outdoors, a dim mood for caves and dungeons), `day` / `dusk` / `night` force one. |
| `Renderer::set_occlusion_fade` (`--no-occlusion-fade` disables for the session, `F4` on both hosts; "See-through walls" checkbox on the browser play page; persisted `OptionsState::occlusion_fade`) | **on** in `play-window` + browser play page | Camera-occlusion fade: when a ray-cast visibility gate finds the character **completely** hidden, the draws standing between the lens and the character dissolve to a screen-door dither in a circle around them, above the line of their feet so the ground in front of them never fades - a partially visible character never fades. It stands down while a script record holds the player and its shot ([renderer](renderer/occlusion-fade.md)). Presentation-only; replays force it off. |
| `OptionsState::volumetric_fog` -> `World::toggles.volumetric_fog` (`--no-volumetric-fog` disables, `F9` on both hosts; "Ground fog" checkbox on the browser play page) | **off** on every host while the look matures (the toggle persists) | Volumetric ground fog: a low drifting mist bank over the outdoor areas of the scenes that read as misty or night (never inside a door-reached room), parted by every character walking through it, with wakes that refill; it lies on the drawn ground and spills off its rims, and a battle inherits its field scene's bank as a thin, ankle-high haze ([renderer](renderer/ground-fog.md)). The engine simulates it once per tick; off draws the frame without it. Presentation-only; replays and the retail comparison corpus force it off. |
| `Renderer::set_temporal_aa` (`Insert` on both hosts; "Temporal AA" selector on the browser play page; persisted `OptionsState::temporal_aa`, `--temporal-aa`) | off | Temporal anti-aliasing: the 3D half drawn with a per-frame sub-pixel jitter, optionally at a lower internal size (`temporal_aa_quality`, native window only: the page draws at its canvas size), resolved against a reprojected history; `Dlss` hands the resolve to NVIDIA DLSS on a `dlss` build ([renderer-port](renderer-port.md#temporal-anti-aliasing-and-upscaling-enhancement-not-retail)). Off draws the frame without it, pixel for pixel; `--retail` and `pin_retail` force it off, and PSX mode never runs it. Presentation-only. |
| `Renderer::set_bloom` (`F10` on both hosts; "Bloom" checkbox on the browser play page; persisted `OptionsState::bloom`) | off | The 3D frame's bright pixels - lamp halos, emissive props, lit windows, sunlit sky - bleed a soft glow, stronger under a darker enhanced-lighting mood; the HUD never blooms ([renderer-port](renderer-port.md#bloom-enhancement-not-retail)). Off draws the frame without it, pixel for pixel; `--retail` and `pin_retail` force it off. Presentation-only. |
| `Renderer::set_post_fx` (`--spatial-aa`, `--sharpen`, `--color-grade`; the *Anti-aliasing*, *Sharpening* and *Colour grade* rows of the launcher, `F12` panel and play page; persisted `OptionsState::spatial_aa` / `sharpen` / `color_grade`) | off | Spatial post-processing of the resolved 3D frame: FXAA or SMAA 1x, AMD RCAS sharpening, a colour-grade preset; the HUD is never filtered ([renderer-port](renderer-port.md#spatial-post-processing-enhancement-not-retail)). Off runs no pass; PSX mode and scripted captures draw without anti-aliasing; `--retail` and `pin_retail` force all three off. Presentation-only. |
| `Renderer::set_ssao` - screen-space ambient occlusion and contact shadows (`Home` on both hosts, `--no-ssao` disables for the session; the launcher's Ambient occlusion row, the play page's box; persisted `OptionsState::ssao`) | **on** on both hosts; off on Android; off in the renderer default | Contact shadows over opaque scene geometry from a depth + normal pre-pass, plus a short ray-marched shadow toward enhanced lighting's key light, with shading kept forward ([renderer-port](renderer-port.md#screen-space-ambient-occlusion-enhancement-not-retail)). Character meshes (the player, NPCs, battle bodies) receive none but still occlude the ground. Semi-transparent prims, sprites, effects and the HUD never darken. Replays, `retail-compare` and *No enhancements* force it off. |
| `Renderer::set_display_filter` - display filter (`--display-filter off\|sharp-bilinear\|scanlines\|crt\|lcd`; the launcher's, the `F12` panel's and the play page's Display filter row; persisted `OptionsState::display_filter`) | off | The last pass over the whole presented picture, HUD and text included: sharp-bilinear blocks, scanlines, a CRT (beam, aperture grille, curvature, glow) or an LCD grid, keyed to the display's 240 lines ([renderer-port](renderer-port.md#display-filter-enhancement-not-retail)). Captures, screenshots and the retail-compare readback stay unfiltered; `--retail` and `pin_retail` force it off. |
| `Renderer::set_texture_filter` - texture filtering (`--texture-filter nearest\|bilinear\|xbr`; the launcher's, the `F12` panel's and the play page's Texture filter row; persisted `OptionsState::texture_filter`) | nearest | How the 3D scene's VRAM-textured draws sample their CLUT-indexed pages: retail's nearest texel, a CLUT-resolved bilinear, or a per-fragment xBR that smooths staircase edges ([renderer-port](renderer-port.md#texture-filtering-enhancement-not-retail)). Text, menus and the HUD are never filtered. Nearest is the frame without the feature, pixel for pixel; PSX mode always samples nearest; `--retail`, `pin_retail` and scripted runs pin nearest. |
| Picture preset (`legaia_engine_session::picture_preset`; the launcher's and `F12` panel's Picture row, the play page's selector) | Crisp | One switch over the six picture filters above: Crisp (all off), Smooth (temporal AA, xBR textures, 20% sharpening), Scanlines, CRT (CRT filter and CRT gamma), LCD; any other mix reads Custom. Not a stored option: it reads the filter rows back. |
| `OptionsState::view_aspect` - widescreen (`--aspect 4:3\|16:9\|16:10\|21:9\|window`, `--no-widescreen`; the launcher's, the `F12` panel's and the play page's Aspect row) | **Match window** on both hosts | Horizontal-plus: the 3D view widens about the 4:3 stage and shows more at the sides; the HUD, message windows, menus and shops follow the UI layout below ([renderer-port](renderer-port.md#widescreen-enhancement-not-retail)). The logos, the title and the movies stand in the frame with black beside them. `pin_retail` pins 4:3, and every scripted run (retail-compare, films, captures) draws 4:3 unless `--aspect` names one. Presentation-only: world traces are identical at every aspect. |
| `OptionsState::render_scale` (`--render-scale window\|native\|2x\|3x\|4x`; the Resolution row) | Window | The internal resolution: the window's size, or `240 n` lines at the view's aspect magnified to the window. The player's machine, like the window size: `pin_retail` leaves it; PSX mode always draws its native 240 lines. |
| `OptionsState::pillarbox_cutscenes` (`--pillarbox-cutscenes`; the Pillarbox cutscenes row) | off | While a script owns the field shot, the widened view eases back to 4:3 with black bars and widens again after. |
| `OptionsState::ui_layout` - widescreen UI layout (`--ui-layout original\|wide\|wide-large`; the launcher's, the `F12` panel's and the play page's UI layout row, each with a picture of every preset) | **Wide Large** on both hosts; **Auto** on Android (touch-aware) | Places the battle HUD, the field party readout, the message windows, the pause menu and the shops in the widened frame by a data-driven preset: anchored to its edges and parted into columns (Wide) and an eighth larger where the surface has room, a safe margin in from its edges (Wide Large); `--ui-layout-file` or a pack's `assets/ui_layout.toml` replaces the rules ([renderer-port](renderer-port.md#ui-layout-presets)). Every preset is the original at 4:3; `pin_retail` and scripted runs pin Original. |
| `World::locomotion.precise_movement` (`R` on both hosts; "Free-angle movement" checkbox on the browser play page; persisted `OptionsState::precise_movement`, file key `free_angle_movement`) | **on** in `play-window` + browser play page; off in the `World` default | Free-angle locomotion instead of retail's 4/8-way quantisation ([field-locomotion](field-locomotion/engine-port.md#movement-compass-and-precise-movement)). `--retail`, the page's No enhancements box and `pin_retail` force the retail decode; headless sessions, oracles, walk films, the ladder and `retail-compare` keep the `World` default. |
| `OptionsState::cast_speed_controls` (`Cross` / `Triangle` during a cast; the *Cast speed controls* row and page checkbox) | **on** in `play-window` + browser play page; off in a bare session | Doubles a module cast's speed or skips to its hit and, once the result has been read, to the next turn, on the same sim ticks ([cast-module](cast-module.md#cast-speed-controls)). Off under `pin_retail`, in a multiplayer room and in every scripted, headless and scoring run. |
| `World::toggles.action_movement` (`--action-movement`, the launcher's Action movement row; same-named box on the browser play page; remembered on both) | off (off under `pin_retail`) | The platformer field controller in place of the walk and its settle: momentum, sprint, Square to jump and double jump, R2 to dash, gravity onto floor levels ([field-locomotion](field-locomotion.md#action-movement-enhancement)). Every pad lock still holds. Not retail. |
| `World::locomotion.leading_edge_wall_probes` (`--no-edge-collision` disables) | **on** in `play-window` + browser play page | Retail's three-probe leading-edge wall footprint (`FUN_801cfe4c`'s `DAT_801f2214` table): the player rests ~47 units off a wall plane ([field-locomotion](field-locomotion.md#collision---fun_801cfe4c)). Off = the single candidate-centre test the locomotion oracles and BFS nav drivers run on, which is why the `World` field itself still defaults off; off also lets a player through gates retail holds with walls alone ([the shut station lift](field-locomotion/collision.md#a-wall-that-is-the-only-gate)). |
| `World::toggles.hop_landing_guard` | **on** (off under `pin_retail` / `--retail`) | Refuses a field ledge hop whose landing the walk could not leave in any direction. Retail tests no landing, and a diagonal step-up hop can set the player boxed in a raised pocket for good ([field-locomotion](field-locomotion.md#vertical-settle--ledge-hop---fun_801d1ba0--fun_801d1878)). |
| `World::toggles.slot_quick_collect` | **on** (off under `pin_retail` / `--retail`) | A Cross press while the slot machine counts a win in banks the rest of the tally at once. Retail's payout state reads no pad and holds its caption `0x79` frames ([slot machine](minigame-slot-machine.md#engine-port)). |
| `World::toggles.skip_load_holds` (the Skip loading pauses row; off = `--load-pauses`) | **on** (off under `pin_retail` / `--retail`) | Skips the CD-wait black holds around the pause menu, a shop, a door and a battle: the menu overlay's load and the field's reload behind it, a departing door's chunk, a fight's load behind its intro, a field init behind a door, a battle or a New Game, and the Baka Fighter's next opponent ([save-screen](save-screen.md#outer-dispatcher-fun_801dc6b4), [shop](shop.md), [cutscene](cutscene/credits-hold.md), [the battle load](battle-stage-camera/intro.md#the-battle-load), [Baka Fighter](minigame-baka-fighter.md)). Off runs them as the captures measure them. |
| `World::toggles.immediate_pad` (the Instant controls row; off = `--no-instant-controls`) | **on** (off under `pin_retail` / `--retail`) | The field and the overworld read the pad on the vsync it is pressed. Retail samples it once a frame, at the end of the frame body, and acts on it the frame after, so a press lands two vsyncs late and a tap shorter than a frame can go unread ([field-locomotion](field-locomotion/frame-law.md#when-the-game-sees-a-press)). Off runs that pipeline; on is the better feel, with nothing in the game keyed to the delay. |
| `World::toggles.smooth_walk` (the Smooth motion row, with the three below; `--no-smooth-motion` turns all four off) | **on** (off under `pin_retail` / `--retail`) | The player's walk pays each game frame's step out a vsync at a time, so the figure moves every vsync. Retail commits the whole step once a frame (`16` units every two vsyncs in a town, `10` every three on the overworld); off does the same, and reaches a trigger tile or an encounter crossing with the frame's whole step taken. |
| `World::toggles.smooth_map_display` (the Smooth motion row) | **on** (off under `pin_retail` / `--retail`) | The L1 map display runs every vsync at retail's speeds: the held d-pad pans a tile per five vsyncs a fifth of a tile at a time, the fades take retail's time stepped every vsync, and the pad is read every vsync. Retail draws the survey a frame every five vsyncs and steps everything on that clock ([world-map](world-map.md#the-map-display---prot-0981)); off does the same, bit for bit. |
| `World::toggles.smooth_camera` (the Smooth motion row) | **on** (off under `pin_retail` / `--retail`) | Field and battle camera moves draw every vsync where retail steps them once a game frame (15 to 30 poses a second): a field glide on the line to the pose the next frame stores, the follow ease and other stepped moves a step behind, with the fog sheets riding the drawn camera ([cutscene](cutscene/timeline-model.md#the-smooth-camera-enhancement)); a battle one frame behind with every body and effect node on the same phase, each body's parts turning along the short arc ([battle camera](battle-stage-camera/camera-shake-smooth.md#the-smooth-battle-camera-enhancement)). Presentation-only; off draws the stored pose, bit for bit. |
| `World::toggles.smooth_actors` (the Smooth motion row) | **on** (off under `pin_retail` / `--retail`) | The field's bodies draw every vsync where retail steps them once a game frame: a scripted walker, an NPC's walk leg, a turn, the player's pose and every NPC's clip draw one game frame behind, stepped by the share of the frame already shown, and a follow focus pinned onto the player follows the drawn player ([field-locomotion](field-locomotion.md#smooth-field-actors-enhancement)). A placement, a half turn and a body that already moves every vsync draw live. Presentation-only; off draws the stored bodies, bit for bit. |
| `World::npcs.solid` (`--no-solid-npcs` disables) | **on** in `play-window` + browser play page | Retail's actor-collision probes (`FUN_801cfc40`'s `DAT_801f21b4` table) make field NPCs solid. Placed props are solid either way; this gates the NPC arm only. |
| `World::npcs.animate` (`--no-live-npcs` disables) | **on** in `play-window`, the browser play page and the headless `BootSession` | Publishes the villagers' ambient tail-section-1 wander ([motion-vm](motion-vm.md#from-scratch-port--wiring)); off holds them on their seats. A placement's own `0x4C 0x51` ops are seats, never a patrol ([motion-vm](motion-vm.md#field-npc-walking)). Scripted walks run regardless, and no setting steps a placement's script outside its engaged window. |
| `World::locomotion.run_button_mask` | **retail + one alternate** | Which pad buttons invert the Field Move option. Defaults to retail's `Cross \| R1` (the config word `0x800846DC` = `0x48`, which retail seeds once and never exposes) plus **Square**, the port's historical binding, kept so it does not break under anyone's hands. A host wanting the retail set exactly assigns `FIELD_RUN_BUTTON_MASK_RETAIL`. Which *key* produces each button is the binding table (`legaia-engine config set --binding W=R1`), not this mask. See [field-locomotion](field-locomotion/per-frame-flow.md#base-step-selection-walk--run). |
| `World::toggles.reduce_flashing` (`OptionsState::reduce_flashing`) | **on** | Photosensitivity guard: slew-limits the applied luminance channels of the ambient CLUT-cell palette cyclers ([field-ambient-fx](field-ambient-fx.md#photosensitivity-guard)). Retail's koin3 dance floor strobes bright/black at 15 Hz - far past the 3-flashes-per-second guideline - so the safe presentation is the default; off restores the retail-exact palette steps. Presentation-only: the move-VM simulation is identical either way. |
| `OptionsState::bgm_volume` / `sfx_volume` (`legaia-options.toml` keys; the launcher's Music volume and Sound effects volume rows, the play page's sliders of the same names; no row on retail's options screen) | `8` / `8` = unity | Engine-only music and sound-effect levels, `0..=10` linear with `8` the retail mix and `10` a 1.25x boost. Each SPU voice is tagged at key-on with the bus of whoever keyed it - a sequencer note is BGM, a cue is SFX - and scaled before the dry sum and the reverb send; XA voice and FMV audio ride neither bus. Both play hosts apply it, and at the default the mix is bit-identical to the single-bus one ([audio](audio.md)). |
| `OptionsState::master_volume` (`legaia-options.toml` key; launcher row) | `25` (percent) | Engine-only overall output level, `0..=100` percent of the mixer output, applied to the finished mix (XA included) by `AudioSink::set_master_volume`. Both hosts apply and remember it: the launcher row and `F12` natively, the play page's master slider ([audio](audio.md)). |
| `OptionsState::downmix_mono` (`legaia-options.toml` key; the launcher's and the browser play page's "Mono output") | off | Engine-only full-mono downmix: the finished mix, XA voice and FMV audio included, averaged into both channels. The in-game "Sound: Monaural" row is separate and retail-exact - libsnd's per-voice fold, the CD input left stereo ([audio](audio.md)). Not pinned by `--retail`, like the volume levels. |
| `World::toggles.entry_pulse_enabled` (`--no-entry-pulse` disables, the launcher's Living ground pulse row; same-named box on the browser play page) | on (off under `--retail` / the page's No enhancements) | Scene-entry VDF pulse: a rolling vertex-morph envelope over the packs it is authored for (jou's flesh ground, Rim Elm's shoreline; every other scene keeps retail's still geometry; [field-ambient-fx](field-ambient-fx.md#mechanism-3---strip-cycling-and-vertex-morphs)). Retail-armed morph scenes are unaffected either way. |
| `World::toggles.battle_poly_frame_cost` / `battle_frame_span_law` (`LEGAIA_BATTLE_POLY_COST`, `LEGAIA_BATTLE_FRAME_SPAN`, `0` lowers either, on a native session) | **on** on both hosts | The battle frame's cost off the primitives it links (the census) and each frame's span off retail's `VSync` law, a voice line's frames under the CD stop watch's polls included, so the step agrees with retail's frame by frame. Off prices the action-state table and runs a loaded frame one vsync past its step ([the census](battle-stage-camera/frame-cost-census.md#the-census)). |
| `World::toggles.battle_surface_frame_cost` (`LEGAIA_BATTLE_SURFACE_COST`, `0` lowers it, on a native session) | **on** on both hosts | Each battle frame a command surface stands on is priced once, on the census line plus the surface's packets, so a full party's prompt runs retail's step `3` ([command flow](battle-command-flow.md#the-flow-reads-the-pad-once-a-battle-frame)). Off, a prompt keeps the step the last action pass left. |
| `World::toggles.battle_opening_frame_cost` | **on** on both hosts | The battle opening's passes (the entry sweep and the name hold) are priced as the pacer measures every frame: the passes ahead of the stage load at the frame driver's bare work (step `1`), the rest on the census, so a full party's opening runs retail's step `3` for about thirty passes after the load ([battle-entry sweep](battle-stage-camera/camera-framing.md#the-battle-entry-sweep)). The sweep's first pass runs on the step the intro's completion frame leaves, priced off the intro's style and the battle track it attaches (`World::seat_opening_first_step`). Off, the opening runs on the entry's step `2`. |
| `World::toggles.battle_opening_rand_order` (`LEGAIA_BATTLE_OPENING_RAND_ORDER`, `0` lowers it, on a native session) | **on** on both hosts | A fight's opening deals its `rand()` words to retail's sites: the stage loader's behind the discards of the sweep passes ahead of it, the initiative keys at the round start, a back attack's round on the pass its intro timer expires ([the opening's order](battle-stage-camera/camera-opening.md#the-openings-rand-order)). Off, the loader's words and the keys are dealt at entry. The retail comparison's battle lead-in runs it too. |
| `World::toggles.field_battle_prestage` (`LEGAIA_FIELD_BATTLE_PRESTAGE`, `0` lowers it, on a native session) | **on** on both hosts | The music poller streams the party's battle files in the field on retail's CD clock, and with the load holds kept (`skip_load_holds` off) the staged mode switch and a departing door wait out its read in flight ([cutscene](cutscene/timeline-port.md)). |
| `World::toggles.battle_sideband_turn_passes` (`LEGAIA_BATTLE_SIDEBAND_PASSES`, `0` lowers it, on a native session) | **on** on both hosts | The next turn's side-band stage, which holds the Done band's `0x51` floor, steps on battle passes and lands each `33`-sector slot on the drive's read time ([exit gates](battle-action-exit-gates.md#the-side-band-stage-sets-the-bands-length)). Off, it stands for a fixed count fitted at step `2`. |
| `World::toggles.battle_idle_commit_first_keyframe` (`LEGAIA_BATTLE_IDLE_COMMIT_KEYFRAME`, `0` lowers it, on a native session) | **on** on both hosts | The pass that commits a body's idle draws the idle's keyframe 0, as every other commit's pass draws its clip's ([battle actor rendering](battle-actor-rendering.md#the-commits-clip-tag-ladder)); off, that pass draws the outgoing clip's advanced pose. Retail's frame cadence only. |
| `World::toggles.battle_console_frame_cost` (`LEGAIA_BATTLE_CONSOLE_FRAME_COST`, `0` lowers it, on a native session) | **on** on both hosts | On a console's or Mednafen's battle timing, a census-priced frame runs on the R3000's own clock, each routine at its console cycles ([the console's clock](battle-stage-camera/frame-cost-console.md#the-consoles-clock)). PCSX-Redux's timing never reads it. |
| `World::toggles.battle_console_twin_cost` (`LEGAIA_BATTLE_CONSOLE_TWIN=1`, on a native session) | off on both hosts | On a console's or Mednafen's battle timing, a census frame takes the grounded table's console twin as its whole price in place of the fitted price's rescale ([the console twin](battle-stage-camera/frame-cost-console.md#the-console-twin)). PCSX-Redux's timing never reads it. |
| `World::toggles.battle_summon_opening_census` (`LEGAIA_BATTLE_SUMMON_OPENING_CENSUS`, `0` lowers it, on a native session) | **on** on both hosts | On a console's or Mednafen's battle timing, the summon's opening states `0x33` / `0x34` are priced on the census in place of the band's full-party row, so Nighto's and Swordie's flashes run Mednafen's steps ([a summon's opening on Mednafen](../reference/open-rev-eng-threads.md#a-summons-opening-on-mednafen)). PCSX-Redux's timing never reads it. |
| `World::toggles.battle_gpu_census_bodies` (`LEGAIA_BATTLE_GPU_CENSUS_BODIES`, `0` lowers it, on a native session) | **on** (read only where a battle pass waits on the GPU) | The GPU's wait over the battle bodies is priced on the packets retail's leaves link, at their GTE corners, zero-area faces included ([the census's packets](battle-stage-camera/frame-cost-gpu.md#the-gpu-wait-on-the-censuss-packets)). |
| `World::toggles.battle_walker_census_frame` (`LEGAIA_BATTLE_WALKER_CENSUS_FRAME=1`, on a native session) | off on both hosts | Prices a battle pass's effect walk on the frame its census counted; the grounded pricing always does ([the three strikes](battle-stage-camera/frame-cost-grounded.md#the-three-strikes-against-the-runner)). |
| `World::toggles.battle_burst_spawn_order` (`LEGAIA_BATTLE_BURST_SPAWN_ORDER=0`, on a native session) | on on both hosts | Seats a hit's spark burst ahead of the frame's effect-pool walk, retail's draw order ([the three strikes](battle-stage-camera/frame-cost-grounded.md#the-three-strikes-against-the-runner)). |
| `World::toggles.field_cost_placed_walk` (`LEGAIA_FIELD_COST_PLACED_WALK`, `0` lowers it) | **on** on both hosts | The field frame-cost model counts a placed object only where retail's draw walk reaches it: an actor holds it and its origin clears the near reject ([the placed objects the draw walk reaches](#the-placed-objects-the-draw-walk-reaches)). Off counts the tile cull alone. |
| `World::toggles.field_cost_sprite_vm` / `field_cost_score_notes` (`LEGAIA_FIELD_COST_SPRITE_VM`, `LEGAIA_FIELD_COST_SCORE_NOTES`, `0` lowers either) | **on** on both hosts | Under the derived field frame cost, a sprite part's tick is priced by its waiting path plus each pass of its move-VM run rather than one mean, and a frame takes the score's note-ons in the vblanks it spans ([the derived model](#the-derived-field-frame-cost-model)). |
| `World::toggles.field_cost_prim_outcomes` (`LEGAIA_H_DECO_OUTCOMES`, `0` lowers it) | **on** on both hosts | Under the derived field frame cost, each decoration primitive is priced by the path its leaf takes under the frame's camera rather than its kind's pooled mix ([the derived model](#the-derived-field-frame-cost-model)). |
| `World::toggles.field_cost_placed_outcomes` (`LEGAIA_FIELD_COST_PLACED_OUTCOMES`, `0` lowers it) | **on** on both hosts | Under the derived field frame cost, each placed primitive is priced by the path its leaf takes under the frame's camera, as the decoration's are ([the derived model](#the-derived-field-frame-cost-model)). |
| `World::toggles.field_cost_object_paths` (`LEGAIA_FIELD_COST_OBJECT_PATHS`, `0` lowers it) | **on** on both hosts | Under the derived field frame cost, each posed model object is priced by its draw's path (blend arm, turn calls) rather than the mean over every object ([the derived model](#the-derived-field-frame-cost-model)). |
| `World::toggles.field_cost_ripple` (`LEGAIA_FIELD_COST_RIPPLE`, `0` lowers it) | **on** on both hosts | Under the derived field frame cost, prices the field ripple's band emitter on a frame it draws. |
| `World::toggles.field_cost_clut_fades` / `field_cost_bgm_reattach` (`LEGAIA_FIELD_COST_CLUT_FADES`, `LEGAIA_FIELD_COST_BGM_REATTACH`, `0` lowers either) | **on** on both hosts | The field frame-cost model prices each live `4C 61` CLUT cross-fade's job, and the swap poller's stage-6 re-attach on the frame after a track's install ([one-off work](#one-off-work-a-frames-tick-runs)). |
| `World::toggles.pager_frame_phase` (`LEGAIA_PAGER_FRAME_PHASE`, `0` lowers it) | **on** on both hosts | The dialog pager's calls run on the game frames, as the list-0 actor `FUN_801D84D0` does ([the pager on the game frames](../formats/mes.md#the-pager-on-the-game-frames)). |
| `World::toggles.field_cost_exact_paths` (`LEGAIA_FIELD_COST_EXACT_PATHS`, `0` lowers it) | **on** on both hosts | Under the derived field frame cost, the decoration leaves, the out-of-box cells, the stair-tile floor samples and a record's op burst are priced by the path each takes ([the derived model](#the-derived-field-frame-cost-model)). |
| `World::toggles.field_cost_shatter` / `field_cost_tint_bank` (`LEGAIA_FIELD_COST_SHATTER`, `LEGAIA_FIELD_COST_TINT_BANK`, `0` lowers either) | **on** on both hosts | Under the derived field frame cost, a model with `+0x7A` raised is priced through the shatter renderer, and one with a drawn tint on the depth-cued leaves ([the derived model](#the-derived-field-frame-cost-model)). |
| `World::toggles.derived_frame_cost` (`LEGAIA_DERIVED_FRAME_COST=0` restores the fitted model) | **on** on both hosts (`pin_retail` leaves it) | Prices a field frame from the per-unit cycle table derived off the retail passes' instruction counts ([the derived model](#the-derived-field-frame-cost-model)) instead of the fitted weights. A timing model: both sides measure retail. |
| `World::toggles.battle_derived_frame_cost` (`LEGAIA_BATTLE_DERIVED_FRAME_COST=1`) | **off** on both hosts | Prices a battle frame from the derived table instead of the census lines ([battle stage camera](battle-stage-camera/frame-cost-census.md#the-derived-pricing)); off while it loses films the line holds (Cort's strike, Thunder Blast); each set's mean reads within `.0013` of the line's. |
| `World::toggles.battle_grounded_frame_cost` (`LEGAIA_BATTLE_GROUNDED_FRAME_COST=1`) | **off** on both hosts | Prices a battle frame as one additive table of retail's own routines, each on the path the frame takes through it ([battle stage camera](battle-stage-camera/frame-cost-grounded.md#the-grounded-table)); its work reads the retail interpreter's within a hblank or two and its step agrees with retail's on more passes of every film set, and it stays off while seven of `226` films fall past `.01` ([which](battle-stage-camera/frame-cost-grounded.md#the-three-strikes-against-the-runner)). |
| `World::toggles.field_frame_cost` (`LEGAIA_FIELD_FRAME_COST`, `0` lowers it, on a native session) | **on** on both hosts | Each field frame's step off the frame-cost model's price under retail's pacer law, so a scene retail runs at `3` on cost runs at `3`. Off holds the field floor of `2` ([the field frame-cost model](#the-field-frame-cost-model)). |
| `World::toggles.field_cd_timing` (`LEGAIA_FIELD_CD_TIMING=pcsx-redux` or `F12` Tools on a native session; `set_field_pcsx_cd_timing` on the browser play page) | **console** in play on both hosts; PCSX-Redux in every harness and comparison child | Which machine's CD response time a voiced field frame reads under the frame-span law ([cutscene record pacing](cutscene/record-pacing.md)). Play seats `PLAY_FIELD_CD_TIMING`, a console's, so a voice line runs at a console's pace; the films, parity runs and retail-compare children keep PCSX-Redux's, the recordings' own. |
| `World::toggles.battle_cd_timing` (`LEGAIA_BATTLE_CD_TIMING=pcsx-redux` or `F12` Tools on a native session; `set_battle_pcsx_cd_timing` on the browser play page) | **console** in play on both hosts; PCSX-Redux in every harness and comparison child | Which machine's CD response time a voiced battle frame reads: a summon arm, an item's or Spirit's line, an arts shout ([the CD stop watch](battle-stage-camera/frame-cost-cd.md#the-cd-stop-watch)). Play seats `PLAY_BATTLE_CD_TIMING`, a console's; the films, parity runs and retail-compare children keep PCSX-Redux's (a Mednafen capture's runs `mednafen`). Both hosts take the pair from `legaia_engine_core::world::play_cd_timing` (the native window through `legaia_engine_session::native::play_cd_timing`, which the two variables override). |
| `World::toggles.fishing_frame_cost` (`LEGAIA_FISHING_FRAME_COST`, `0` lowers it, on a native session) | **on** on both hosts | Each fishing-venue frame's step off its per-phase price under retail's pacer law: `3` on the shore and through a reeled wait and the fight, `2` with the line idle, `4` through the close-up. Off holds the venue floor of `2` ([fishing](minigame-fishing.md#the-venues-game-tick)). |
| `World::toggles.battle_sm_frame_cadence` (`LEGAIA_BATTLE_FRAME_CADENCE`, `0` lowers it, on a native session; "Retail battle cadence" checkbox on the browser play page) | **on** on both hosts | The whole battle pass once a battle frame, retail's cadence, instead of once a vsync: the action SM, the cast tick, the anim tick after them, the fades and the effect pool, each by the frame step. Off runs the per-vsync SM ([battle-stage-camera](battle-stage-camera.md)). |
| `World::toggles.heal_numerals` (`--heal-numerals` enables, the launcher's and `F12`'s Heal numbers row; same-named box on the browser play page; remembered on both) | off (always off under `pin_retail` / `--retail`) | A battle restore throws a green number (the damage sheet's digits under a green tint) over its patient: an item's HP / MP / revive arm, the Life and Magic Grail ticks, the Lost Grail's Final Heal, the AI companion's heal and a heal cast. Retail throws none of them - the applier and the healing modules push nothing onto the damage-number ring, filmed on a Healing Berry - so off, only the HP figure rolls up ([battle-hud](battle-hud.md)). Kiss of Death's `1`, the poison tick and the fatal-decision heal are retail's own and throw theirs either way. Presentation only. |
| `World::toggles.arts_saved_list` (`play-window --arts-saved-list` - the launcher's Saved-chain Arts list row - or `LEGAIA_ARTS_SAVED_LIST=1` on a native session; "Saved-chain Arts list" checkbox on the browser play page; remembered on both) | off (off under `pin_retail`) | The command ring's Arts arm opens the port's saved-chain list instead of retail's per-press directional input ([battle-round-loop](battle-round-loop.md)). The entry still opens during the sparring tutorial, whose drill is checked on the entry's own buffer, and when no chain is saved. Not retail. |
| `World::toggles.smarter_monster_targeting` (`--smart-monsters` or `LEGAIA_SMART_MONSTERS=1` in `play-window`, the launcher's Smarter monsters row; same-named box on the browser play page) | off (off under `pin_retail`) | A monster's single-target attack goes to the lowest-HP living party member instead of retail's uniform random pick. The faithful pick is still rolled in full, so the RNG stream is unchanged ([battle-round-loop](battle-round-loop.md)). Not retail. |
| `World::toggles.overworld_marker_overlay` (`LEGAIA_WORLD_MAP_MARKERS=1` on a native session, the `F12` Tools page's Overworld markers row; "Overworld markers" box on the browser play page) | off (off under `pin_retail`) | A post over each place on the overworld: cyan at a portal, green at an NPC, red at an encounter zone ([world-map](world-map.md)). A port debug overlay; the stand-in marker drawn when the leader's mesh is missing is not gated by it. Not retail. |
| `World::toggles.travel_all_maps` (the Unlock all Travel maps cheat: `F12` Cheats page, the play page's Cheats panel) | off (pack-only: `pin_retail` leaves it) | An expansion pack Journal's Travel page lists every map of the active pack, not only the ones the party has entered. A pack feature, so not a fidelity toggle. |
| `World::toggles.shiny_seru` (`--no-shiny-seru` disables, the launcher's Shiny Seru row; "Shiny Seru" box on the browser play page) | **on** (off under `pin_retail`) | A rare capturable enemy spawns shiny (+35% stats, its Seru +35% damage), the patcher's `--shiny-seru` rule. Off skips the roll and the battle-entry `rand()` it takes, which retail never makes ([gameplay tweaks](gameplay-tweaks.md#shiny-seru)). Not retail. |
| `World::toggles.flee_exp` (`--flee-exp`, the launcher's Run-away EXP row; "Run-away EXP" box on the browser play page) | off (off under `pin_retail`) | A successful escape banks 5% of the fled formation's EXP into every member, the patcher's `--flee-exp` ([gameplay tweaks](gameplay-tweaks.md#run-away-exp)). Not retail. |
| `World::toggles.exp_rate_permille` (`--exp-rate MULT`, the launcher's EXP rate row; "EXP rate" selector on the browser play page) | `1x` (`1x` under `pin_retail`) | Scales each monster's EXP reward with the patcher's `--exp-scale` arithmetic ([gameplay tweaks](gameplay-tweaks.md#exp-rate)). |
| `World::toggles.gold_rate_permille` (`--gold-rate MULT`, the launcher's Gold rate row; "Gold rate" selector on the browser play page) | `1x` (`1x` under `pin_retail`) | Scales each monster's gold reward with the patcher's `--gold-scale` arithmetic ([gameplay tweaks](gameplay-tweaks.md#gold-rate)). |
| `World::toggles.fortress_encounter_fix` (`--no-fortress-encounter-fix` disables, the launcher's Fortress battles fix row; "Fortress battles fix" box on the browser play page) | **on** (off under `pin_retail`) | Jette's Absolute Fortress ignores the Floating Castle's stale "no battles" flag `0x15`, the patcher's `--fortress-encounter-fix`. A save without the flag plays the same either way ([gameplay tweaks](gameplay-tweaks.md#fortress-battles-fix)). |
| `World::toggles.tetsu_spar_fix` (`--no-tetsu-spar-fix` disables, the launcher's Tetsu spar order fix row; same-named box on the browser play page) | **on** (off under `pin_retail`) | In `town01` a field script reads flag `0x20C` as set once the spar (`0x20B`) and the measuring (`0x227`) both are, so a spar fought before the measuring still lets the hunters return ([gameplay-tweaks](gameplay-tweaks.md#tetsu-spar-order-fix)). |
| `World::toggles.enemy_item_cursor_fix` (`--no-enemy-item-cursor-fix` disables, the launcher's Enemy items aim at enemies row; same-named box on the browser play page) | **on** (off under `pin_retail`) | The battle Item window's single-enemy picker (the Point Card, the Lippian Flute) walks the monster row only; off, it is retail's ring, which can step onto the ally the member last targeted ([gameplay-tweaks](gameplay-tweaks.md#enemy-items-aim-at-enemies)). |
| `World::toggles.jewel_fix` (`--jewel-fix`, the launcher's Boss casts respect jewels row; same-named box on the browser play page) | off (off under `pin_retail`) | The boss cinematic casts roll the respecting wrapper, so jewels and guards apply, the patcher's `--jewel-fix` ([gameplay tweaks](gameplay-tweaks.md#boss-casts-respect-jewels)). Not retail. |
| `World::toggles.hp_readout_guard` (`--no-hp-readout-guard` disables, the launcher's Battle freeze guard row; same-named box on the browser play page) | **on** (off under `pin_retail`) | Re-seeds a party HP readout left off live HP with nothing pending, so the state-`0x51` park cannot hold ([gameplay tweaks](gameplay-tweaks.md#battle-freeze-guard)). An identity while retail's readout invariant holds. |
| `World::toggles.stone_scale_fix` (`--no-stone-scale-fix` disables, the launcher's Stoned foes keep their size row; same-named box on the browser play page) | **on** (off under `pin_retail`) | Iota's exit stands a Stoned monster back at unity render scale, where retail's restore stores no scale and leaves it at the sliver arm 9 shrank it to ([gameplay tweaks](gameplay-tweaks.md#stoned-foes-keep-their-size)). Changes nothing on a cast with no Stoned monster. |
| `World::toggles.bio_castle_approach` (`--no-bio-castle-approach` disables, the launcher's Bio Castle from any side row; same-named box on the browser play page) | **on** (off under `pin_retail`) | On `map01` after Rim Elm fuses into the castle, a press into the castle's painted body from any side crosses its door, where retail opens the door tile `(95, 23)` from the west only. The cue engages the door's own `P2[37]` portal and leaves the collision grid alone ([world map](world-map.md#the-bio-castle-door)). |
| `World::toggles.bonus_drop` (`--equipment-drops`, the launcher's Bonus equipment drops row; same-named box on the browser play page) | off (off under `pin_retail`) | A 5% roll after each won battle grants one random piece of equipment on top of the normal drop, the patcher's `--equipment-drops` ([gameplay tweaks](gameplay-tweaks.md#bonus-equipment-drops)). Not retail. |
| `World::toggles.save_anywhere` (`--save-anywhere`, the launcher's Save anywhere row; same-named box on the browser play page) | off (off under `pin_retail`) | The pause menu's Save row works in every scene, not only where the scene's MAN permits it ([gameplay tweaks](gameplay-tweaks.md#save-anywhere)). Not retail. |
| Battle tuning: `World::toggles.enemy_stat_permille`, `enemy_attack_permille`, `spirit_ap`, `damage_ap`, `seru_catch_pct` (`--enemy-stat-scale`, `--enemy-attack-count`, `--spirit-ap`, `--damage-ap`, `--seru-catch-rate`; the launcher's Battle tuning group; the play page's Battle tuning panel) | retail (`1x`, `1x`, `32`, `100`, each Seru's own), held there by `pin_retail` | Each is one scale at its reader with the patcher's arithmetic for the same flag ([gameplay tweaks](gameplay-tweaks.md#battle-tuning)). |
| `OptionsState::retail_static_window` -> `StaticObjectWindow::retail_windowing` | **on** | Retail's windowed static-object list (`FUN_801D7B50`): a `.MAP` placement the sub-area window sweep owns draws only while the camera's latched region box holds it. On because it is retail, and because the props it leaves out are other rooms' scenery. Off draws every placement for the whole map ([field-locomotion](field-locomotion.md)). |
| `OptionsState::retail_view_window` -> `World::toggles.view_window_crop` | **on**; retail window at retail framing, widened under a distance preset alone, the walk region alone under a re-aimed view | Retail's visible-tile crop: the field ground and decoration cells are drawn only inside the camera's tile window clipped to the walk region ([`field_view_window`](../../crates/engine-scene/src/field_view_window.rs), [encounter.md](../formats/encounter.md#the-scratchpad-window-0x1f8003e8eb)). Retail's window at retail framing (so the corpus's frames are cropped), a widened one under a distance preset alone, the walk region alone under a re-aimed view or `F3` - see [below](#the-visible-tile-crop-follows-the-framing). |
| `Renderer::set_field_ground_drop` (`field_view_window::field_ground_drop`; the play page's `u_ground_drop`) | retail's buckets at retail's vantage under PSX rasterisation, the dropped floor otherwise | Off retail's vantage (the default `Far` preset, the drag / tilt / zoom knobs, `F3`), and under the clean rasteriser at any vantage, a flat field ground cell is depth-tested as the floor eight units lower instead of in retail's ordering-table bucket, so faces buried under it stay hidden ([renderer](renderer/field-ground.md#off-retails-vantage-the-floor-is-depth-tested-a-few-units-lower)). Not a knob; follows the framing and `set_psx_mode`. |
| `Renderer::set_psx_mode` + `set_native_resolution` (`--psx-render` / `LEGAIA_PSX_RENDER=1`; the window's `F12` *PlayStation pixel look* row; "PlayStation pixel look" checkbox on the browser play page) | off | Strict-PS1 rasterisation at the display's own 320x240, magnified nearest-neighbour - see below. |
| `Renderer::set_semi_blend` | **on** | Retail ABE semi-transparency blending. On because it *is* retail. |
| `World::toggles.battle_entry_off_axis` | **on** (off under `pin_retail` / `--retail`) | A fight's far framing orbits from the field camera's azimuth, moved out of the window where the two seat rows overlap on screen; the entry sweep and the name hold keep retail's yaw `0`, which frames the enemy party, and the prompt swings out ([battle-stage-camera](battle-stage-camera/camera-framing.md#idle-orbit-and-resting-yaw)). Framing only. |
| `CameraDistance` (`T`) / debug orbit camera (`F3`) | `Far` / off | Framing only; never feeds the simulation. Both hosts carry both knobs: the default camera on each is the engine's ([`camera_view`](../../crates/engine-world-views/src/camera_view.rs)) - the retail zone-driven follow camera, whose pitch / yaw / `H` come from the scene's MAN section-3 camera-region record through the retail composer and ease ([`camera_zone`](../../crates/engine-field/src/camera_zone.rs), [encounter.md](../formats/encounter.md#man-section-3-the-camera-region-table)) - and `F3` swaps in that host's own wide vantage. |
| Follow-camera user knobs: drag orbit / drag tilt / wheel zoom (`Camera::manual_orbit` / `manual_tilt` / `manual_zoom`) | identity (retail shot) | The player steers the retail follow camera on both hosts ([`camera::follow_knobs`](../../crates/engine-field/src/camera.rs)). **Locked while a scripted shot owns the camera** (a live timeline, or an op-`0x45` shot a helper record or a talk staged: the ending vignettes, `town0c`'s Mei meeting Noa; `World::scripted_shot_holds_camera`): gestures drop and the view reads all four knobs, preset included, at identity, so the shot is framed as authored. Field-only: the overworld walk camera ignores them. Orbit feeds the movement compass. Double-click resets all three. A direct scene entry runs `Camera::reset_for_scene_entry` on both hosts. |
| Solo Tetsu spar (`World::sparring_fight_pending`) | **on**, not a knob | The sparring tutorial seats Vahn alone even over a fuller field party, which comes back on the return to the field. Retail has no such override - the story's party is Vahn alone there - so with the retail party it is an identity ([battle](battle.md#the-sparring-tutorial-prompt-machine-overlay-967)). |
| Arts list kept a set (`DisplayedSkillList::dedup`) | **on**, not a knob | An arts book whose art is already listed inserts nothing, and a save that lists an art twice loads with the repeat dropped. Retail's book arm has no membership check, so a second copy lists the art twice ([inventory](inventory.md)). |
| Mystic Shield rumble behind the Battles vibration row (`World::roll_block`) | **on**, not a knob | Retail's Mystic Shield arm writes its controller jolt without the vibration test every other battle rumble makes (`0x801ECAC8..0x801ECAF8`), so it shakes the pad with the row set Off. The port keeps the test, so Off stays off. Haptics only. |
| WebXR [VR mode](vr-mode.md) | off | Stereo presentation on the site's WebGL pages, not the wgpu path. |
| [Run rules](run-rules.md) (the New Game rules screen: difficulty, New Game+, ironman, randomizer, Boss Rush) | retail rules, screen **on** (off under `--retail`) | Run-wide twists chosen per run and carried in its saves; each folds in at its reader as an identity under the default rules, so a run with none is bit-identical and writes no `LGXF` block. |
| `World::poll_minigame_escape` (Start inside a minigame) | **on**, not a knob | Leaves any of the five mode-24 minigames (Baka Fighter from its player select on: on the attract card Start begins the game). Retail quits each through its own overlay's SM - a different control in a different overlay per game, and only some of those arms are ported - so this is the one exit every game shares ([below](#every-minigame-must-be-leavable)). Each game's own `exit_*` runs, so the cash-out / leg report / point bank match a deliberate exit. |
| The play page's quality step-down ([`play-quality-ladder.js`](browser-host.md#the-quality-step-down-play-quality-ladderjs); `?autoquality=0` unarms it) | armed, provisional | Session-only: on a sustained missed cadence, turns enhancements off and scales the 3D canvas; never writes an option, exempt under retail and PSX rasterisation. Browser only. |

Two directions are worth having straight, because they are not uniform:

- **Shading defaults to retail.** The game's textured and colour mesh paths have no runtime light source: the TMD's baked colour word goes through the GTE depth cue (`DPCS`) and is applied as `texel * colour / 128`. The exception is the light-source rows (TMD group flags `0x10..=0x17`), which the field dispatcher sends to its `NCCS` / `NCCT` handlers and which shade through the GTE light ([shading](shading.md)). The engine's pipelines draw exactly that. Enhanced lighting is layered *over* it and is an exact identity when disabled - the interactive hosts turn it on, every parity capture turns it off. See [`dyn_light.rs`](../../crates/engine-render/src/dyn_light.rs) and [renderer](renderer.md).
- **Rasterisation defaults to clean.** `psx_mode` is off, so the default image is sharper than a PlayStation's: drawn at the window's resolution, with no sub-pixel vertex snap and no 15-bit ordered dither. Here faithfulness is the mode you opt into: PSX mode draws the whole frame on the native 240 lines - 320x240 at 4:3, widened to the view's ratio in widescreen (426x240 at 16:9) ([native target](renderer-port.md#the-native-target)) - and its 4:3 frame is what the retail-compare image channel scores. Affine texture mapping is not gated - it is unconditional, and it is the faithful behaviour.

### Patcher features and the engine

The disc patcher's fixes and gameplay options graduate into engine switches, so the port offers them without a patched disc. The carried ones are one `GameplayTweaks` value in the session switch set both hosts apply (the rows above from `shiny_seru` to the battle tuning sliders). Every patcher feature is classified on [gameplay tweaks](gameplay-tweaks.md#classification): retail defects the port avoids by construction (the approach park, the Conkram freeze, the charm victory freeze, the arts banner width), switches carried or still open, and the disc-content randomizers and mods, which stay with the patcher because the engine plays their output as data.

### The visible-tile crop follows the framing

Retail never draws a field scene's whole map: the render library walks only the cells the camera's visible tile window reaches, and each region record sizes that window for retail's own frustum. The window does two jobs. It bounds the ground to what the frame shows, and it leaves out what retail's camera was never meant to see: scenery between the lens and the player past the window's near edge, and the placed objects of another walk region.

The policy (`field_view_window::crop_framing`) has three arms:

- **Retail framing** (the `Retail` preset with the knobs at identity, or a scripted shot): retail's window, as retail crops it. Every `retail-compare` capture is in this arm.
- **A distance preset alone** (`Far` / `Farther`, knobs at identity): the camera keeps retail's angles from further back, so the frame covers retail's ground scaled about the focus. The crop walks the window grown by the preset's scale plus one tile (`engine-scene::field_view_window::widened_window`), and the actor cull tests the same grown window. The far edge then reaches past the frame and no black edge opens, while the near edge still keeps out what hangs at the lens.
- **A re-aimed view** (drag, tilt, wheel zoom, `F3`): the window says nothing about what the frame covers, so it is lifted (`field_view_window::REGION_ONLY_WINDOW`) and the latched walk region alone bounds the crop.

The middle arm is the default view, and lifting the crop there drew what retail's window exists to leave out. In `rikuroa`'s cave (Mt. Rikuroa, the stretch Noa walks alone) a stalactite of terrain cell `(65, 104)`, fifteen rows toward the lens from the first rockfall's tile, filled the frame while that rockfall's record held the player, and the mountain's sky shell, the placed object anchored at `(68, 77)` in the outdoor region, showed as a grey sheet across the cave path. A retail film of the same walk shows neither.

The second cave, entered through the cliff opening at tile `(117, 80)`, showed the same failure larger: the eye pulled back past the mountain's cliff backdrop panel (placed object at `(13376, 12608)`, outside the cave's walk region `[86, 104, 126, 125]`), and the frame was a wall of cliff texture with the player behind it. Retail's actor cull drops that panel while the cave's box is latched, and so does the widened crop. Both cases are pinned by `engine-session/tests/rikuroa_cave_far_crop_disc.rs`.

The walk region holds in every arm because retail tests it apart from the window: the decoration pass checks each cell against the latched box (`0x1F800384..87`) before the window (`FUN_801F7088`, `0x801F74DC..0x801F7540`), the pass prologue clamps the ground emitter's window to the box, and the actor cull `FUN_801D79E8` drops an actor outside it. A `.MAP` grid keeps a scene's sub-areas side by side, so a free view that drew the map whole showed rooms retail never draws from where the player stands: in `uru` the three coloured ring-tunnel sub-areas (regions `3`, `4` and `7`) ringed the village's region `9`. Pinned by `engine-session/tests/uru_free_view_region_crop_disc.rs`.

The placed-object near reject follows the vantage the same way (`field_view_window::retail_vantage`, which also counts a scripted shot and a battle frame as retail's): it drops a whole placed object by its origin's depth, and under a swung, tilted or zoomed follow camera that origin can sit behind the lens while a ground slab fills the view ([renderer.md](renderer/culling.md#the-placed-object-near-reject)). The per-primitive near reject and the GPU span limit stay armed off the retail vantage.

### A scripted shot keeps the follow knobs out

The distance preset, the orbit, the tilt and the wheel zoom shape the follow camera only. A shot a script stages (op `0x45`) is a framing the record authored, so the knobs stand down while any script that holds the player has one staged (`World::scripted_shot_holds_camera`): a timeline, a spawned helper record, or an ordinary talk on the inline dialogue runner. The talk case is `suimon`'s Water Gate Controller, whose key-use shots (`H` 744 and 872) took the `Far` preset's depth as follow frames and pulled back past the scene's edge; a retail capture of the beat frames the gate towers edge to edge. Pinned by `engine-shell/tests/water_gate_issues.rs`.

The knobs come back with the follow camera, and the follow camera comes back when the record lets the player go, whether or not it handed the shot back. Retail's ease never asks whether a shot is staged, so a talk or door that ends on its own shot leaves it standing until the player walks, then eases off it. The port does the same: `Camera::release_unheld_shot` drops its focus latch when the record lets go, since a latch that outlives the record freezes the follow camera on the shot for the rest of the scene ([script-vm.md](script-vm/opcodes-actor-ctrl.md#0x45-camera-arm-widths)).

The distance preset comes back gradually. Released at full reach on the first free frame, a `Far` preset jumped the frame by its own scaling the moment a talk ended (about 1100 units of eye travel in one frame after `koin4`'s P1[1]). `Camera::knob_blend` holds the preset at identity while a shot is held and brings it back one step per pass the follow ease runs, on the ease's own shift law, so the pull-back rides the same ease that walks the camera off the shot. The orbit, the tilt and the wheel zoom are direct manipulation and are not blended. At the retail preset the blend scales identity, so the faithful frame is unchanged (`engine-session/tests/shot_hand_back_knob_ease_disc.rs`).

The follow camera also keeps up through a touch or a walk-on record the walk itself sets off. Retail's field tick reads the player's lock once, before the walk, for the follow ease, so the frame the player brushes a door or steps onto a stand-and-press tile is eased like any other; the port latches the lock at its walk gate for the same reason ([encounter.md](../formats/encounter.md#from-the-block-to-the-live-camera-compose-ease-snap)).

The pause menu freezes the field camera too. Retail swaps the field overlay out for the menu's, so the follow ease, the edge clamp `FUN_801DAA50` and the anchor store `FUN_801DBE9C` do not run until it closes, and `Camera::tick_globals` writes nothing in `SceneMode::Menu`. Letting the non-zone writeback run there pinned the focus on the raw player for the wipe, which drops the edge clamp: at `suimon`'s seat the field jumped about 770 units sideways into the void past the map's edge (`web-play/tests/water_gate_menu_wipe.rs`).

### The crop and the cull hold under a scripted shot

The crop and the field actor cull both read the cull view the follow camera publishes (focus, region box, visible tile window; `engine-field::camera::event_routing`). Retail's cull `FUN_801D79E8` runs every frame against the scratchpad globals whatever wrote them, so the view is published while the zone follow camera composes and while a script owns the shot. The one gap is a free-roam frame before the follow camera's first compose, whose focus is not yet the one retail's globals would hold. The region box in the view is the world's latch (scratchpad `0x1F800384..87`, written at every re-centre), which a beat's scripted player moves keep current while the follow tick is not running.

Publishing it only while the follow camera was active left any beat that takes the camera first with no crop and no cull for its whole length: `rikuroa`'s summit beat (`P2[48]`) reached on the arrival tick drew scenery from the slopes below the summit around the Genesis Tree and every scripted actor wherever it stood, and a glide staged while a hand-back snap was pending dropped the view mid-beat. `web-play/tests/rikuroa_summit_page.rs` pins the crop over the whole beat.

A shot is cropped by the window its record wrote, so a window written by the entry script after the record was the wrong one: `town01`'s establishing pan hid most of Rim Elm until the entry script's install slice was moved ahead of the arrival record ([cutscene.md](cutscene/opening.md#the-entry-scripts-install-slice-runs-before-an-arrival-record)).

A scripted shot crops even when its focus leaves the latched box. The follow camera lifts the crop there, because a port-side seat can leave its focus where retail's box would not be; a shot has no such seat, and retail's cell passes and cull test the box it stands on. The New Game opening opens on that case: `opdeene` `P2[18]` aims its first shot at focus tile `(84, 95)`, past the box `(33, 0)..(73, 67)` its player moves latched, and the record's window reaches no cell the box holds.
Retail draws only the crawl until the `+0x2B8` shot re-aims at the player (a per-vsync film from `title_attract` through New Game, and the box, window and focus of a state saved in the shot). Lifted, the crop drew pack mesh `37`'s panels from the map's far side as the opening fade lifted. Pinned by `engine-session/tests/opdeene_first_shot_crop_disc.rs`.

A seat no door wrote latches the region box at its tile: `World::debug_seat_player` (the page's debug seat, `LEGAIA_SEAT`), `World::seat_player_at_tile_rescued` (`LEGAIA_START_TILE`) and `World::seat_player_at_tile` (the drivers' and tests' mid-scene seat). Only a door arrival, `World::seat_player_on_arrival_tile`, keeps the box its destination's entry latched. A seat that kept the entry's box left the focus outside it, which lifts the crop, so a reproduction through either drew the whole map.

`CameraDistance::Far` is the interactive `play-window` default (1.35x retail's eye-back distance); `CameraDistance::Retail` is the pinned retail framing and the type's own `Default`. The wheel zoom and drag tilt pivot the pose about the **character's body** (`camera_frame::FOLLOW_PIVOT_LIFT` above the feet), not about retail's floor-level focus - which sits a tier under the feet in `town01` and would walk the character out of frame. The tilt clamp is widened to include the scene's own pitch, and both knobs at identity return the retail pose bit for bit.

### Every minigame must be leavable

A mode the player can enter has to be one the player can leave, on every host, or reaching it is a softlock. `SceneHost::drain_minigame_warp` states that invariant for its failure arms ("a script that armed a warp must never be left in a mode with no exit"), and it holds for the successful ones too.

Retail does not have one exit to port. Each of the five minigames quits through its own overlay's state machine: the slot cabinet's exit menu row, the duel's decided-match confirm, the arena's give-up arm. Some of those arms are ported - the cabinet's Triangle / Select cash-out picker and its quit row, and the duel cabinet's PAY OUT choice after a decided match, both end the visit through the return warp on both hosts - but each is a different control in a different state, and not every game's own exit is ported.

`World::poll_minigame_escape` is therefore an engine affordance rather than a port. Start leaves whichever minigame is live, through that game's own `exit_*` (so the cash-out / leg report / point bank match a deliberate exit), except on the Baka Fighter attract card, which reads Start as its own begin edge. It closes the mode-24 round trip (`World::minigame_return_warp`) when the entry came through a door warp. It lives in `World::tick`, so both hosts inherit it. Pinned by `engine-shell/tests/casino_floor_softlock.rs`, which enters each of the five the way the door warp does and asserts a pad press gets back out.

## Runtime architecture

Data and control flow at runtime. Edge labels on the `World` -> VM arrows name the host trait `engine-core` implements over `World` to drive that VM.

```mermaid
graph LR
    BIN["legaia-engine"]

    subgraph session ["engine-session"]
        BS["BootSession"]
        BGM["AudioDirector"]
    end

    SH["SceneHost<br/>engine-scene-host"]
    subgraph core ["engine-core"]
        W["World"]
    end

    MD["ModeSeat (the mode word)<br/>engine-mode"]
    SR["SceneResources<br/>engine-scene"]

    subgraph vm ["engine-vm"]
        AVM["Window-widget VM, 13 ops"]
        FVM["Field VM, 43 ops"]
        MVM["Move VM, 71+61 ops"]
        EVM["Effect VM"]
    end

    MotVM["Motion VMs<br/>engine-motion-vm"]
    BSM["Battle action SM<br/>engine-battle-vm"]

    subgraph ren ["engine-render"]
        REN["Renderer (wgpu + PSX VRAM)"]
    end

    subgraph au ["engine-audio"]
        SEQ["SsAPI Sequencer"]
        SPU["SPU Mixer"]
    end

    BIN --> BS
    BS --> MD
    BS --> BGM
    BS --> SH
    MD -->|"mode, sub-id to SceneMode"| W
    SH --> W
    SH --> SR
    W -->|Host| AVM
    W -->|FieldHost| FVM
    W -->|MoveHost| MVM
    W --> MotVM
    W -->|EffectHost| EVM
    W -->|BattleActionHost| BSM
    SR -->|"per-frame upload"| REN
    BGM -->|sequences| SEQ
    SEQ -->|samples| SPU
```

`World` (`crates/engine-core/src/world.rs`) owns the actor table, battle context, effect pool, field-VM context + bytecode + PC, per-actor move-VM bytecode buffers and RNG state; `engine-core` implements each VM's host trait over it. The field VM's `FieldHost` declares no method of its own: it is the umbrella over fourteen supertraits, one per concern (`engine-vm/src/field/host/`). `World::tick` runs the effect pool, then per-actor move-VM ticks for active actors with bytecode loaded, then the mode-specific top-level VM: the battle-action state machine in `Battle`, a field-VM step in `Field` / `Cutscene`.

Under `SceneMode::Menu` the effect pool and the move-VM pass are skipped as well: retail's CARD mode runs no master frame driver, so nothing on the actor lists advances while the pause menu owns the frame (`legaia_engine_mode::mode::runs_master_frame_driver`).

### How `World` is laid out

`World` keeps the VM contexts, the actor table and the scene-flow latches as direct fields. Everything else is one plain-data sub-struct per subsystem, reached as `world.<group>.<field>` (`world.party.money`, `world.battle.command`):

| Group | Holds |
|---|---|
| `party` | Roster, active party and leader, money, the item bag (retail's 256-slot array and its active window), ability masks, tactical arts, level-up tracking, save extensions, name entry. |
| `battle` | Per-seat stat arrays, command and submenu sessions, flow and round state, tutorial, intro transition, buffs, hit and effect queues, end-of-battle latches. |
| `encounters`, `seru`, `casting` | Encounter session and scripted arms; capture log, registry and shiny rolls; the summon / cast-module / move-FX scene graph. |
| `terrain`, `locomotion`, `props`, `npcs` | Walkability, zones and floor heights; player movement gates and deltas; prop colliders and walk-touch; NPC positions, routes, motions and dialog bindings. |
| `field_vm`, `dialog`, `cutscene` | Per-record script channels and helper contexts; the dialog panel and inline runner; narration, timeline, caption overlays, the FMV hand-off. |
| `world_map`, `carriers` | The overworld controller and entity state machines; field-scene carriers. |
| `minigames`, `shops`, `menu`, `board` | Minigame sessions and wallet; shop and prize-exchange sessions; pause-menu tables and warp requests; the op-`0x49` tile board. |
| `camera`, `presentation`, `ambient` | Camera snapshot, ease and register file; fades, tints and cinematic bars; CLUT cyclers, the VDF pulse, VRAM moves. |
| `audio`, `move_vm`, `clock` | BGM and SFX cue slots and battle cue queues; move-VM pools and globals; the frame-step factor, vsync accumulators and tick counters. |
| `tables`, `flags`, `toggles` | Disc-parsed static tables; story and system flag words; engine behaviour toggles. |
| `script_actors`, `fog`, `fog_volume` | Scripted arcs, the NPC height channel and attached lights; the fog-particle pool; the volumetric-fog enhancement. |

An engine that wants a different storage layout implements the per-VM host traits itself; `World` is the default implementation, not a requirement of the VMs.

### The mode seat

`ModeSeat` is the port of retail's outermost dispatch level, the 28-entry mode table at `0x8007078C` indexed by `_DAT_8007B83C`. It is a seat rather than a mirror because the session writes it where retail's code stores that word - field entry through `MAIN INIT`, the pause menu through `CARD INIT` - and each entry returns the INIT column's staging plan before the seat performs the mode's own hand-off store. It also runs the transition edge, whose observable half is the pad-edge swallow. `SceneMode` stays the scene sessions' state and is reconciled with the word once per frame; the lossy direction (five minigames share `OTHER MODE`) is closed by staging the warp sub-id beside it. See [boot](boot.md#the-ports-seat-at-the-mode-table).

### The frame model

One `World::tick` is one retail vsync, and retail runs one sim step per vsync without ever catching up: a slow frame makes a slow game. The hosts render at the display's refresh instead, so the engine owns the rules that turn display frames into ticks, in `engine-field::frame_step` (over the `FrameStepWorld` seat `World` implements, so the rules name no `World`), and every host calls them rather than spelling them out:

| Rule | Kernel | What it pins |
|---|---|---|
| Ticks per display frame | `SimStepper::drain` | Whole 1/60 s ticks with the remainder carried, at most four a frame; a backlog past four is dropped, not carried. |
| Camera around the world tick | `camera_before_world_tick` / `camera_after_world_tick` | The compass azimuth the d-pad remap reads is published before the tick that reads it; op-`0x45` routing, the globals advance and the scene-entry reset (`FUN_80025C24`) follow it. |
| Move-VM strips on screen | `MoveVmGlobals::strip_frame` | The latest tick's `0x2C` strips, held across idle redraws and replaced when the next tick starts. |

The pause menu, the name-entry prompt and a movie consume a frame's ticks without ticking the world; under the pause menu that is retail's own shape, since the CARD mode handler runs no master frame driver. Under a shop both hosts skip the whole tick tail as well - the field overlay is swapped out in retail - and keep only the menu session and the SFX scheduler step, as retail's mode-`0x17` handler does; see [host-drift](../tooling/host-drift/decisions-frame-loop.md#the-frame-loop-rules-are-engine-side).

Retail's adaptive frame step (`DAT_1F800393`) is a different quantity: the number of vsyncs per *game* tick. Retail measures it - `FUN_80016B6C` steps by the longest of its last sixteen frame times over the floor `DAT_8007B9D8`, which the field init stores as `2` for a field scene and a world map alike. A world map, whose walked frames cost more than two fields, runs at `3` on cost alone, and the engine prices its frames as it prices a field's ([below](#a-kingdom-overworlds-frame)).

A field scene costs what it draws, and about a quarter of the library's field states run at `3` on cost alone (`son`, `stone`, `kor3`, `uru2`, `concnow`, `jou`, `teien`, `bubu2`, `koin1`). The engine has no frame time to measure, so it prices each field frame off engine state ([the field frame-cost model](#the-field-frame-cost-model)) and runs the ported law on that price. A harness standing the engine on a capture hands it the capture's step, or its whole frame-time ring ([walk film](../tooling/walk-film.md#the-game-frames-phase)).

The step changes how often the per-actor passes run, never how many vsyncs a second of play contains, so it does not enter the host frame loop. Three minigame screens install a floor of their own: the Muscle Dome hub runs at its `2` ([Muscle Dome](minigame-muscle-dome.md#screen-envelopes)) and the dance hall at its `3` ([dance](minigame-dance.md)) in the port, and the fishing pond runs the resolver's law over its `2` on a per-phase price of each frame, `3` on the shore and through a reeled wait and the fight, `2` with the line idle ([fishing](minigame-fishing.md#the-venues-game-tick)); a roll made once a game tick comes as often as retail's.
The Baka Fighter cabinet's floor is `1`, and its step is the law over each frame's price: a duel frame's work holds `1`, and the announcer's lines, whose CD polls take two thirds of PCSX-Redux's CPU, take the round's intro and the duel's opening to `3` and the KO to `4` ([Baka Fighter](minigame-baka-fighter.md#frame-pacing)). The polls follow the battle's CD timing knob.

### The field frame-cost model

`World::field_frame_features` ([`field_frame_cost`](../../crates/engine-core/src/world/field_frame_cost.rs)) counts what the frame's render passes walk, through the ported retail gates and the cull view the follow camera publishes:

| Count | Gate |
|---|---|
| Decoration primitives | the decoration pass `FUN_801F7088`'s per-cell gate (`ViewCells::decoration_visible`) over the scene's terrain draws |
| Ground cells | the ground emitter `FUN_801F6D48`'s window over the `.MAP` grid's walk-visible (`0x1000`) cells |
| Placed-object primitives | the placed objects retail's draw walk reaches ([below](#the-placed-objects-the-draw-walk-reaches)): an actor holds it, the actor cull `FUN_801D79E8` passes it at its base, and its origin clears the walk's near reject |
| Placement NPCs | the same cull at each NPC's position |
| Decoration loop cells | the cells the decoration pass's loop visits over its pre-clamp span (`ViewCells::span`), each a gate test whether it draws or not |
| Fog records, fog half-sheets, ambient parts | the live counts of the fog pool and the ambient move-VM parts, and the half-sheets the last fog walk emitted past its screen cull (`FUN_8003F86C`) |
| Cycler uploads and texels | the mode-3 parts whose gate `+0x9C` already reads past `1`, so the arm runs `FUN_80019D50` on the frame's tick, with the non-zero and zero texels of each part's capture |

Two models price these counts: the derived per-unit table, the default ([below](#the-derived-field-frame-cost-model)), and the fitted `field_frame_cost`, which `LEGAIA_DERIVED_FRAME_COST=0` restores.
`field_frame_cost` prices the frame as `33` hblanks plus about `0.091` a decoration primitive, `0.054` a decoration loop cell, `0.158` a ground cell, `0.118` a placed-object primitive, `24.8` an NPC, `0.2` a fog record, `0.006` a fog half-sheet and `1.39` an ambient part, plus each CLUT-cell cycler that uploads on the frame's tick at the recolour's measured cost (below), in integer arithmetic so every host prices alike.
Every other weight is fitted, starting from the frame profile ([`autorun_field_frame_profile.lua`](../../scripts/pcsx-redux/autorun_field_frame_profile.lua), inclusive cycles per routine). Over `son`, `retock`, `kor3`, `stone`, `bubu2`, `jou`, `doman`, `korb2` and `town01` the decoration pass `FUN_801F7088` less its ground emitter spends `0.10` hblanks a primitive and `0.069` a loop cell (within `20` hblanks on every state), the actor draw pass `FUN_8001D140` about `23` an NPC and `0.125` a placed-object primitive, the ground emitter `FUN_801F6D48` about `0.16` a cell, and the fog walk `FUN_8003F3FC` `10..15` hblanks a frame whatever the pool holds.
The weights then climb from there on how many measured frames land on retail's rung of the step law: the frames of the PCSX-Redux walk films (their `frame_cost` and `step` columns) and the sixteen-sample ring of every retail library field state.

The price is not capped. A frame priced past the `0x2D0` rung is a spike: the pacer stores `0x2BC` for it and steps that frame at `4` (`0x8001709C`, `0x800170F8`), as retail runs `concend` on every frame of its film.

[`field-cost-films.py`](../../scripts/ci/field-cost-films.py) scores it ([walk film](../tooling/walk-film.md#the-frame-cost-gates)). Over the fit films the step agrees with retail on `11107` of `11164` measured frames, over the held-out films on `1586` of `1602`, and on `133` of the `139` field states' rings. In play (a film with no anchor) the engine's own step agrees on `29878` of `30131` film vsyncs: `son` runs at `3` as retail does (`613` hblanks, priced `524`), and so does `korb3_field_walk`.
Most of the film misses are `doman_field_card_boot`'s (`88` of `139`). Retail's frames there climb from `447` to `510` hblanks and cross the `0x1FE` rung `240` vsyncs in; the model prices them `493..534`, `14` of it the scene's CLUT-cell cycler uploads, and crosses `133` vsyncs in.
Two Mednafen states read worse, and on one of them the emulators part. `rim_elm_zoom_intro` (the New Game opening's town01 shot) holds `694` hblanks at step `3` on Mednafen; the same shot played forward on PCSX-Redux from `s2_rimelm_town01` (`autorun_story_forward.lua` checkpoints at its eye `-164..1735, 74..116, 31751..32100`) costs `805` to `815` on every frame over `500` vsyncs and steps `4`, which is what the model prices (`794`). The profile parts agree with the counts there: the decoration pass `334` against the law's `308`, the ground emitter `145` against `150`, the draw pass `305` against `349`.
Mednafen reads heavy field frames cheaper than PCSX-Redux in general, `.86..0.90` of it (`vahn_walks_out`'s shot `426` against PCSX-Redux's `471..480`, `ending_vignette_fullscreen` `503`), and light ones level (`mei_house_inside` `171` on both), the CPU split of [battle-stage-camera](battle-stage-camera/frame-cost-console.md#what-a-real-consoles-frame-costs). The fit's films are PCSX-Redux's, so its prices sit on that scale. The two CPUs' rules and where they part are in [emulator timing](../tooling/emulator-timing.md#where-the-two-cpus-part); a field GPU term (`WorldToggles::field_gpu_cost_step`, off by default) takes `max(price, gpu of the table the window drew last)` for a Mednafen- or hardware-scale run.
`vahn_walks_out` priced `579` on the tile cull alone, where PCSX-Redux steps it at `2` (`471..480`): the decoration and ground terms land on the profile (`196` and `85` against the law's `197` and `94`), and the `1895` placed-object primitives the cull passed held `616` the draw walk never reaches. Counted as retail's walk decides them, the shot holds `1279` and prices `506`, at step `2`.

#### The placed objects the draw walk reaches

A placed object past the tile cull costs its primitives only if the actor-list draw walk `FUN_8001ADA4` reaches them. Two things stop it before any primitive is transformed:

- **No actor.** A bound placement whose spawn prologue parked its actor at the off-map hide box (`0x3FC0, 0x3FC0`) or retired it, and a window-owned placement the window list the last re-centre planned (`FUN_801D7B50`) does not hold. The `.MAP` table says where an object can stand; the actor lists say where one does.
- **The near reject.** The walk transforms every actor's origin (`RTPS` at `0x8001AE20`, view-space result into `+0x2C..+0x34`), and the static arm (draw kind `5`, `0x8001B1A8`) skips an object whose depth is under `0xA0` unless `+0x52 & 0x20`; the posed arm (kind `1`, `0x8001AE94`) under `0xA1`. A skipped object costs its origin's transform and nothing else. The screen-box probe `FUN_8001B73C` that follows decides nothing for a placed object, since no window placement carries the flag (`+0x10 & 4`) that acts on its result.

A Mednafen capture of `vahn_walks_out` lists the `town01` actors: the four cliff sections at `(1408..5632, 0, 960)` stand at depths `-9999..-3731` and are dropped, the house at `7305` draws, and four bound props the table places at `(2752..4288, 5568..6080)` have no actor at all; the engine's integer camera (`field_frame_cost::placed_cull_gte`, the matrix `FUN_800172C0` builds from the published camera globals) reproduces each depth exactly.
`WorldToggles::field_cost_placed_walk` (on; `LEGAIA_FIELD_COST_PLACED_WALK=0` counts the tile cull alone) holds it. Over the fitted model's films the step agrees on the same frames, the state rings on `133` of `139` (`vahn_walks_out` joins), the state prices sit closer to their rings (rms `64.9` to `62.8` hblanks), and the engine's own step moves on one of `37500` film vsyncs; no weight moved. What the walk then spends per primitive still varies with the view, since retail rejects primitive by primitive in the GTE.

The scene entry builds the static half (`field_cost_table` in `engine-scene-host`'s field entry: every terrain draw and placed object with its pack mesh's primitive count, each placement slot's spawn mesh size, and the ground bits). The pacer's ring starts every scene empty, and so does a field the world comes back to: the mode transition `FUN_80016230` zeroes all sixteen entries on every mode change (`0x80016234..0x80016274`).

A kingdom overworld (`map01..map03`) has a table of its own ([below](#a-kingdom-overworlds-frame)). Retail's step there follows the same law over a world-map frame's own time: the walked `map01..map03` frames cost `562..719` and run at `3`, `map03`'s heaviest spill past `0x2D0` on about one frame in six, a scripted pan over `map01` (`s2_rimelm_town01`, `416`) runs at `2`, and the Genesis Tree's revival rings (`map01_tree_revival_cutscene`) push every frame past `0x2D0` and run at `4`.

The model prices a field or cutscene frame, and a kingdom overworld's under `WorldToggles::world_map_frame_cost` (on; `LEGAIA_WORLD_MAP_FRAME_COST=0` keeps the overworld at the pin of `3`); a minigame screen or a battle drops its price. `WorldToggles::field_frame_cost` holds it, on by default on both hosts; `LEGAIA_FIELD_FRAME_COST=0` runs the native session on the floor. A timing model, not a fidelity knob, so `pin_retail` leaves it alone.

There is no load frame to model. A PCSX-Redux film across each load reads the cleared ring and then the scene's own cost: `doman_arrival_from_korb2`'s first frames cost `326..360` and run at `2`, `son_arrival_from_doman`'s first costs one long frame (`700` at step `4`) and then son's `605..620`, the excess (`1005` hblanks against `616` on the interpreter) the camera re-centre `FUN_80017EC8` a scripted player move calls from the field VM (`378` hblanks), which the model prices ([below](#one-off-work-a-frames-tick-runs)).
The `700` frames of `s2_rimelm_town01` are not a load's but the town01 opening shot's own: every frame of it runs past the `0x2D0` rung, at step `4` for as long as the film runs. The model prices that shot (`rim_elm_zoom_intro`) at `794`, past the rung, and runs it at `4` (above).

The New Game opening's field scenes do open on long frames, and the step law is not what makes them long. [`autorun_audio_timeline.lua`](../../scripts/pcsx-redux/autorun_audio_timeline.lua) off `s1_newgame_field` logs the game frame counter beside the step byte and the frame-time words `0x8007B6C0` / `0x8007B6C4`: `opstati`'s first frames last `2, 8, 3, 9, 8, 3, 4` vsyncs at steps `3, 3, 4, 3, 4, 4, 3` and measure `633, 1940, 616, 1868, 1853, 615, 624` hblanks, `opurud`'s `9, 7, 2, 9, 7, 2, 4` measure `1925, 1796, 401, 1714, 1706, 418, 398`.

A frame lasts its work when its work outlasts its step. The pacer ends each frame with libetc `VSync(step)` (`jal 0x8005FB84` at `0x800171C0`), which waits for the count its last call returned on plus `step - 1` (`0x8005FC14`) and then for one more vblank past wherever the count stands (`0x8005FC38`), so a frame lasts `max(step, cost / 263 + 1)` vsyncs and credits only its step; every wait it holds runs that much longer on the clock (`opstati`'s first `4A 5A`: `101` vsyncs against `90`).
`FrameClock::open_costed_game_frame` waits that length (`frame_wall_vsyncs`), and the vsyncs past the step credit nothing to the clocks retail steps once a frame: the camera mover (`FrameClock::credited_frames`, which `FUN_801DC0BC`'s port diffs, and which takes the whole step on the vsync that opens the frame, as the mover adds `DAT_1F800393` once a frame), the script-side glide count a `4C CD` waits on, and the dialog pager `FUN_801D84D0`, which runs once a game frame: `opurud`'s title card, typed over the scene's long frames, holds its record `61` vsyncs on retail and `54` in the port (`42` while the pager ran on the extra vsyncs).

What those frames spend is the CLUT-cell recolour. A cycle-stamped profile ([`autorun_field_frame_profile.lua`](../../scripts/pcsx-redux/autorun_field_frame_profile.lua) with a breakpoint on each part tick's `jalr` in `FUN_8002519C`) puts `1150..1316` hblanks of each long frame inside one mode-3 part's `FUN_80019D50`: each scene seats two parts that grey its CLUT rows `(0, 473, 320, 2)` and `(0, 476, 320, 34)` and halt into two that tint the grey rows ([the opening's sepia](field-ambient-fx.md#a-capture-reads-the-rows-another-part-recoloured)).
The model prices a cycler's upload at what the kernel was measured to cost: `1.28` hblanks a call, `0.229` a non-zero texel and `0.037` a zero one, which the kernel copies through (`0x80019DF4`) - `1185` hblanks for the wide strip, `74` for the narrow one, `5` for one of `jou`'s sixteen-texel rows.
The port's long frames land on retail's frames (`opstati`'s game frames 1, 3 and 4, `opurud`'s 1, 2, 4 and 5) but last `6` vsyncs to retail's `7..9`, because the wide strip's capture holds `2276` non-zero texels to retail's `4066`.

Retail's VRAM survives a scene load and the port's does not. A PCSX-Redux breakpoint on `LoadImage` (`FUN_800583C8`) and `MoveImage` from `title_attract` through New Game puts every write to rows `480` and `500..507` in `opdeene`'s field init (mode `2`, the per-TIM uploader `FUN_800198E0`, return `0x800199F8`), and the port's `opdeene` holds those rows as retail's does. `opstati` and `opurud` upload none of them, so retail's capture there reads `opdeene`'s rows, greyed and tinted twice, where the port's scene build starts from an empty VRAM. Row `491` is resident from the title screen (`title_attract` holds it). No `opstati` or `opurud` mesh primitive samples those rows (`legaia-engine clut-trace`), so the leftovers change the recolour's price and nothing drawn.

The same term moves every scene with a cycler. Over the PCSX-Redux walk films with no cost anchor, `casino_ticket_counter` steps as retail does on every frame (`300` of `300`, against `49` without the term), `jou`'s and `kor3`'s prices rise with it toward their measured `642`, and `korb3_field_walk`, over retail without it (`468` against `448`), crosses the `0x1FE` rung on `63` frames where retail does not.

A frame is priced off its own draw. The engine prices it as it opens and re-prices it on the vsync after, once its scripts have run (`World::reprice_field_frame_in_flight`, `WorldToggles::field_cost_own_draw`, on; `LEGAIA_FIELD_COST_OWN_DRAW=0` off), and the new price sets the wait still to run and replaces the frame's ring sample: retail's ring holds the time of the frame whose draw walk `FUN_8001ADA4` runs after its actor ticks, so what a frame's scripts stage, that frame pays for.
`garmel`'s Zeto's-defeat record arms the op-`0x4B` lanes on placement flat `30` (`2637` morph vertices) on the frame retail's work steps from `317` to `435` hblanks, and that frame runs `6` vsyncs to the `5` before it; priced off the frame before, it would run at `5` and every later frame of the line a vsync behind. Re-priced, the line's `545` vsyncs run on retail's grid end to end, and the frame-cost gates hold (unanchored step `30000` of `30188`, rungs and rings unchanged).

A field entered from a priced field opens on the departing scene's step: the field init stores only the floor (`0x801D6990`) and the load's mode-`2` frames run no pacer, so `opstati` opens at `opdeene`'s `3` and `opurud` at `opstati`'s `2`.

### One-off work a frame's tick runs

Four things a field frame's tick runs once cost what no count of the frame's draw sees, and a cycle-stamped PCSX-Redux profile ([`autorun_field_frame_profile.lua`](../../scripts/pcsx-redux/autorun_field_frame_profile.lua)) reads each off the frame it lands on. The model prices them into that frame's re-price (`FieldFrameFeatures::event_cycles`), so they set its length and its ring sample both.

- **A mid-scene camera re-centre.** `FUN_80017EC8` (the player arms of `0x23` and `4C 51`, the kind-`0` warp landing, the leader swap) runs the region latch, a `32 x 32` emit through an empty stub (`39721` cycles every call) and the window sweep `FUN_801D7B50`, whose cell loop walks every cell of the region box.
  The model prices the sweep by the path each cell takes, counted off the disassembly (`46` cycles a cell without the spawn bit, `89` one the init sweep owns, `273` and the spawn call one that spawns, `31` a row; `World::note_field_recentre`, `field_regions::window_sweep_paths`).
  On `son_arrival_from_doman`'s first frame the arrival record's player move re-centres: the profile reads `746045` cycles in the sweep, and the path count prices `746045`. That frame costs `1005` hblanks, past the `0x2D0` rung, so it runs `4` vsyncs and the clamped sample steps the next at `4`, as retail's first two `son` frames run; priced without it, both would run at `3`. 
  The scene-entry install `FUN_80017DD4` runs inside the field init, which no frame pays for.
- **A sound source's close.** `FUN_80026520` calls `VSync(0)` before `SsSeqClose` (`0x8002654C`), and libetc's `VSync` stores the root counter and the vblank count on its return (`0x8005FC9C..0x8005FCB0`): the pacer's `VSync(1)` measures the frame's time from that vblank, and its `VSync(step)` counts the step from it. The frame runs one vsync longer than its step law, and its ring sample leaves out what ran before the wait (`World::note_field_frame_vsync_wait`). Op `0x35`'s swap commit (sub-op `0xA`, the close at `0x801E029C`) is the field VM's; on `kor5` it runs `4` vsyncs at step `3` on a sample of `562`, the field VM's own work `25` hblanks before the wait.
- **The BGM swap's install.** The poller `FUN_800243F0` steps one stage a game frame, and stage 5 (`FUN_8001E54C` at `0x80024788`) copies the stream's VAB header and score byte by byte (`FUN_8001A8B0`, `14` cycles a byte), opens the VAB and the SEQ, on the frame after the walk leaves stage 4, or the second after a commit (`World::tick_bgm_swap`). The host hands the world the stream's price with the start (`chunk_install::install_cycles`): `242266` cycles against the profile's `242339` on `kor5`'s swap, `233250` against `231661` on `garmel`'s. `kor5`'s install frame then costs `745` hblanks as retail's does and steps the next at `4`.
  Stage 6, the frame after, re-attaches the slot (`FUN_80026478`): `34483` cycles for the pass, `22879` of them the re-attach, on the frame after `ropeway` `P2[31]`'s install (`retail-exec frame-cost` on walk-film states at vsyncs `100..102`), which `WorldToggles::field_cost_bgm_reattach` (on) prices. Retail's frame there runs `42` hblanks over its neighbours; the rest is the incoming score's first note-ons in the vblank handler (`SsSeqCalc` under the decoration pass), which a film's score seat, fixed on the state's track, does not play.
  The walk raises the start's word for the host to price (`World::take_bgm_install_price_owed`, which `SceneHost::tick` resolves), so a session with no director (every film, and the browser before its audio comes up) pays it too: `ropeway` `P2[31]`'s install of `2040` runs `554` hblanks on retail against `420` around it, and the port's prices `493` where it priced its neighbours' `372`.
- **A record's op burst.** A record's slice runs op after op to its next wait, and each op past the first costs the runner's loop and the dispatcher's own path (`459` cycles). An op addressed to another actor also walks the script-actor list from its head for the target (`FUN_8003C83C`, `18` cycles an actor passed: the placements in record order, then the bound objects). `kor5` `P2[5]` raises its two models with sixteen such ops on one frame, `16547` cycles over the frame before it on the interpreter, `9952` of them in the walk, and that carries the frame past the `0x2D0` rung, as retail's clamped `700` at step `4` reads (`World::note_record_op`). The film's five cues then ring on retail's vsyncs.

One one-off cost stays a little off, and moves a film's step at a rung:

- **The swap's install near a rung.** `garmel_zeto_appears_rising` installs Zeto's track on the frame retail measures `508` hblanks, under the `0x1FE` rung, so retail falls to step `2` once the state's clamped samples leave the ring. The model prices that frame `520` (the install `108` hblanks of it, against the spike of about `105` over its neighbours), and the sample holds step `3` for sixteen more frames: from there every clip and walk runs a game frame behind retail's. The commit's close before it (op `0x35` sub-op `0xA`, `jal 0x80026520` at `0x801E029C`, whose `VSync(0)` holds that frame a vblank) lands on the same frame on both sides.

### The derived field frame-cost model

`WorldToggles::derived_frame_cost` (on; `LEGAIA_DERIVED_FRAME_COST=0` runs the fitted `field_frame_cost` instead) prices a field frame from the per-unit cycle table `world::field_frame_units` derives off the retail passes' instruction counts ([retail frame cost](../tooling/retail-frame-cost.md#per-unit-costs)), on PCSX-Redux's scale.
It prices the decoration pass's rows, box and out-of-box cells, draws, groups and primitives by leaf kind; the ground emitter's window and walk cells; the placed actors and the models (the player's among them, which the placement counts leave out) with their objects, groups and primitives; the morph stage; the move-VM parts' sprite draws; the fog records and half-sheets; the tick passes; the CLUT-cell cyclers' measured terms; and the interrupts of the vblanks the frame's time spans ([below](#a-frames-interrupts)). The scene's cost table carries each mesh's dispatcher view for it (`MeshCost`: objects, vertices, groups, primitives by `flags >> 1`).
A placed or model primitive is priced at its kind's mix of outcomes over the profiled states. A **decoration** primitive is priced by the path its leaf takes under the frame's camera (`world::field_deco_outcomes`, `WorldToggles::field_cost_prim_outcomes`, on; `LEGAIA_H_DECO_OUTCOMES=0` keeps the mix): each drawn cell's pack mesh is projected through the cull view's GTE matrix times the record's angles, and each primitive is rejected by its winding or the near floor, rejected by the off-screen test, or linked, in its leaf's order.
The cell's colour word picks the leaf bank: a cull radius or `+0x12 & 0x800` the depth-cued leaves, the radius alone their off-screen test (`FUN_801F7088` at `0x801F7898..0x801F78C8`). Each path costs its `prim k<kind> <bank> <outcome>` row (`96` cycles rejected by winding against `331` linked for a `k19` quad). A camera-facing cell keeps the mix.
A **placed** primitive can be priced the same way (`WorldToggles::field_cost_placed_outcomes`, on; `LEGAIA_FIELD_COST_PLACED_OUTCOMES=0` lowers it): the case-5 draw `FUN_8001ADA4` composes the actor's angles through `FUN_80026988` as the decoration pass does, and a cull radius takes the off-screen-tested depth-cued leaves. A posed object is projected at its clip's frame `0` (`DecoGeom::from_tmd_posed`, the bones `field_env::posed_prop_offsets` gives), a bound one at its live turn and move, and a scaled one keeps the mix.
The record's far-corner bit (`+0x12 & 0x800`, colour word `0x10000000`) takes the far-corner sort's path, as a decoration's does, and a moved object's tile cull and near reject read where it stands (the walk reads the actor's own position and view depth `+0x34`). On `bubu2` `P2[2]` at vsync `2500` the four drawn meshes then price `25.2k`, `25.5k`, `27.5k` and `31.9k` cycles against retail's `25221`, `25475`, `27285` and `31943` (`retail-exec actor-draws`; `2.3k..6.1k` under each on the three far-sorted meshes before), and on `nilboa` `P2[11]` at vsync `605` the six rock pieces a script stood behind the camera drop out as retail's walk drops them.
On `town01`'s first full frame (`retail-exec field-units`) the placed meshes link `275` of their `513` kind-`17` quads at `316` cycles each where the pool prices `188`: the pooled actor pass reads `257` hblanks against retail's `289`, the outcomes `280` (`274` with the posed objects pooled).
It stays off because it is not a net gain over the measured sets: `bubu2` `P2[2]` steps `3` with it, as retail does, where the pool ran frames at `2`, and the lag those frames had been taking back sends the record past actor `0x17`'s flag window (`AD 17 08` at `+0x080D`) a loop late, `98` vsyncs at the film's end.
The frame-cost states' rms rises from `42.2` to `42.9` (`kor5_post_436_organic`, whose retail frames sit at the `0x1FE` rung, prices `502` against its first frame's `490` and steps `2` on `27` film frames), and `nilboa` `P2[11]` pairs `36` of its `36` cues within `4` vsyncs (`19` pooled).
`kor5_raise`'s cues go from on time to `16` vsyncs early through the pad, not the step: its frames run `4` vsyncs on both sides (retail's ring clamps them at `0x2BC`), and the outcomes price them `735..1001` where the pool prices `741..786`. Past `789` hblanks a frame's body spans three whole vsyncs, so the pad builder at its end samples a vsync later ([when the game sees a press](field-locomotion/frame-law.md#when-the-game-sees-a-press)) and each of `P2[5]`'s text boxes (`+0x59E`, `+0x64A`, ...) takes its page a frame sooner, `7`, `9` and then `16` vsyncs over the film. The pool's price keeps retail's sample on every box, so retail's bodies there sit between `526` and `789` hblanks, and the outcomes overprice that beat's placed objects; which object's leaves they misjudge is not traced.

Three loops are priced by the path each step takes, counted off the disassembly, not at their profiled means (`WorldToggles::field_cost_exact_paths`, on; `LEGAIA_FIELD_COST_EXACT_PATHS=0` keeps the means). Over the cost states the interpreter resumes, the decoration pass falls from `4.1` to `2.6` hblanks rms of retail's and the tick passes from `9.1` to `6.9`; the films' median price from `16.9` to `15.1`, with every rung and step unchanged.

- **The decoration leaves.** A fate does not fix a leaf's path. A triangle the near floor drops has already written its packet (`0x800454D8..0x80045528`) and costs `156` cycles where a back face costs `72`; the off-screen test `FUN_80044798` costs `58` to `134` by the edges it clears and the corners it reads; the far-corner sort adds its own compare chain.
- **The cells outside the walk box.** The loop tests column low, column high, row low, row high (`0x801F74DC..0x801F7544`), and a dropped cell costs `29`, `42`, `60` or `73` by the test it fails, against a mean of `54`. All `528` of `nivora_cutscene_delilas_intro`'s fail the last.
- **The floor samples on stair tiles.** On a tile with the cell's `0x800` bit the sampler `FUN_80019278` looks its stair record up in the kind-2 table, and `FUN_801D5AE0` walks that table from its head. The player samples once a frame and so does every script actor the height arm does not hold, so a scene with a long table pays for each actor on its stairs: `10550` cycles a sample in `nilboa`, `40136` for three in `rayman` (`18.7` hblanks of its frame).

`nilboa` `P2[85]` shows what they decide. Its frames from vsync `1545` cost retail `270` to `285` hblanks and priced `259` at the means, under the `263` of one vsync, so a press was read a frame late; priced by path they cost `266` to `279` and the box turns on retail's vsyncs.
The mix is what a view that rejects far more than the ten states did overprices. `conc3_ceremony_mist_pillar` (the Conkram ceremony, forty-odd actors) drops `224` of its `240` kind-15 quads; its decoration pass priced `205` hblanks at the mix and `187` per primitive, against retail's `190` (`retail-exec field-units`), and the frame `735` to `716`, under the `0x2D0` rung, so it steps `3` as retail does. On the profiled states the pass moves onto retail's: `son` `342` / `336` against `338`, `stone` `250` / `254` against `257`, `retona` `317` / `304` against `299`, `bubu2` `208` / `202` against `202`, `rim_elm_zoom_intro_pcsx` `278` / `310` against `323`.
What the frame's state decides is counted per frame:
- **The leaf bank of a placed mesh.** A placement with a cull radius raises its colour word's off-screen-test bit, so its primitives take the depth-cued leaves' test and price at that bank's pool (`190..210` cycles a gouraud primitive, against `104..152` on the opaque bank). On `rim_elm_zoom_intro_pcsx` `1992` of the `2022` placed primitives are on it, as retail's actor lists hold them.
- **The morph stage.** A placed object's bind record or an NPC's placement slot that holds armed op-`0x4B` lanes stages every object of its mesh (`FUN_8001C604`, the copy) and blends every record of every armed lane, whatever the weights (`FUN_8005B038`). The engine's counts land on retail's: `1344` blended vertices on the zoom shot, `2055` on `jou`, `120` on `son`.
- **The ground near test.** Each walk cell's `(col, row + 1)` corner goes through the camera the cull view publishes (`placed_cull_gte`) at the live floor ladder's height; one nearer than `SZ 0x40` takes the emitter's short path, and a cell past it with the depth-sorted bit (`0x8000`) the sorted one. `concnow_field_door_hop_settled` drops `257` of `1038` against retail's `256` and sorts `181` (retail `181`); `stone` sorts all `2075`.
- **The models drawn.** Every placement the hosts draw a mesh for counts, at its live anchor or its spawn (`World::field_npc_live_anchor`), so a placement with no talk text and no `npcs.positions` anchor draws too: `teien`'s withered Genesis tree `P1[1]`, whose `4B 07 00` lanes stage `2128` vertices a frame. A model behind the near reject (view depth under `0xA1`), or one whose `+0x10 & 4` is up and whose box lands wholly off screen (`FUN_8001B73C`, `actor_box_on_screen`), is not drawn; one whose clip binds fewer bones than its mesh holds objects (`World::npcs.clip_bones`) draws that many (`MeshCost::cut_to`). A model whose colour word (the channel's `field_74`) has a non-zero mode byte takes the depth-cued bank (`koin1b`'s `0x10808080` pair).
- **The clip arm.** A model whose actor `+0x42` is raised (field-VM `4C C2`; `lhu s2,0x42(s0)` at `0x8001B9E0`) sends every object through `FUN_8001C204` and the TMD renderer `FUN_8002735C` instead of the dispatcher (`0x8001BC34..0x8001BD88`), and the model prices that way: `3129` cycles an object (its own path, the matrix call, the renderer's set-up) and `462` a primitive the renderer walks, with no group or leaf term, plus `236` a primitive of a model the slab keeps.
  The slab decides most of the price. `FUN_8001C204` reads row `+0x42 - 1` of the object-effect table `0x80083FF8` and stores its two bounds at `0x1F800380` / `0x1F800382`; `FUN_80027F00` drops each corner whose effect-space `Y` lies past them (`0x80027F60..0x80028098`), and a primitive left with none never reaches the projection and link (`0x80027C6C..0x80027EFC`). The model asks it of each raised model's anchor (`World::effect_clip_keeps_anchor`): on `rugi` `P2[72]` each flyer links nothing while its anchor is short of the slab and most of its primitives from the frame it crosses in (`214` of Vahn's on the crossing frame, `258` a frame after).
  The figures are fitted on that flight: `retail-exec frame-cost` on states a retail film kept puts the three flyers' renderer at `499526` cycles a frame while all three are short of the slab and `745087` once all are through it. `garmel`'s Zeto, raised while he rises out of the teleport pad and kept (`112..118` of his `145` primitives linked), prices at `104800` against retail's `107301..111747`.
  The renderer reads the word off whichever actor it draws, so a raised player (`CC F8 C2`) prices the same way: raising Vahn's `+0x42` on `rugi_field_card_boot` (`retail-exec frame-cost --poke`) takes retail's actor passes from `150.7` to `274.0` hblanks.
  `rugi` `P2[72]` flies Vahn, Noa and Gala in raised under a CD-XA one-shot's read, whose interrupts take `167` hblanks of every vsync. A PCSX-Redux film of the beat (`juui1_vortex_exit_flash` run on into `rugi`) holds Vahn on clip `7` for `712` vsyncs, his first leg starting `398` in, at step `4` with frames of `8..9` vsyncs while the party is short of the slab and `10..11` once through it; the engine holds the clip `709` vsyncs and starts the leg at `399`, with the read priced per vsync ([`cutscene.md`](cutscene.md)). Priced at one figure for every clip-arm primitive the flight held `734` and started the leg at `457` (`rugi_arrival_player_clip_disc.rs`).
  A second film holds the rule away from rugi: `kor5` `P2[5]` (`kor5_p2_5_pre_raise`, after Gaza's first fight) walks two raised models along `x` into a slab the row turns onto `-x` (`x` from `2368` to `6464`). Retail's renderer links nothing while their anchors stand at `x 2156` (`170211` cycles over their `11` objects; the model `154000`), part of them with the anchors `12` units short (`143` linked) and most once through (`221`); the engine's keep switches as the anchors cross, on the same frame.
  The beat's frames step `4` on both sides: the rest of the actor pass is the scene's five portal rings, draw-kind-`4` parts on the default arm whose build `FUN_80028158` writes one packet a column, four under a texture mode. Retail's draw walk prices each by its packets (`95072..95215` cycles for a textured 32-column ring, `21914..22057` for a plain one), so the model takes `2450` a ring plus `609` a plain packet and `724` a textured one, where the flat sprite-part price would put the five at `15355` against retail's `258139`.
  The same per-actor split found the party heads overpriced: `FUN_8001E890` caps an active-party slot's group count at `10` (`character_pack::PARTY_LIVE_GROUPS`), so the two equipment templates past it are never drawn, and the cost table walks only the live objects (rugi's Vahn `388` primitives, not `432`).
- **The tick passes.** Each class's mean over the cost states' `retail-exec actor-ticks` entries: a script actor through `FUN_8003BC08` (`350` on draw kind `5`, `551` on a model's kind `1`), the player's tick (`5071` standing, `31115` walking), the system actors (the ambient emitter `4245`, the pager `3109` and three small ones `257`, each its own mean; the system script's `FUN_801DA51C` by the ops its frame runs, `1197 + 200` an op `+ 147` an op addressed to another actor, `706` cycles rms over the `121` states that tick it, `472..19687`).
  A move-VM part is priced by its tick arm (mode `0` `1303`, the scroller's `4` `4120`, the emitter's `5` `1023`, a library mesh on draw kind `5` `1437`, a sprite part `1475` and `870` on the default arm, a cycler `2243` beside its upload terms). The render lists walk the same entries (`59` cycles each).
- **Move-VM mesh parts.** A part whose record names a library mesh (`record[+0] >= 0`, outside `0x4000` / `0x4001`) keeps the spawn descriptor's draw kind `5` (`0x8007062C + 0x14`, which `FUN_80020DE0` copies to `+0x56`) on mode `1`, and the walk's case `5` draws it through the placed statics' arm: rugi's model-`45` parts cost `5143` cycles each, the model `3565` a draw beside its group and primitives.
- **Scale-0 static placements.** The animated renderer refuses a zero render scale (`0x8001B9A0`), but the walk's case `5` does not: a static placement (draw kind `5`, which both seaters' spawn descriptors carry at `+0x14`, `field_channels::SEATED_DRAW_KIND`, until op `0x22` hands it a move id) at `+0x72 = 0` takes the box test and dispatches its primitives at scale `0`, skipping the near reject (`0x8001B1B0`). `koin1`'s ten model-162 interaction triggers cost `3172..3879` cycles each that way, and the model prices them as drawn.
- **The player's near reject.** The player's model takes the kind-`1` arm's near reject as every walker's does (`slti v0,v0,0xa1` at `0x8001AE9C`, unless `+0x52 & 0x20`), so a cutscene camera turned past Vahn draws none of him (`FieldFrameFeatures::player_near_rejected`). `garmel_zeto_appears_rising` holds him at view depth `-3943`, his entry `111` cycles on retail's walk, where the model priced his `380` primitives at `28` hblanks a frame; `kor5_post_43a_checkpoint`, `s1_newgame_field`, `nilboa_delilas_family_pose` and `nivora_cutscene_delilas_intro` stand him behind the camera too (`s1_newgame_field` prices `65` against its ring's `64`).
- **The sprite parts' first gate.** The walk passes over an entry whose `+0x10` holds `0x2` or `0x8` before its kind's arm (`andi v0,v0,0xa` at `0x8001AE54`), so such a sprite part costs its list entry and no draw (`sprite_skipped_parts`): `jagaroom`'s twelve kind-`4` parts (`+0x10 = 0x00044882`) cost `61` cycles each on retail's walk.
- **The sprite arm's tail.** A sprite part the first gate lets through has its quad built, then falls into the static arm's model draw (`0x8001B160..0x8001B1DC`), which drops it at the near reject on the view depth the walk measured (under `0xA0`, or `0xA1` on a keyframe-sheet part, unless `+0x52 & 0x20`); a keyframe-sheet part (`+0x5A == 6`) past it hands the quad to the animated renderer once a keyframe entry.
  Per entry on retail's walk (`retail-exec actor-draws`): a quad drawn `3294..3465` cycles (`uru2`, `map03`, `map02`, `field_walled_collision_pin`), built and dropped `705` (`map03_field_door_hop`'s `39` behind the camera), a sheet part dropped `832`, and drawn with eight sheets `9446..9458` (`map01_field_door_hop`) and `11596..11718` (`overworld_into_town_man_load`).
  The model prices each sprite part by which it is (`3300`, `705`, `832` and `1215` a sheet; `WorldToggles::field_cost_sprite_near`, on; `LEGAIA_FIELD_COST_SPRITE_NEAR=0` keeps the one mixed price, `3071`), testing the part's origin through the camera the cull view publishes, as the hosts' draw does (`effect_ribbon::node_near_reject_depth`).
- **A sprite part's tick.** The part tick `FUN_80021DF4` enters the move VM only once its wait has run out (`bgez` at `0x80022B9C`): a waiting sprite part's tick costs `888..891` cycles (`retail-exec actor-ticks` on `map02_field_door_hop`, `garmel` and `map03`), and the dispatch loop `FUN_80023070` costs `120` a pass of its fetch at `0x800230B0` (`retail-exec frame-cost --marks 80023070,800230B0,80024164`, pooled over `uru2`, `jagaroom`, `map03` and `garmel`). The one mean the model prices a sprite part's tick at, `1475`, is `uru2`'s, whose parts run four passes a tick; `chapter2_garmel_pre_zeto`'s thirty-six waiting sparks cost `31968` cycles, which the mean priced `53100`.
  `WorldToggles::field_cost_sprite_vm` (on; `LEGAIA_FIELD_COST_SPRITE_VM=0` keeps the mean) prices the waiting path and each pass instead, a part's passes those of its last run (`AmbientPart::last_vm_ops`), on a tick whose drain runs its wait out. It takes `chapter2_garmel_pre_zeto`'s film price from `385` to `375` (retail `365`) and `doman_arrival_from_korb2`'s from `612` to `603` (retail `604`). Priced alone it costs `doman_field_card_boot` rung frames: its tick falls to retail's (`38.4` hblanks on the first frame) and the price to `484` against retail's `483`, so the frames retail's note bursts carry over the `0x1FE` rung stay under it; with the score's notes priced ([a frame's interrupts](#a-frames-interrupts)) the film reads `139` of `139`.
  The decoration pass is not short there: the frame runner's `801F7088` row holds the ground emitter it calls (`jal 0x801f6d48` at `0x801F79F4`), and less its `67427` cycles the pass runs `261127`, which `field-units` and the model's `119` hblanks agree with.
- **The morph-weight actors.** A `4C D8` actor (tick handler `FUN_8002174C`) restores its group's rest pose and blends its deltas through the GTE blend `FUN_8005B038` on every frame, whatever its weight: `230` cycles an actor, `38` a rest-pose vertex copied (`0x80021794..0x8002180C`) and `61` a delta blended (`retail-exec frame-cost --hist 8002174C` on `jagaroom_field_door_hop`'s six flesh-wall actors: `580` vertices, `58800` cycles against the `59010` the tick pass spends on them). The model counts them off the world's actors (`FieldFrameFeatures::morph_weight_actors`); priced as nothing, they left `jagaroom`'s tick pass `27` hblanks under retail's.
- **The party HUD's panel.** `FUN_801D0D38` runs in the player's tick (`jal 0x801D0D38` at `0x801D1660`), and once its idle countdown runs out it prints a column per party member: the party count `0x80084594` the column loop walks (`0x801D1010..0x801D1174`), each column's name, level and HP / MP pairs. On the interpreter (`retail-exec frame-cost --funcs 801D0D38`) the panel costs `12688` cycles with one member and `33107..38239` with three over the `41` library field states that build it, `2501` cycles, `6565` a column and `330` a digit of the five numbers each column prints, every state within `200` cycles; its suppress and countdown arms cost `214`.
  The hosts hand the world what their own HUD decided each frame (`World::note_field_hud_drawn`, `legaia_engine_screens::field_screens::field_party_hud_note_cost`), and the model prices the panel off the world's party (`FieldFrameFeatures::hud_members` / `hud_digits`, `WorldToggles::field_cost_hud`, on; `LEGAIA_FIELD_COST_HUD=0` off). Unpriced, every state that shows the readout read its tick pass `15.6` hblanks under retail's (`2.8` with it, against `1.8` on the states without one).
- **The field clones.** Field-VM op `4C 14` (`FUN_801D835C`) bursts fading copies of an actor, each a pool actor holding the source's record pointer `src[+0x4C]`, so the draw walk draws the source's body once a clone. `retail-exec actor-draws` on a film state inside `kor5` `P2[3]`'s burst (vsync `1436`, `captures/film-retail/_w75-s4b/kor5_p2_3`) walks five clones of `275` primitives at `57255..63744` cycles each, eleven frames on, and the frame's draw pass climbs from `270` to `425` hblanks; the model priced none of them and held step `2` where retail runs `3`.
  `WorldToggles::field_cost_clones` (on; `LEGAIA_FIELD_COST_CLONES=0` lowers it) prices each live clone (`Actor::clone_of`) as a model draw of its source past the walk's near reject. A clone past its first tick draws through the depth-cued leaves: its fade fraction is its `+0x78` (`FUN_801D820C` adds the rate to it each frame), which the model arm hands the dispatcher as its blend (`lhu a2,0x78(s0)` at `0x8001BC80`), so under `field_cost_tint_bank` its primitives price as a tinted body's. `kor5`'s frames then climb `418` to `614` against retail's `419` to `598` and step to `3` on retail's frame, where the plain price held step `2` a frame longer.
- **A shattering model.** A placement whose `+0x7A` is raised (op `43 07`) leaves the dispatcher: `FUN_8001B964` hands each object to the shatter renderer `FUN_80029888` (`0x8001BD70`), which splits every primitive itself in `FUN_80029DD8`. On a `noaru` `P2[31]` film state (vsync `3900`) Songi's tree body, `10` objects of `686` vertices and `197` primitives, costs `325200` cycles a frame: `4774` an object outside the vertex loop, `50` a vertex, `855` a triangle and `1625` a quad (`retail-exec frame-cost --funcs 80029888,80029DD8 --calls`). Priced as a dispatcher draw it left the frame about `120` hblanks short, and under that scene's voiced line the CD polls stretch the gap to a vsync a frame: `95` vsyncs over the record's `WaitFrames 380` at `+0xB5D`.
  `WorldToggles::field_cost_shatter` (on; `LEGAIA_FIELD_COST_SHATTER=0` lowers it) prices such a model through the shatter renderer (`FieldFrameFeatures::npc_shatter_*`).
- **A tinted model's leaves.** The dispatcher `FUN_80043390` takes the depth-cued handler set whenever its `a2` is non-zero (`beq zero,a2` at `0x80043494`, the table offset `0x50` at `0x800434E4`), and `FUN_8001B964` passes the actor's `+0x78` there: the draw tint's blend op `4C 81` sets, as well as a colour word with a mode byte. On a `bubu2` `P2[2]` film state (vsync `2500`) the party and three bodies hold `+0x78` of `0x200`, `0xBB8` and `0x12C`, every primitive goes through the cued leaves at `198..244` cycles a gouraud primitive, and the actor pass runs `79` hblanks over a price on the opaque leaves; the film's frames sat under the `0x1FE` rung where retail's run step `3`.
  `WorldToggles::field_cost_tint_bank` (on; `LEGAIA_FIELD_COST_TINT_BANK=0` lowers it) prices a model or the player with a drawn tint on the cued leaves. `bubu2` `P2[2]`'s last op goes from `45` vsyncs early to `0`, and the frame-cost states' rms moves from `44.2` to `44.4` hblanks with the rungs unchanged (`bubu2`, `nilboa_delilas_family_after_pose` and `vozz_ozma_hatching_crawl` closer).
  `WorldToggles::field_cost_actor_outcomes` (on; `LEGAIA_FIELD_COST_ACTOR_OUTCOMES=0` lowers it) prices those cued primitives by their leaf outcome on the shape the frame draws (`PosedGeom`): each placement's spawn mesh cut to its clip's bone count, its vertices moved by the op-`0x4B` morph and each object posed at the live clip (the world's clip player), and the player's model at the pose its clip emitted. On the `bubu2` state (vsync `2500`) the player prices `85.0k` cycles against retail's `84.6k` (`retail-exec actor-draws`), the two party heads `80.7k` and `63.5k` against `79.1k` and `63.1k`, and the three morphing bodies `130.5k..131.7k` against `128.8k..131.6k`; their rest shapes priced `14k` under each.
  The term takes an untinted model's primitives too, through the opaque leaves (`a2 = 0`). On `nilboa` `P2[11]`'s state at vsync `430` the three untinted party bodies price within `3%` of their pooled mix, so the pooled figure was not what that frame lacked.
- **A model object's path.** Each object of a drawn model runs the object loop of `FUN_8001B964` (`0x8001BB14..0x8001BDCC`): the frame blender `FUN_8001BE80`, one turn call for each posed angle that is not zero (`0x8001BB8C..0x8001BBE8`, `FUN_800461A4` / `8004629C` / `8004638C`), and the dispatcher. The blender runs its blend arm (`0x8001BF84..0x8001C1D0`, a translation lerp and three `FUN_8001D088` angle lerps) whenever the clip's byte `+1` bit `0` is up, at any sub-frame.
  `retail-exec field-units` names each object's class by the marks it passes (`actor.object[blend+rx+ry+rz]` and so on). Over the ten profiled states and `nilboa` `P2[11]`'s vsync-`430` state every class costs the sum of its terms within `3` cycles: `429` plain, `+400` blended, `+135` / `+125` / `+141` for an x / y / z turn, `+413` for the record's turned object (`+0x9A`).
  The mean over both (`919`) priced that state's forty blended objects (`1228` each) `11k` cycles under. `WorldToggles::field_cost_object_paths` (on; `LEGAIA_FIELD_COST_OBJECT_PATHS=0` lowers it) prices each object of a placement with a clip player, and the player's, by its path at the live pose (`field_frame_units::object_path_cycles`). Alone it moves `bubu2` `P2[2]` from `0` to `+19`.
- **A hidden player.** The animated renderer `FUN_8001B964` returns at its head when `+0x72` is zero (`0x8001B9A0`), ahead of every arm, so a player at render scale `0` costs its list entry only, as a near-rejected one does (`FieldFrameFeatures::player_scale0`). `taiku2_field_door_hop` holds Vahn hidden; priced as drawn, and on the cued leaves under his tint, its frames read `338` hblanks against retail's `310`, and `310` without him. The frame-cost states' rms falls to `42.2`.
  The opening's `town01` holds Vahn at `+0x72 = 0` from vsync `288` to `1359` of the `s2_town01` field-sound film (a watched retail film), and its one cue moves from `1` to `3` vsyncs late: with the closed gate below priced, the frames land on retail's ring, and the cue rings on retail's vsync once the glide `P2[3]` waits on with `4C CD` releases on retail's frame ([cutscene](cutscene.md)).
- **A closed particle gate.** The render pass calls the fog walk `FUN_8003F348` only in game mode `3` with the particle gate `_DAT_8007B854` up (`0x80026EB0`, `0x80026EC4`), so a frame with the gate down walks no record. The count the model reads, `fog.live`, is the walk's survivors' count (`gp+0x990`), which no init clears: the opening's `town01` keeps its gate down for the whole film (`retail-exec frame-cost` on watched `s2_town01` states lists no `FUN_8003F3FC` call), and the model priced the `72` records `map01`'s walk left, `31` hblanks a frame.
  Priced as the walk runs, `town01`'s frames from vsync `1136` to the field's end land within `1..2` hblanks of retail's ring (`30..33` over before); the frame-cost films and states are unchanged.
- **The field ripple.** The overlay's player handler `FUN_801D1344` arms the band emitter `FUN_801D7EA0` while the op-`4C 4A` / `4C 4B` words are up ([world map](world-map.md#fun_801d7ea0---world-map-poly_ft4-batch-emitter-832-bytes)), outside the actor and render passes: `224` bands, `896` linked primitives, `119574` cycles a frame on a `ropeway` `P2[31]` retail state (`retail-exec frame-cost --funcs 801D7EA0` at vsync `60`), where the model priced none of it and the frames from vsync `38` read about `50` hblanks under retail's ring.
  `WorldToggles::field_cost_ripple` (on; `LEGAIA_FIELD_COST_RIPPLE=0` lowers it) prices it, and the frames land within `2..8` hblanks. `ropeway` `P2[31]`'s camera then holds retail's pose on all but `3` of its first `1500` vsyncs.
  Alone it moved `uru` `P2[34]`'s last op from `7` to `12` vsyncs early. There the term is right and uncovered two more: unpriced, the ripple's frames read `257` hblanks to retail's `325`, under the one whole vsync of body the pad sample needs, so the film's first two boxes took their page a frame late (`+2` at `+0x141` and `+0x19E`), and those frames cancelled what the record lost from vsync `414`, where its twelve `4C 61` cross-fades run (below) and the op-`4C 60` emitter's sprite parts climb to `36`. With the fades priced and the pager on the game frames, the ripple takes `uru` `P2[34]` from `-10` to `-7` and `ropeway` `P2[31]` from `-4` to `-3`, and the cutscene films' camera off from `15.5%` to `14.8%` of their vsyncs; no field-sound or frame-cost row moves.
- **A CLUT cross-fade's job.** Each live `4C 61` fade runs its stepper `FUN_801E4794` once a frame on the tick pass, blending the cell's row and uploading it (`LoadImage`, `FUN_800583C8`): `retail-exec frame-cost --funcs 801E4794,800583C8` on `uru` `P2[34]` walk-film states at vsyncs `414`, `430` and `446` (`captures/film-retail/_w77-s2/uru_p2_34`) reads twelve calls at `40908` cycles on each frame its twelve fades (`+0x1F5..+0x2A5`) run, and none at `470`. `WorldToggles::field_cost_clut_fades` (on) prices `3409` cycles a live fade (`CLUT_CROSS_FADE_CALL_CYCLES`).
  The rest of `uru` `P2[34]`'s gap there was the emitter's parts: they build on the default arm's shape `3` (`+0x9E = 0x18`) and cost `13177` cycles each on retail's draw walk (`retail-exec actor-draws` at vsync `446`, all `27` drawn parts alike), `715` a packet past the part's `2450`, where the shape-`0` rings the weights were read off cost `609`. Priced so, the film's frames from vsync `443` step `3` with retail's, and `uru` `P2[30]`'s last op goes from `9` vsyncs early to `3`.
- **The dialogue box.** The pager's actor tick `FUN_801D84D0` draws the reading box on every frame one is up. On the interpreter (`retail-exec frame-cost --funcs 801D84D0,80036888,8002C69C,8002B994`, twenty library states with a box open) the skin emitter `FUN_8002C69C` costs `6304` cycles (`36` packets), the pager's own path `1625..1715` on a page at rest, the row printer `FUN_80036888` `1077` a row and `232` a glyph (fourteen pages at rest, rms `420`), and the page mark `FUN_8002B994` `287..309`: a three-row page is `26000..31000` cycles, twelve to fourteen hblanks.
  A row still typing (`town01_npc16`'s second page under the automatic press, `--poke 80073F00=2`) runs the pager's own path at `3603`, `1957` over a page at rest, and the printer walks the glyphs not yet shown without linking them, `52` cycles each. With no box the pager's tick is its idle call, `971` cycles (`retail-exec actor-ticks` on `jouind_field_card_boot`), where the tick passes' system sum carries its mean over the cost states, `3109`; a frame the box is priced on carries the idle call and the box what it adds over it, and a frame with none keeps the mean.
  Over the 63 cutscene films the retail ring rises a median `7` hblanks on the frames a box is up against the `15` frames before it (`352` boxes), and the box term priced so leaves the boxed frames a median `1` to `2` under the ring.
  The model prices the box off the panel both hosts draw (`FieldFrameFeatures::box_drawn`, its rows, glyphs, typing and mark; `WorldToggles::field_cost_box`, on; `LEGAIA_FIELD_COST_BOX=0` lowers it). On, the frame-cost states' rms falls from `44.2` to `44.0` hblanks with the rungs unchanged (`13512` of `13532` film frames against `13511`, rings `122` of `125`).
  Alone it does not move the boxed field-sound films toward retail: `nivora_intro`, `kor5_raise`, `garmel_songi` and `npc16_talk` read the same with it, `garmel_zeto`'s cue falls from `0` to `9` vsyncs early and `s2_town01`'s from `1` to `5`. It is on with the actor and placed outcomes and the object paths, the four together ([the terms together](#the-field-cost-terms-together)).
  A film's engine run anchors its price on the state's saved ring (`World::anchor_field_frame_cost`), and those states are saved with a box up, so the term is folded into the anchor and lowers every frame after the box closes (`garmel_zeto`'s voiced frames price `16` hblanks lower). Their drift is elsewhere: `nivora_intro`'s retail film runs the frame that stores the side-band request (`2093`) past the `0x2D0` rung (the clamped `700` at step `4`), and the ring then holds step `3` for sixteen frames, nine vsyncs the engine's step-`2` frames do not spend.

#### The field cost terms together

The box term, the actor and placed outcomes and the object paths are on together; any three of them leave a film a clip loop or a step behind (`bubu2` `P2[2]` `+89..+99` without the box or the placed outcomes). Three unit errors under them were the actor pass's, read off retail states with `retail-exec actor-draws` and `field-units`:

- **A ring behind the camera.** The draw-kind-`4` tail runs the default-arm build `FUN_80028158` (`0x8001B158`) and only then its near reject (`0x8001B1A8..0x8001B1DC`), so a ring under the near depth costs its entry and its build: `ropeway` `P2[31]`'s two rings at view depth `-7505` (vsync `3226`, `24` and `36` packets) cost `8005` and `11497` cycles, the builds `788 + 291` a packet, where the drawn price had them at `2450 + 609` a packet. Priced as drawn, that frame read `8` hblanks over retail and crossed `0x2D0` (`field_cost_sprite_near` counts the split).
- **A gated static-mesh part.** The walk's first gate (`andi v0,v0,0xa` at `0x8001AE54`) passes over a kind-`5` move-VM part as it does a sprite part: `kor5` `P2[3]`'s model-`45` part reads `+0x10 = 0x08044882` by vsync `2800` and costs a `61`-cycle entry, where its `128` primitives had been priced. At the film's seat it draws with `+0x74 = 0x40905010`, whose high byte takes the depth-cued leaves (`28954` cycles, the opaque figures `22289`).
- **An arc's columns.** `FUN_80028158`'s vertex loop runs over every column of the ring an arc is cut from (`0x800285E8..0x8002886C`), its packet loop over the arc's packets only (`0x800282E4..0x800282F4`): a drawn plain shape-`0` build costs `2260` a part, `233` a column and `381` a packet, which lands Zeto's one-packet arcs (`17799..24793` cycles) where the packet price had `3059`, and a plain ring where its packets did.

With the three fixed and the loaded frames' own law ([a loaded frame's span](cutscene/record-pacing.md#a-loaded-frames-span)), the cutscene films read `76`, `117`, `19618` (summed `|last|`, widest, camera vsyncs off) against `111`, `152`, `22597` with the terms off, and `garmel_zeto`'s field-sound film lands its cue and music on retail's vsyncs (heard offset `3` to `2`), `inn_stay` `3` to `1`.
Three films' cameras rise, none by more than `16` vsyncs, and one sound row moves:
- `kor5` `P2[3]` (`-3` to `-4`, camera `788` to `800`): the record runs three vsyncs early from the first clone burst (op `0x05A3`), whose clones hold the frame's peak price two frames past retail's; with the terms the second burst's frames open a vsync earlier. The actor pass itself prices `266` hblanks at the seat (retail `266.6`) and `112` at vsync `2800` (retail `113.6`).
- `uru` `P2[30]` and `P2[32]` (camera `+14`, `+16`, past their last op): the final shot sits on the `0x2D0` rung, which retail's frames cross every other frame (`718..725`); the terms price them `709..714`, the default `728..731`. On `uru` `P2[32]`'s state at vsync `1458` the gap is in the tinted bodies' primitive outcomes (`104392` cycles against `91034` on one body), whose clip runs `72` cursor steps behind retail's there.
- `s2_town01`'s cue lands `2` vsyncs off rather than `0`: with the placed outcomes the town's step-`4` frames price `767..786` where the clamped ring reads `700`, and the film's frame grid comes out one vsync early at the cue rather than one late.

#### A frame's interrupts

A vblank lands in a frame's time whole or not at all, so the interrupts a frame pays step with the vblanks its time spans rather than growing a share of one per hblank of work (`field_frame_units::frame_interrupt_x100`, `WorldToggles::field_cost_irq_count`, on; `LEGAIA_FIELD_COST_IRQ_COUNT=0` keeps the share). Each PCSX-Redux walk film's frame time against the interpreter's work for the same frame with no interrupt taken (`retail-exec frame-cost`, the `12,740` frames of the frame-cost set under the `0x2D0` rung) reads `2.2` hblanks inside one vblank (DMA and CD-ROM completions), `13.8` across one and `22.6` across two; the share priced `stone`'s `662` hblanks of work at `697` against the `684` it measures, and every frame between the rungs high by up to `14`.

The vblank's own handler is not a constant either: it runs the score's calc `FUN_80062F98`, and each note a vsync keys adds a call of the note trigger `FUN_80066308` (its voice scan `FUN_80066B00` among it) and the flush's key-on. Over `1805` frames of sixteen field states (`retail-exec frame-cost --interrupts --calls`, `786` note-ons) the calc costs `8068` cycles a vsync and `4935` a note-on, a residual of `1711` cycles a frame (`field_frame_units::SCORE_NOTE_ON_CYCLES`).
The films' mean is `0.17` note-ons a vsync, so the interrupt figures above already hold the vsync's base; a burst they do not: `korout_field_door_hop`'s one frame past the `0x1FE` rung spans a nine-note vblank, which takes a `491`-hblank frame to `535`, and the ring then holds step `3` for sixteen frames.
The interpreter puts that burst at `24` hblanks (the frame's work `482` to `507`); PCSX-Redux's frame measures `44`, and `doman_field_card_boot`'s four- and five-note vblanks `10..22`, so a note-on costs PCSX-Redux about `3.5..4.9` hblanks where the interpreter's count is `2.3`.
Those are the largest bursts, not the rule. Over the `13,428` frame-cost film frames under the `0x2D0` rung, each frame's measured time less the model's price (less its film's median over frames that span no note) rises `0.43` hblanks a note-on over the interpreter's count against the note-ons of the vblanks its time spans (the median ratio over the `774` frames with a burst; `0.45` by least squares), and spreads about `5` hblanks a frame at any count, so a note-on costs a film's frame about `2.7` (`field_frame_units::SCORE_NOTE_ON_FILM_EXCESS_CYCLES`, `925` cycles over the `4935`). Priced at the films' `4.5`, `kor4_field_route_walk`, `map02_field_door_hop` and `retona_field_card_boot` cross rungs retail's frames stay under.

`WorldToggles::field_cost_score_notes` (on; `LEGAIA_FIELD_COST_SCORE_NOTES=0` off) charges a frame the note-ons of each vblank its time spans (`World::note_score_vsync`, `World::charge_score_vblank`), at the interpreter's price and the films' excess.
The play hosts' count comes from no audio device: the session's frame, which both hosts run, steps a sequencer that renders nothing (`engine-session`'s `ScoreShadow`) one vsync a tick over the world's own score record - the op-`0x35` track word (`AudioState::current_bgm`), the swap poller that installs it and the script's pause bit - and hands its note-ons to the world (`World::note_score_vsync`); a session with and without audio counts the same notes on the same ticks (`score_shadow_parity_disc`). The walk film plays the state's own score from its libsnd position ([walk film](../tooling/walk-film.md#the-game-frames-phase)), and its bursts land on retail's vsyncs.
The term prices the bursts where retail's frames take them: on the walk-film ratchet ([walk film](../tooling/walk-film.md#the-game-frames-phase)) it takes `doman_field_card_boot` to `139` of `139` (`118` off) and `korout_field_door_hop` to `142` of `142` (`83`), both crossing `0x1FE` on retail's burst.
On the walk film the frames around a burst stand on the anchor, and with the term on the anchor is the ring's second lowest recent sample rather than its median, since the median already carries bursts the term then prices again ([walk film](../tooling/walk-film.md#the-game-frames-phase)): `kor4_field_route_walk`'s six-note vblank at vsync `167` (retail `503`, under the rung) stays under it and the film reads `97` of `98`, where the median anchor crossed and read `57`. Every film of the ratchet holds or gains.
Play runs unanchored, where `doman_field_card_boot`'s and `map03_field_door_hop`'s base prices once sat high enough for a burst to cross a rung retail's does not; with the sprite parts' ticks priced by their passes both hold every unanchored step (`299` of `299`), and the term is on.

The shadow falls silent when the slot's occupant is stopped - a timed release's expiry, whose arm is the slot stop `FUN_800266E0`'s body, or a sub-op `0xA` commit releasing a held score (`AudioState::bgm_slot_stops`) - until the next start installs: `korb3` `P2[2]`'s release stops its score at vsync `792`, and retail's slot keys nothing until the commit's install at `1130`.

- **The score's volume fade.** The timed release's arm (op `0x35` sub-op `5`, `FUN_800267A8`) hands the libsnd shim `FUN_80062004` a decrescendo of `(level << 15) >> 16` (`107` at the cold-boot level) over `deadline | 1` ticks, and while it runs every vblank's score calc `FUN_80062F98` costs `24551` cycles against `7625` (`retail-exec frame-cost --interrupts --calls` on `korb3` `P2[2]` walk-film states at vsyncs `640`, `700` and `760`, `captures/film-retail/_w77-s2b/korb3_fade`), whatever voices sound.
  Over the cutscene films' fades (`f_flags` `0x21` on the retail side) a frame that spans a vblank of one rises a median `13.5` hblanks a spanned vblank (`dolk` `P2[9]`, `nilboa` `P2[11]`, `korb3` `P2[2]`, `town0e` `P2[6]`, `teien` `P2[1]`), and frames too light to span one (`chitei2` `P2[13]`, `deroa` `P2[9]`) do not rise.
  The fade lasts `vol * (v_time / vol)` vsyncs where `v_time >= vol` (`korb3`'s `121`: `107`; `jouind` `P2[4]`'s `321`: `321`), else `v_time` (`91`, `61`, `33`), as the films read (`field_frame_units::score_fade_vsyncs`). `WorldToggles::field_cost_score_fade` (on; `LEGAIA_FIELD_COST_SCORE_FADE=0` lowers it) charges it with the note-ons (`field_frame_units::SCORE_FADE_X100`). Grade `disassembly` + `capture`.

What falls across `kor4`'s opening frames is not that error. A PCSX-Redux profile of the state's first `30` vsyncs (`autorun_field_frame_profile.lua`, `autorun_field_cd_trace.lua`) holds each pass's own work constant (the frame driver `456.7..458.7` hblanks less interrupts); what falls is interrupt time. The save lands inside a `16`-sector read the music poller's battle pre-stage issued (`FUN_800243F0` at `0x80024C50`, `FUN_80052770`, `FUN_800559EC`, `FUN_8003E800`; `_DAT_8007BA98 = 2`, `gp+0x97C = 16`, `gp+0x968 = 14`).
Each sector's data-ready interrupt runs the response dispatcher `FUN_8005DAB0` into the poller `FUN_8003EF14` for `3771` cycles (`1.76` hblanks), one every `0.4` vsyncs, until the poller's `CdControl(CdlPause)` (`0x8003EFA4`) on vsync `5`: a frame's interrupts fall from `34.2` hblanks to `27.0`, and the frame from `484` to `477`.
The other route-walk states in the field-cost set were saved the same way (one or two of the read's sectors delivered) and their films show the same step down after the third frame (`conc2` `466` to `458`, `kor` `359` to `352`, `korb3` `437` to `431`). A seat of the read's tail would lift three frames by about `7` hblanks and move no rung, so the model does not carry one.
The read cannot be what lifts `kor4`'s ring either: it began less than a vsync before the save, and `conc2`'s ring, saved on the same read, stands on its later level. The ring's newest eight read a median of `483` where the frames after the read settle at `472`, and an anchor `6` to `11` hblanks lower restores `kor4` to `97` with the term on, which is the walk film's anchor under the term.

#### A kingdom overworld's frame

A kingdom overworld runs the field's frame chain ([world map](world-map.md#how-a-world-map-frame-runs)) with PROT 0901's sweep `FUN_801F69D8` in place of the field's decoration pass: the same per-cell gates over the same scratchpad window (`0x1F8003E8..EB`), and at its end the overworld ground emitter `FUN_801F89B8` (`jal` at `0x801F733C`). The scene entry builds the overworld a table too (`FieldCostTable::overworld`): its decoration cells as the field's, no field ground.

- **The sweep's loop** costs the field pass's per unit (`99` cycles a cell of the span and `24` a row, `retail-exec frame-cost --hist 801F69D8`), and a drawn cell `363` cycles of its own path. On `field_walled_collision_pin` the engine's counts land on retail's: `2484` cells visited, `90` drawn.
- **The draws** take PROT 0901's leaf bank (`0x801F7644..0x801F8690`), dearer than the field's: `1115` cycles a draw and `224` a primitive over the six library overworld states, each within `10` hblanks. Every model the actor passes draw on an overworld takes the same bank: the player's `380` primitives cost `109071..110612` cycles there, `244` a primitive past its draw, objects and groups.
- **The ground** walks every cell of the window, an `RTPT` of the cell's two new corners and its screen tests before it links or drops the quad (`0x801F8B28..0x801F8C60`): `292..316` cycles a cell over the same states, priced at their mean `300` (`map01`'s `1584`-cell window `216.1` hblanks, `map03`'s `224.7`).

On the walked states the parts then land within `10` hblanks of retail's per pass, but the actor pass. `map03_field_door_hop`'s smoke is not an excess of parts: retail's draw walk holds `41` of them through the film as the engine's emitter comes to (`20` at the seat, `39` by its fourth second), and they stand near `x 8256` and `z 1500..3600` at `y -354..-678`, behind the camera for the film's first hundred frames: the spawner stands on placement `26`, the object crossing the map, through move-VM sub-op `0x3B` ([the scene-actor lookup](move-vm-overlay-ext.md#angle-scene-actor-lookup-and-fade-0x3a--0x3b--0x3c)), not a party seat, which would stand it on the player's tile.
The lookup reads the placement's own position, where its walk writes it, so the smoke trails the object as retail's does. On the frame-cost films the engine's frames there price `643` against retail's `651`, and `field_walled_collision_pin`'s, where the object has crossed to `z 6300` and its smoke stands in front of the camera, `712` against `711`; read off the context's MAN seat `(8256, 1472)`, the new smoke stood behind the camera and those prices were `690` and `670`.
The overworld's eight-draw kind-`4` parts (`+0x10 = 0x00244880`) are keyframe-sheet parts (`+0x5A == 6`): the walk builds one quad and the animated renderer `FUN_8001B964` draws it once a keyframe entry, which the engine draws as retail does (`effect_sprite_arm::sprite_arm_draws`), and which the model prices by its sheets ([the sprite arm's tail](#the-derived-field-frame-cost-model)).
The overworld's frames run on the model's step from there: every walked frame stays at `3` on both sides, and `field_walled_collision_pin`, which retail spills past `0x2D0` on `15` of its `94` frames on a score's note-ons, spills on others.

Only the frame driver's other work (`4` hblanks) stays fitted.

The models' counts are the scene's: each placement's spawn mesh, a party or savepoint head (`model >= 0xF0`) out of the PROT 0874 §0 pool the field keeps (`World::field_head_pool`), and the player's own head (`0`), which the actor passes draw every frame and no placement holds. On the ten profiled states the engine's model primitives then land on what retail's actor lists draw (`retail-exec actor-draws`, one row per list entry): `son` `2284` against `2142`, `kor3` `1779` against `1743`, `stone` `424` against `388`.

Against the fitted model on the frame-cost gates (`scripts/ci/field-cost-films.py`, the fitted column under `LEGAIA_DERIVED_FRAME_COST=0` on the same tree), which is why it is the default:

| Gate | Fitted | Derived (default) |
|---|---:|---:|
| films, fit set: rung | `11372` / `11923` | `11900` / `11923` |
| films, held out: rung | `1602` / `1602` | `1602` / `1602` |
| unanchored step | `28470` / `30188` | `30071` / `30188` |
| state rings | `122` / `125` | `122` / `125` |
| state price rms (bias) | `60.7` (`+5.7`) hblanks | `42.9` (`-0.6`) hblanks |
| film frame price error, rms (mean) | `86.7` (`-24.2`) hblanks | `18.3` (`-7.7`) hblanks |
| film frames priced within `10` hblanks | `14.4%` | `48.1%` |
| walk-film `rand()` | `8303` / `8914` | `8282` / `8914` |
| `son_field_door_hop` (film median `613`, step `3`) | `524`, `3` | `612`, `3` |
| `doman_field_card_boot` film rung | `88` / `139` | `138` / `139` |
| `kor5_post_43a_checkpoint` (ring `220`) | `286` | `232` |

The film frame price error is each retail film frame's measured time against the engine's price at that vsync, the price held to the ring's `0x2BC` clamp as the pacer stores it. The walk-film `rand()` row is the one gate the fitted model holds better: the derived model's step over `doman_field_card_boot` crosses the `0x1FE` rung before retail's (`118` of its `139` entries agree on the ring-median anchor, as the fitted model's do), and `field_walled_collision_pin`'s spills past `0x2D0` land on other frames than retail's (`41` of `96`, the fitted model's `46`); both cross on a score's note burst on retail ([a frame's interrupts](#a-frames-interrupts)).

The films the derived model still loses frames on:
- **`field_walled_collision_pin`** (`16` frames): retail spills past `0x2D0` on `15` of its `94` frames, each on a note burst; the price sits at `716` against a median `711`, and spills on others.
- **`garmel_zeto_appears_rising`** (`6`): the price sits at `342` against retail's `312`, the excess in the actor pass. Per entry on retail's draw walk (`retail-exec actor-draws` on the library state), the pass costs `284` hblanks on the first frame: the placements `72`, Zeto under the clip arm `57`, eight one-packet default-arm arcs `77`, seven rings `42` and `26` drawn sparks `34`.
  The arcs cost their columns, not their packets: `FUN_80028158`'s vertex loop runs over every column of the ring an arc is cut from (`0x800285E8..0x8002886C`), while its packet loop writes only the arc's (`0x800282E4..0x800282F4`), so arcs of `65..95` columns cost `17799..24793` cycles where the packet price puts each at `3059`. `2260` a part, `233` a column and `381` a packet land every arc and ring of this film and every plain ring of `rugi` `P2[72]` within a few cycles.
  The model prices them so ([the terms together](#the-field-cost-terms-together)). The engine's parts are still not the state's: its arcs all hold `83..84` columns where retail's hold `64..95`, and its spark emitter holds more drawn sparks than retail's through the film (`33` against `17` at vsync `700` of the Zeto line), which keeps this state's price over retail's.

Three rings miss under both: `ending_vignette_fullscreen`, `garmel_zeto_appears_rising` and `rim_elm_zoom_intro`, whose library state holds a lighter moment of the shot than the PCSX-Redux state (`774` hblanks of work, which the model prices at `771`).
The state set leaves out states captured on a patched disc (`resident_patch`), whose executable is not retail's (their resident `SCUS` code words differ from the disc's where a retail state's all match), and the scorer refuses one.
A ring sampled soon after scene entry can also catch the engine short of retail's steady state: `uru2_field_door_hop`'s mist emitter holds `33` sprite parts on the engine's ring frame against retail's `68`, and reaches `62..68` within `130` frames.
`jouinc_field_door_hop` prices `471` against its ring's `424` with retail's draws: the four kind-`5` statics retail's walk draws (`3024` primitives, `499581` cycles) are the four the engine counts, all on the depth-cued bank, which prices them `190..210` cycles a primitive against the `165` they cost there.

The fitted model stays one toggle away. The battle side has its own switch (`battle_derived_frame_cost`, off).

### Where a field frame's time goes

[`autorun_field_frame_profile.lua`](../../scripts/pcsx-redux/autorun_field_frame_profile.lua) stamps the CPU cycle counter on entry to and return from a list of routines and sums each over a game frame; at `2152` cycles an hblank, the master frame driver `FUN_80016444`'s total comes within a few hblanks of the pacer's stored frame time on every library field state, so the frame time is CPU time. Over the film states the parts fit as:

| Part | Routine | Cost |
|---|---|---|
| Ground | the ground emitter `FUN_801F6D48` | `5 + 0.148` a walk-visible cell in the window |
| Decoration | the decoration pass `FUN_801F7088` less its ground call | about `51 + 0.099` a primitive `+ 0.86` a draw, plus the cells its loop visits |
| Actors | the render passes `FUN_8001D140` | about `41 + 0.091` a placed-object primitive `+ 15` an NPC; an NPC's cost follows its mesh |
| Tick | the tick passes `FUN_8002519C` | about `37 + 1.2` an ambient part |

Those times include the interrupts that land inside each pass: on PCSX-Redux the vblank handler (the pad exchange over SIO among it) costs `11.6` hblanks a vblank and a DMA or CD-ROM interrupt about one, so `son`'s frame driver spends `580` hblanks of its own work and `610` with them. `retail-exec frame-cost` prices each pass's own work off a library state, to the cycle of the profile with the interrupt time taken out ([retail frame cost](../tooling/retail-frame-cost.md)).
Retail transforms every primitive of a drawn mesh and links only what faces the camera and lands on screen: `son`'s decoration pass transforms `2480` primitives (the engine's count) and links `139`, so the price follows the transformed count. The per-unit cycles, derived from instruction counts, are tabled in [retail frame cost](../tooling/retail-frame-cost.md#per-unit-costs).

`son`'s frames, which the counts priced at `450`, cost `610`: its decoration pass is the counts' (`382` hblanks for `2480` primitives) and its six NPCs draw `210` hblanks where six of an ordinary size draw `130`. Pricing each NPC by its spawn mesh's primitives (`FieldFrameFeatures::npc_prims`) and the decoration loop's cells (`decoration_loop_cells`) moves `son` to `550` and `3`, but it also steps `ending_vignette_fullscreen` (`502`, eight hblanks under the rung) to `3`, so the price keeps the counts above. The two counts are computed and written by the walk film for the next fit.
`teien` (`589`, priced `471`) spends its excess in the ground emitter (`84` hblanks for `370` cells, `0.23` a cell) and the render passes (`182` for three placed objects and four NPCs); `jou` (`643`, priced `462`) in the tick passes (`116`, nineteen ambient parts) and the render passes (`224` for `1015` placed primitives and one NPC).

### Architectural principles

- **Deterministic gameplay.** RNG is seeded from a known value and the simulation ticks on a fixed timestep; the same input file produces bit-identical state traces.
- **Fixed-timestep tick, display-rate render.** The window presents with `wgpu::PresentMode::AutoVsync`; `SimStepper` keeps game logic at 60 Hz whatever the display refresh.
- **Mockable I/O.** The disc read path is abstracted behind `psx_iso::raw::RawDisc`, so tests run without a disc.
- **Quirks are preserved in the faithful mode, fixable outside it.** Quirky damage rounding and oddly-timed cutscenes are replicated where the oracles measure. Changing them lands as a toggle over the faithful path, never a silent edit to it.
- **Behaviour is tested against runtime captures.** Inputs, RNG and frame outputs captured from the original replay through the engine and diff against it.

## The ported VMs

Every VM is ported handler by handler: the handler is dumped from Ghidra, written fresh in Rust, and unit-tested with synthetic bytecode (so the suite ships no Sony bytes). The target is behavioural fidelity per opcode, not byte-exactness of the VM's internals. The full census, including the state-byte dispatchers that are VM-shaped without being bytecode interpreters, is [vm-inventory](vm-inventory.md).

| VM | Retail entry | Port | Page |
|---|---|---|---|
| Field / event VM | `FUN_801DE840`, 43 opcodes | `engine-vm/src/field.rs`, `FieldHost` | [script-vm](script-vm.md) |
| Move VM | `FUN_80023070`, 71 opcodes + 61 `0x2F` sub-opcodes (`FUN_801D362C`) | `engine-vm/src/move_vm.rs` | [move-vm](move-vm.md) |
| Motion VMs | `FUN_8003774C`, `FUN_80038158` | `engine-motion-vm/src/motion_vm.rs` | [motion-vm](motion-vm.md) |
| Effect VM | `FUN_801DE914` / `FUN_801DFDF0` / `FUN_801E0080` | `engine-vm/src/effect_vm.rs` | [effect-vm](effect-vm.md) |
| Actor VM (window widgets) | `FUN_801D6628`, 13 opcodes | `engine-vm/src/lib.rs` | [actor-vm](actor-vm.md) |
| Battle action SM | `FUN_801E295C` | `engine-battle-vm/src/battle_action.rs`, `BattleActionHost` | [battle-action](battle-action.md) |
| World-map entity SM | `FUN_801DA51C` | `engine-field/src/world_map_entity.rs` | [world-map](world-map.md) |
| Title sub-mode dispatcher | `FUN_801DD35C`, 25-entry JT at `0x801CF244` | `engine-title/src/title_overlay.rs` | [boot](boot.md#sub-mode-dispatcher) |

Per-VM notes that are not on the owning pages:

- **Field VM.** Cross-context dispatch (extended-bit prefix), YIELD caller-propagation, the `Op49State` tristate, the `0x4C` outer-nibble dispatcher and the `0x5x` / `0x6x` / `0x7x` default-route fourth-flag-bank dispatchers are all wired.
- **Move VM.** The per-frame entry is `actor_tick`, mirroring the gate at `FUN_80021DF4 + 0x80022B94`: skip when `wait_timer >= 0`, otherwise step, then report `Halted` if the post-call `flags & 0x8` bit is set.
- **Effect VM.** A slot pool (`Pool`) of 28-byte `MasterSlot`s and 32-byte `ChildSlot`s; `Pool::init_head` / `Pool::spawn` port `FUN_801DE914` / `FUN_801DFDF0`, and the per-frame walker `FUN_801E0080` is `Pool::tick_retail` (pass 1) + `Pool::child_billboards` (pass 2). The walker's only host callback is `EffectHost::next_random`.
- **Battle action SM.** A per-frame edge-triggered state machine with 47 explicit states across the bands Attack `0x14..0x20`, Magic / Item `0x28..0x2E`, Summon `0x32..0x38`, Spirit `0x3C..0x40` / `0x46..0x48`, Done `0x50..0x52` / `0x5A`, Run / Capture `0x64..0x6B`, Magic-capture `0x6E..0x71`, terminal `0xFD` / `0xFF`. The Tactical-Arts strike band reads per-strike power bytes, hit timing, status effects and hit cues from `BattleActionHost::art_record` and surfaces them through `apply_art_strike(ArtStrikeInfo)`.
- **Title dispatcher.** `TitleTickState::step` executes the graph, including all 56 `state[+0x204] = N` stores with their guards. Master game mode `0x02` has **two** writers: `LaunchGame` (`0x06`) at `0x801DFC00` on the NEW GAME route and `LaunchFade` (`0x16`) at `0x801DFAFC` on the load route.
- **SCUS sprite-emit primitives** (`engine-title/src/title_prim.rs`). The port of the sprite-descriptor dispatcher `FUN_800198E0` (tag-`0x11` + alpha-OR pre-pass + width-divisor variants) behind a `PrimHost` trait, beside forwarding shims for the libgpu wrappers `FUN_80058298` (`ClearImage`) and `FUN_80058490` (`MoveImage`, whose VRAM copy is `psx_tim::Vram::move_image`). The overlay-side helpers (`FUN_801E1C1C` and friends, shared across the menu / battle / shop / save UI overlays) are a separate port.

## Gameplay systems

The shell loop closes: title -> save-select -> field / encounter -> battle -> save. Each system below has its own page; this is the map from system to module.

| System | Module | Notes |
|---|---|---|
| Game-mode driver | `engine-mode::mode` (`GameMode`, `ModeEntry`, `ModeDriver`); `World` side in `engine-core::world::mode_world` | The 28-entry table at SCUS `0x8007078C`. Boot starts in `MainInit`, as retail does. |
| Title screen | `engine-title::title::TitleSession` | `FadeIn -> PressStart -> MainMenu -> Done`, with a no-save fallback. The title TIM (PROT 0890 at `0x14228`, 256x256 8bpp) is decoded by `title_screen_atlas`. Layout: [boot](boot.md#title-screen-overlay-state). |
| Save select | `engine-menus::save_select::SaveSelectSession` | Slot-list browse with Load / Save / Delete confirms. See [save-screen](save-screen.md). |
| Encounters | `engine-battle::encounter` | Per-scene table, step-driven random battle trigger, 5-phase transition. |
| Battle | `engine-core` round loop over `engine-battle-vm` | Runs end to end, Tactical Arts included; the party is assembled from the player battle files' equipment sections. `engine-battle::target_picker` is the target cursor. See [battle](battle.md). |
| Equipment | `engine-menus::equipment` | The typed 8-slot model and the catalog, overridable per id (`EquipmentCatalog::set`). |
| Seru capture + spell learning | `engine-battle::seru_learning` | Per-character per-Seru point accumulator with banner session. |
| Tactical Arts chain editor | `engine-battle::tactical_arts_editor` | Menu-side compose / name / save flow with a per-character library. |
| Field scenes + dialogue | `engine-scene-host`, `engine-core`, `engine-field`, `engine-dialog` | Scenes load and run their own MAN bytecode. `World::step_inline_dialogue` ports the retail dialog state machine `FUN_80039B7C` through the field VM (`play-window --simple-dialogue` opts out to the segment-pool fallback). |
| Dialog text | `legaia-mes::DialogPlayer` | Paces glyph / spacing / substitution / page-break events; both hosts render the `DialogSnapshot` at the retail geometry (`FUN_801D84D0`, the per-frame line pager). Encoding: [mes](../formats/mes.md) (`FUN_8003CA38` / `FUN_80036044` / `FUN_80036888` / `FUN_80036514`). |
| Save / load | `engine-save-state` (`WorldSaveState::save_full` / `load_full`), `legaia_save` | LGSF files and real memory-card blocks (`legaia_save::card::write_block`). |
| Expansion packs | `engine-expansion` (`World::expansion`), `expansion-format` | Inert with no pack. Battles, quests, maps, cards: [expansion-pack](../formats/expansion-pack.md). |
| The port's own modes | `engine-modes`, seated under `SceneMode::Expansion` | Poker, Grid Duel, golf, racing, prop hunt: [expansion-modes](expansion-modes.md). |
| Netplay | `engine-netplay` over `netplay` | Rooms, roaming avatars, networked modes: [netplay](netplay.md). |

### The LGSF save format

`crates/save/src/ext.rs`. Versioned and backward-compatible, each version a sentinel-guarded extension the previous reader stops at:

| Version | Adds |
|---|---|
| v1 | Party records, story-flag word, money, inventory. |
| v2 (`LGX2`) | Play-time, active party, per-character ext (learned arts mask, spell list, Seru captures, active chains), saved-chain library. |
| v3 (`LGX3`) | The full 512-byte story-flag bitmap. |
| v4 (`LGX4`) | The per-spell-slot shiny-Seru block. |
| `LGX5` trailer (optional, no version bump) | The resume point (`SaveResume`): the CDNAME label of the scene the save was written in and its banner name. Appended only when populated, so a file without one is byte-identical to a v4 file. Continue / Load re-enter that scene before hydrating the world. |
| `LGX6` trailer (optional) | The item-slot block: slot-level bag data. |
| `LGX7` trailer (optional) | The minigame purses: casino coin bank, Point Card bank, fishing point record. |
| `LGX8` trailer (optional) | The field position (`i16 x`, `i16 z`). |
| `LGX9` trailer (optional) | The audio levels (`i32 configured_level`, `i32 voice_volume`). |
| `LGXA` trailer (optional) | The options screen's nine config words, one byte each (Battle Camera, Select Attack, Battle Command, Field Move, Field HP Display, Sound, the three vibration rows). |
| `LGXB` trailer (optional) | The retail live game-state window ([save-screen](save-screen.md)). |
| `LGXC` trailer (optional) | The previous scene's label. |
| `LGXD` trailer (optional) | One expansion pack's progress, an opaque `LXP1` block ([expansion-pack-quests](../formats/expansion-pack-quests.md#saves)). |
| `LGXF` trailer (optional) | The run's rules, Boss Rush and ironman run id, versioned JSON ([run-rules](run-rules.md#saves-and-replays)). |
| `LGXG` trailer (optional) | The records screen's battle and escape tallies (`u32 battles`, `u32 escapes`, [save-screen](save-screen.md#the-records-tallies)). |
| `LGXH` trailer (optional) | An armed field-VM `4C D3` escape countdown (`i32 remaining`, `i32 duration`, `i32 threshold`, `u32 flags`, [script-vm-menuctrl](script-vm-menuctrl.md#4c-d3-the-timed-flag-scheduler)); a card block carries the same four words at `+0x460..+0x484`. |

Each optional trailer is emitted only when it has something to carry, so a save without one is the same bytes as before the trailer existed. The writer emits the highest version any populated field requires; readers accept every earlier one. The retail-card bridge carries the same engine-only state in the SC block's unread tail (`LGXE`, [save-screen](save-screen.md#the-engine-ext-blob-in-the-unread-tail)).

## Render + audio

- **`engine-render`** - `Renderer` (wgpu device + surface, textured-quad, flat / textured-mesh and line pipelines), aspect-preserving letterbox, and a software PSX VRAM (1024x512 `R16Uint`; per-prim CBA / TSB, 4 / 8 / 15bpp and CLUT lookup decoded in the fragment shader). See [renderer](renderer.md) and [shading](shading.md).
- **`engine-audio`** - a from-scratch model of the 24-voice PSX SPU (`src/spu/`: streaming ADPCM decoder, ADSR envelope, 512 KB SPU RAM, libspu-shaped transfer engine), the SsAPI-shaped `Sequencer`, and two outputs: `AudioOut` (cpal; F32 / I16 / U16 devices) and `WebAudioOut` for WASM. `src/vab_bind.rs` bridges parsed VAB banks into the SPU (`VabBank::upload`, `play_note`). See [audio](audio.md).
- **Movies** - `legaia-engine play-str` and the play hosts decode a PSX STR's MDEC video and its interleaved XA track and play them in sync. `play-str` decodes the audio track up front rather than through a streaming voice. See [cutscene](cutscene.md).
- **Vertex normals.** `legaia_tmd::mesh::tmd_to_vram_mesh` emits a per-vertex normal stream by accumulating area-weighted face normals into per-position bins, so connected geometry shades smoothly; the shader falls back to `dpdx` / `dpdy` for unbinned positions. These normals are what [enhanced lighting](#fidelity-and-enhancements) reads; retail's baked-colour paths use none.

## The asset viewer

`crates/asset-viewer` is a standalone winit binary that loads the disc, navigates PROT entries and renders or plays them. Everything it draws goes through the same crates the engine uses.

| Subcommand | What it shows |
|---|---|
| `tim <PATH> [--clut N]` | A single TIM. |
| `tmd <PATH> [--start N]` | A Legaia TMD as a flat-shaded auto-rotating mesh. PATH may be a directory (N / P / PgDn / PgUp cycle every `*.tmd`). `--bundle battle` or `--vram-extra-dir` switches to the textured-mesh pipeline. |
| `stage <PATH>` | A stage-geometry PROT entry, as wireframe. |
| `vab <PATH> [--offset 0xN] [--sample N] [--rate Hz]` | One VAG sample from a VAB bank. |
| `prot <PROT.DAT> [--cdname FILE] [--start N]` | Every PROT entry: auto-detects via `categorize` and shows / plays the first viewable sub-asset. |
| `dialog <PATH> [--message N]` | A Compact MES blob through the dialog player against the extracted font. Z / Enter advance past page breaks; N / P jump messages. |
| `save-icons <PATH> [--tile N]` | The save-slot portrait sheet from the menu overlay (PROT 899), each tile through its own CLUT. |
| `seq <SEQ> <VAB> [--vab-offset 0xN]` | A SEQ through the sequencer against a VAB bank, with a live status window. |
| `field <SCENE>` | A CDNAME scene with the field VM stepping its event-script records; the HUD shows the VM PC, last `StepResult` and an opcode tally. |
| `battle-scene [--queued-action N]` | The battle bundle driven by the battle-action state machine through `World::tick`. |
| `world <SCENE>` | The `engine-core` `World` composite ticking over a CDNAME scene. |

The PROT browser dispatch handles `tim_passthrough`, `tim_pack`, `data_field_streaming`, `scene_tmd_stream`, `scene_vab_stream`, and a VAB byte-search fallback for any class with embedded banks.

## Legal posture

The "user brings their own disc" model is the one ScummVM, OpenRCT2, OpenMW and OpenLara use. It holds as long as:

- zero Sony bytes ship in the repo or in any released binary;
- all code is fresh Rust written from format docs and the disassembly reference - not derived assemblies, not auto-translated MIPS;
- disc-dependent tests skip without the user's disc.

CI enforces this for every track.

The boundary to respect: **the dumps in `ghidra/scripts/funcs/*.txt` are reference material, not committable engine code.** A handler in `crates/engine-vm/` is a fresh Rust function written *from* the dump - never pasted from it.

The project deliberately does not call this "clean-room": the same people read the Ghidra output and write the Rust, which is not the two-team firewall that term formally means. The boundary actually enforced is narrower and checkable - the dumps stay reference material, no Sony-derived bytes are committed, and no code is mechanically translated.

## How it is verified

Nothing of the original executes in the port, so its fidelity is measured rather than inherited ([why](../porting-by-reimplementation.md#fidelity-is-measured-not-inherited)). [The verification ladder](../tooling/verification-ladder.md) orders the checks below by the question each answers, from format docs to the full game. Open work is tracked structurally rather than as a hand-maintained list. The [port catalog](../tooling/port-catalog.md) cross-references every dumped function against its docs page and its `// PORT:` tag in `crates/`; the question-level companion is [open RE threads](../reference/open-rev-eng-threads.md).

| Instrument | What it measures | Page |
|---|---|---|
| Retail comparison corpus | Engine RAM and VRAM against every walkable and battle library state, worst first. | [retail-compare](../tooling/retail-compare.md) |
| Cast-sequence oracle | One spell, summon or monster cast on both sides, scored frame by frame on the action-SM clock. | [cast-sequence-oracle](../tooling/cast-sequence-oracle.md) |
| Audio sweep + real PCM | Music and cues against the emulator's state and its recorded output. | [audio](audio/state-sweep.md) |
| Retail kernel differential | A retail routine run off the disc in `crates/retail-exec` beside its Rust port, on generated inputs; coverage ratcheted. | [retail-kernel-differential](../tooling/retail-kernel-differential.md) |
| Record / replay | Same input file twice gives bit-identical state traces. | [determinism-replay](../tooling/determinism-replay.md) |
| Full-game ladder | New Game to credits, per story segment. | [full-game-ladder](../tooling/full-game-ladder.md) |
| Soak harness | Seeded random pad input over every scene and minigame, with softlock / stall detectors. | [soak-harness](../tooling/soak-harness.md) |
| Host drift | A feature wired into only one host. | [host-drift](../tooling/host-drift.md) |
| Engine scenarios | Save-byte hash after a fixed headless run. | [below](#engine-integration-scenarios) |
| VRAM diff harness | Engine VRAM uploads against a captured VRAM blob. | [below](#vram-diff-harness) |

### Engine integration scenarios

[`scripts/engine/scenarios.toml`](../../scripts/engine/scenarios.toml) declares scenarios that drive the headless `BootSession` for a fixed frame count and assert the SHA-256 of the resulting `SaveFile` byte stream against a recorded baseline. It mirrors the byte-level [mednafen scenarios manifest](../tooling/mednafen-automation.md#the-scenarios-manifest), so a feature touching either layer has regression coverage on the other to consider.

The schema is in [`crates/engine-shell/src/scenarios.rs`](../../crates/engine-shell/src/scenarios.rs); the disc-gated runner [`crates/engine-shell/tests/scenarios.rs`](../../crates/engine-shell/tests/scenarios.rs) exercises every entry. The CLI runner is `legaia-engine scenarios [--bless]`; `--bless` rewrites the manifest in place with the observed hashes.

A row whose `expected_save_sha256` is empty is "unblessed": the test reports the observed hash and skips the assertion, and the CLI runner exits non-zero unless `--bless` is on. Every new scenario is therefore reviewed once before it can drift silently.

### VRAM diff harness

`legaia-engine info --runtime-vram <bin> --vram-diff-png <path>` and `legaia-engine vram-oracle --runtime-vram <bin>` compare engine VRAM (built via `SceneResources::build_targeted`) against a VRAM blob captured from a save state (`vram-oracle`, like every parity-oracle subcommand, is in the `oracles` feature build: [`engine-shell` README](../../crates/engine-shell/README.md#parity-oracles)). `vram-oracle` also exposes:

- `--rows-csv <path>` - per-Y-row pixel diff stats (`y, runtime_nz, engine_nz, overlap, runtime_only, engine_only`). A missed targeted-upload pass shows as a high `runtime_only` count on one row (e.g. row 479, the NPC CLUT row).
- `--clut-regions` - a one-line health report per documented CLUT band (NPC palette row 479, character / texture-page CLUT rows); `<-- gap` flags the engine-missing case.

Pair it with `mednafen-state vram-dump --out-bin` for the ground-truth blob, and with `mednafen-state prim-dispatch-survey` to confirm the per-prim dispatch tables match between the saves being compared.

#### Static-mask parity (`vram_oracle_e1`)

A save state's VRAM is a live snapshot: much of the texture-page region is dynamic or residual (animation frames, battle leftovers, scroll position). Two captures of the same scene (town01 before and after a battle) differ over roughly 40% of the primary texture band, so a stateless engine pre-pass cannot be byte-exact against one snapshot.

The disc-gated `vram_oracle_e1` test therefore asserts against the **static mask** - the words identical across every same-scene capture. For each scene with at least two captures it builds the engine VRAM with the field-mode DMA-every-TIM pre-pass (`upload_all_tims`) and asserts the engine never uploads a *wrong* texel on a static pixel in the texture-page region, excluding the runtime-managed NPC / character CLUT band (`vram_oracle::NPC_CLUT_BAND_ROWS`, around row 479). It checks correctness of what is uploaded, not completeness: boot-resident textures the scene pre-pass does not assemble (font / menu atlases) are not flagged. `compute_static_mask` / `first_static_upload_divergence` have disc-free unit tests.

"Stable across same-scene captures" is not always "static". Two capture-pinned exceptions each have a refinement:

- **Global shared bands are history-dependent.** The `befect_data` effect-texture band (one disc source, resident across every field scene) carries a few pixels whose boot-resident value differs from the disc copy until a battle re-uploads the disc bytes. Pinned at `(853, 271)`: pre-battle / menu captures hold `0xFFFF` where the disc TIM and every post-battle capture hold `0x3333`. `refine_mask_with_shared_band` demands staticity across **all** scenes' captures for cells inside `scene::effect_texture_image_rects`.
- **World-map CLUT palette cycling.** Row 506's head is the 13-frame ocean CLUT animation ([world-map](world-map.md)), so a capture holds an arbitrary phase, never the disc base CLUT. The cycling reaches further: rows 508 / 509 each animate a few entries, row 508's entries 32..47 mirror its own 0..15 head, and row 506's tail holds a runtime-generated palette found in no disc bundle. `WORLD_MAP_CLUT_CYCLE_CELLS` / `clear_world_map_clut_cycle_rows` exclude the cycled cells - `(500, 48..64)`, `(506, 0..48)`, `(508, 0..48)`, `(509, 32..48)`, the destinations of the kingdom-universal CLUT-walk operand table - for world-map scenes only. Row 507, a non-animated terrain CLUT, stays asserted.

## See also

[Project overview](../overview.md) ·
[Boot sequence](boot.md) ·
[Renderer](renderer.md) ·
[Shading](shading.md) ·
[Audio](audio.md) ·
[Field / event VM](script-vm.md) ·
[VM inventory](vm-inventory.md) ·
[Host drift](../tooling/host-drift.md)
