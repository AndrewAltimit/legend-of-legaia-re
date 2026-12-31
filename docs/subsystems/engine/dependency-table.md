# Engine: the crate dependency table

Part of [the engine reimplementation](../engine.md): every engine crate's role and the crates it may depend on.

Internal dependencies as declared in each crate's `Cargo.toml`. "Format-family crates" means the seven in the diagram. The table leaves out `release-version`, the shared version number, which most of the crates below use.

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
| `render-kernels` | `engine-camera`, `engine-vm`, `actor-formats`, `overlay-images`, `scene-formats`, `tim`, `tmd`, `font`, `engine-system` | GTE math, screen prims, VRAM capture, effect emitters, the battle-intro model; no wgpu. |
| `engine-effects` | `engine-battle-vm`, `engine-system`, `engine-vm`, `render-kernels`, `actor-formats`, `overlay-images`, `tmd` | Effect kernels. |
| `engine-field` | `engine-mode`, `engine-motion-vm`, `engine-dialog`, `engine-camera`, `engine-dev-menu`, `engine-system`, `engine-vm`, `render-kernels`, `actor-formats`, `minigame-formats`, `overlay-images`, `scene-formats`, `anm`, `mes`, `save`, `tmd` | Field kernels: actor programs, camera, cue routers. |
| `engine-fishing` | `engine-field`, `engine-system`, `render-kernels`, `game-tables`, `minigame-formats`, `scene-formats`, `tmd` | Fishing rules engine. |
| `engine-minigames` | `engine-field`, `engine-battle-vm`, `engine-camera`, `engine-system`, `engine-vm`, `render-kernels`, `actor-formats`, `game-tables`, `minigame-formats`, `scene-formats`, `save`, `engine-effects` | Minigame rules engines. |
| `engine-title` | `engine-system`, `ui-formats`, `tim` | Publisher logos, the title state machine and the title overlay tick. |
| `engine-menus` | `engine-minigames`, `engine-dev-menu`, `engine-camera`, `engine-dialog`, `engine-battle`, `engine-battle-vm`, `engine-system`, `engine-vm`, `actor-formats`, `game-tables`, `scene-formats`, `ui-formats`, `art`, `font`, `save`, `tim`, `app-theme`, `engine-touch` | Menu and memory-card front end. |
| `engine-battle-menus` | `engine-minigames`, `engine-battle`, `engine-battle-vm`, `engine-system`, `actor-formats`, `game-tables`, `minigame-formats`, `ui-formats`, `art`, `save` | Battle command input, command-flow byte, open banner, timed fight, Muscle Dome match session. |
| `engine-minigame-scenes` | `engine-scene`, `engine-battle-menus`, `engine-minigames`, `engine-fishing`, `engine-field`, `engine-battle`, `engine-battle-vm`, `engine-camera`, `engine-mode`, `engine-system`, `engine-vm`, `render-kernels`, `actor-formats`, `container-formats`, `game-tables`, `minigame-formats`, `overlay-images`, `scene-formats`, `prot`, `tim`, `tmd`, `engine-effects` | The minigames' 3D scene surfaces, venues and the `World`'s minigame seat. |
| `engine-scene` | `engine-field`, `engine-camera`, `engine-dialog`, `engine-system`, `engine-vm`, `render-kernels`, `disc-audit` + the format-family and parser crates | Scene resolution and loading, environment draws, virtual filesystem; no `World`. |
| `engine-battle-loop` | `engine-battle-menus`, `engine-menus`, `engine-cast`, `engine-effects`, `engine-field`, `engine-battle`, `engine-battle-vm`, `engine-mode`, `engine-system`, `render-kernels`, `art`, `game-tables`, `overlay-images`, `ui-formats`, `engine-vm` | The battle loop's state and the steps over it alone: `BattleState`, `CastFxState`, round flow, frame clock, HUD glides, clip ladder, module stagers. |
| `engine-core` | `engine-scene`, every `engine-*` kernel crate above, `render-kernels` + the format-family and parser crates | `World`, the tick, battle loop, saves. |
| `engine-scene-host` | `engine-world-views`, `engine-core`, `engine-scene`, the kernel crates it enters scenes through + format-family and parser crates | `SceneHost`: scene entry and tick, BGM routing, resume, live preview. |
| `engine-menu-runtime` | `engine-scene-host`, `engine-core`, `engine-scene`, `engine-menus`, `engine-battle`, `engine-battle-vm`, `engine-dev-menu`, `engine-field`, `engine-minigames`, `engine-system`, `art`, `game-tables`, `save`, `ui-formats`, `engine-save-state`, `engine-expansion`, `engine-run-rules` | The pause menu over `World`, the memory-card Save writer, the dev menu's `World` seam. |
| `engine-battle-hud` | `engine-core`, `engine-battle`, `engine-battle-vm`, `engine-battle-menus`, `engine-cast`, `engine-menus`, `engine-mode`, `engine-system`, `art`, `font`, `ui-formats`, `engine-battle-loop`, `game-tables` | The battle HUD's reads of `World`, the Magic / Item window models and the result windows. |
| `engine-world-views` | `engine-core`, `engine-scene`, `engine-battle`, `engine-battle-vm`, `engine-camera`, `engine-effects`, `engine-field`, `engine-menus`, `engine-battle-menus`, `engine-minigames`, `engine-mode`, `engine-system`, `render-kernels`, `scene-formats`, `ui-formats`, `tmd`, `engine-expansion`, `engine-minigame-scenes`, `engine-modes`, `expansion-format` | The hosts' reads of `World` but the battle HUD: per-frame camera, crop policy, scene staging, world-map markers and sky, field party HUD, effect draw lists, battle body draws, menu and minigame view models. |
| `engine-cheats` | `engine-core`, `engine-battle`, `engine-battle-vm`, `engine-menus`, `engine-system`, `cheats`, `game-tables`, `save` | The player cheat list and the GameShark code applier over `World`. |
| `engine-save-state` | `engine-core`, `engine-battle`, `engine-menus`, `engine-mode`, `engine-system`, `save` | The LGSF save-file round trip over `World` (`WorldSaveState`). |
| `engine-ui` | `render-kernels`, `engine-battle-vm`, `game-tables`, `minigame-formats`, `ui-formats`, `tim`, `font`, `engine-camera`, `engine-expansion`, `engine-modes`, `engine-title`, `expansion-format` | Draw-list builders; no wgpu. |
| `engine-render` | `engine-ui`, `render-kernels`, `engine-camera`, `tim`, `font`, `app-theme` | wgpu renderer. |
| `engine-audio` | `xa`, `vab`, `seq`, `prot` | SPU model, sequencer, output backends. |
| `engine-session` | `engine-battle-hud`, `engine-world-views`, `engine-menu-runtime`, `engine-scene-host`, `engine-core`, `engine-scene`, `engine-audio`, `engine-menus`, `engine-title`, `engine-minigame-scenes`, `engine-battle`, `engine-battle-vm`, `engine-effects`, `engine-field`, `engine-mode`, `engine-system`, `engine-vm`, `render-kernels` + format-family and parser crates | `BootSession` + BGM director + boot front end; no wgpu or winit. |
| `engine-screens` | `engine-battle-hud`, `engine-world-views`, `engine-menu-runtime`, `engine-scene-host`, `engine-core`, `engine-scene`, `engine-ui`, `engine-battle`, `engine-battle-vm`, `engine-dev-menu`, `engine-dialog`, `engine-effects`, `engine-field`, `engine-fishing`, `engine-menus`, `engine-battle-menus`, `engine-title`, `engine-minigame-scenes`, `engine-minigames`, `engine-mode`, `engine-system`, `render-kernels`, `game-tables`, `minigame-formats`, `font`, `engine-battle-loop`, `engine-camera`, `engine-expansion`, `engine-modes`, `engine-run-rules`, `ui-formats` | The screens both hosts draw: shop family, battle HUD, pause menu, dialog box. |
| `engine-export` | `engine-core`, `engine-scene`, `engine-field`, `engine-vm`, `actor-formats`, `game-tables`, `scene-formats`, `tim`, `tmd` | The `.glb` world exporter behind `export-glb`. |
| `engine-capture` | `engine-scene-host`, `engine-core`, `engine-battle`, `engine-battle-vm`, `engine-camera`, `engine-cast`, `engine-dialog`, `engine-effects`, `engine-field`, `engine-battle-menus`, `engine-mode`, `engine-system`, `art`, `save`, `scene-formats`, `engine-battle-loop` | Capture seeds, gates and pad drives shared by `parity` and the native capture child. |
| `parity` | `engine-capture`, `engine-battle-hud`, `engine-session`, `engine-menu-runtime`, `engine-scene-host`, `engine-core`, `engine-scene`, `engine-audio`, `engine-ui`, the kernel crates it measures, `mednafen`, `pcsx-redux`, `ram-image` + parser crates | Parity oracles + retail comparison. |
| `engine-shell` | `parity` (optional, the `oracles` feature), `engine-capture`, `engine-session`, `engine-screens`, `engine-battle-hud`, `engine-world-views`, `engine-cheats`, `engine-export`, `engine-menu-runtime`, `engine-scene-host`, `engine-core`, `engine-scene`, `engine-render`, `engine-ui`, `engine-audio`, the kernel crates + format-family and parser crates | The native host. |
| `web-play` | `engine-session`, `engine-screens`, `engine-battle-hud`, `engine-world-views`, `engine-cheats`, `engine-menu-runtime`, `engine-scene-host`, `engine-core`, `engine-scene`, `engine-ui`, `engine-audio`, `web-minigames`, the kernel crates + format-family and parser crates | The browser play page's runtime. |
| `web-minigames` | `engine-session` (one audio constant), `engine-minigame-scenes`, `engine-scene`, `engine-ui`, `engine-audio`, the minigame kernel crates + format-family and parser crates | The browser minigames page's runtime; no `engine-core`. |
| `web-viewer` | `web-play`, `web-patcher`, `engine-world-views`, `engine-scene-host`, `engine-scene`, `engine-audio`, the kernel crates the viewer pages read + format-family and parser crates | The wasm bundle (`cdylib` over `web-play` and `web-patcher`) and the asset inspectors. |
| `web-play-bundle` | `web-play`, `web-minigames` | The wasm module of the play, minigames and game-modes pages. |
| `page-film` | `engine-shell` (with `oracles`), `parity`, `web-play`, `engine-session`, `render-kernels`, `tim` | The film tool that draws the browser page beside the window. |
| `web-expansion` | `actor-formats`, `art`, `engine-battle-vm`, `engine-battle`, `engine-expansion`, `engine-scene`, `expansion-format`, `font`, `game-tables`, `gamedata`, `iso`, `scene-formats`, `tmd` | The site's expansion workbench. |
| `explorer` | `actor-formats`, `app-theme`, `art`, `container-formats`, `disc-audit`, `engine-audio`, `engine-scene`, `extract`, `font`, `gamedata`, `game-tables`, `iso`, `lzs`, `mdec`, `mes`, `prot`, `scene-formats`, `seq`, `tim`, `tmd`, `translate`, `vab`, `xa`, `engine-export`, `engine-system`, `engine-controllers`, `engine-world-views`, `updater` | Legaia Explorer, the desktop asset browser. |
| `engine-expansion` | `expansion-format`, `engine-battle`, `engine-system`, `engine-mode`, `engine-modes`, `game-tables` | An expansion pack's `World`-free runtime. |
| `engine-modes` | `engine-system`, `expansion-format` | The port's own game modes and card economy. |
| `engine-run-rules` | `randomizer` | The New Game rules, `World`-free. |
| `engine-netplay` | `anm`, `engine-core`, `engine-expansion`, `engine-mode`, `engine-modes`, `engine-scene-host`, `engine-system`, `engine-ui`, `font`, `render-kernels`, `expansion-format`, `netplay`, `tmd` | Netplay in the play hosts. |
| `netplay` | - | Wire protocol, session cores, transports, relay. |
| `retail-exec` | `disc-patch`, `pcsx-redux`, `ram-image` | R3000 interpreter for retail kernels off the disc. |
| `randomizer` | - | The randomizer's planning logic. |
| `expansion-format` | `art` | The expansion-pack format. |
| `asset-viewer` | `engine-core`, `engine-scene`, `engine-vm`, `engine-battle-vm`, `engine-dialog`, `engine-field`, `engine-mode`, `engine-system`, `engine-controllers`, `engine-ui`, `engine-render`, `engine-audio`, `disc-audit` + format-family and parser crates | Standalone asset viewer. |
| `app-theme` | - | The desktop programs' shared palette (dark and light) and spacing: Explorer, the launcher, the play window's chrome. |
| `engine-controllers` | `engine-system` | The desktop's controllers: which buttons a pad has, the library's faults and reopening. |
| `engine-touch` | `engine-system` | The on-screen controls of a touch host: layout, fingers, when they show. |
| `updater` | `app-theme` | One-click updates for the launcher and Explorer. |
| `release-version` | - | The release number every shipped program reports. |
