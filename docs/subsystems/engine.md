# Engine reimplementation

The engine is a from-scratch Rust port of Legend of Legaia (NA, `SCUS-94254`). You give it your own disc image; it reads every asset straight off that image (`--disc`, no extraction step) and runs the game through its own ports of the retail runtime: the script VMs, field movement, battle, menus, minigames, audio and movies. It runs natively (winit + wgpu) and in the browser (WASM), and both run the same simulation code.

Most of the game works on both hosts: the title and opening, field and town scenes with their event scripts and dialogue, the world map, battles with Tactical Arts and Seru magic, the pause menu and shops, the five minigames, sequenced music and sound effects, FMV movies, and saves (the engine's own format and real memory-card blocks).

The rough edge is parity detail: residual differences against retail frames and RAM are measured and ranked by the [retail comparison corpus](../tooling/retail-compare.md). The [full-game ladder](../tooling/full-game-ladder.md) clears every story segment from a retail save at its milestone, and one New Game played straight through on pad input, reloading only its own saves after a wipe, reaches the credits as well - the ladder's [continuous run](../tooling/full-game-ladder.md#the-continuous-run), measured on several dealt hands of the rand stream; a different deal meets different fights, so that figure is a ratchet, not a guarantee.

The code is written from the project's own reverse-engineering record - Ghidra disassembly dumps and live emulator probes - not translated from the executable. See [Legal posture](#legal-posture).

The topic pages under `docs/subsystems/engine/`:

| Page | Covers |
|---|---|
| [Crate layering](engine/crate-layering.md) | How the engine crates stack, from kernels to hosts. |
| [The crate dependency table](engine/dependency-table.md) | Every engine crate's role and the crates it may depend on. |
| [The hosts](engine/hosts.md) | The desktop and browser hosts and what they share. |
| [Picker arrivals and selector beats](engine/picker-arrivals.md) | Picker door arrivals, reviewed picker seats, selector entry beats and pass-through scenes. |
| [What retail-faithful means](engine/fidelity.md) | The one definition of retail-faithful, patcher features, the crop and cull under a scripted shot, leavable minigames. |
| [Current knobs and defaults](engine/knobs.md) | Every fidelity and enhancement knob with its default. |
| [Knobs: picture, camera and windowing](engine/knobs-picture.md) | Lighting, fog, anti-aliasing, post effects, widescreen, the retail windows, PSX mode and the camera. |
| [Knobs: movement, controls, sound and accessibility](engine/knobs-feel.md) | Free-angle movement, collision guards, smooth motion, NPCs, run buttons, flashing and volumes. |
| [Knobs: frame cost and load timing](engine/knobs-frame-cost.md) | The battle and field frame-cost terms and the CD timing models. |
| [Knobs: gameplay options and fixes](engine/knobs-gameplay.md) | Rate sliders, glitch fixes, cheats and the behaviours that are not knobs. |
| [Runtime architecture](engine/runtime.md) | The runtime data flow, `World`'s layout, the mode seat, the frame model and the principles. |
| [The field frame-cost model](engine/field-frame-cost.md) | The counts a field frame is priced on, the placed objects the draw walk reaches and one-off tick work. |
| [The derived field frame-cost model](engine/derived-frame-cost.md) | The derived per-unit cost table and the loops priced by path. |
| [Field cost terms, interrupts and the overworld frame](engine/frame-cost-terms.md) | The field cost terms together, a frame's interrupts, a kingdom overworld's frame and where a field frame's time goes. |
| [Gameplay systems](engine/gameplay-systems.md) | The ported gameplay systems and the LGSF save format. |
| [Integration scenarios and VRAM diffs](engine/verification.md) | The engine integration scenarios and the VRAM diff harness. |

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

- [Engine: crate layering](engine/crate-layering.md) - how the engine crates stack, from kernels to hosts.
- [Engine: the crate dependency table](engine/dependency-table.md) - every engine crate's role and the crates it may depend on.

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

- [Engine: the hosts](engine/hosts.md) - the desktop and browser hosts and what they share.
- [Engine: picker arrivals and selector beats](engine/picker-arrivals.md) - picker door arrivals, reviewed picker seats, selector entry beats and pass-through scenes.

## Fidelity and enhancements

The port draws a hard line between the retail-faithful mode and everything layered on top, so that "faithful" stays a testable claim.

**The retail simulation is the measured ground truth.** In the faithful mode no toggle changes damage, drop rolls, AP costs, encounter rates or story-flag behaviour, and the oracles hold it there: [engine scenarios](engine/verification.md#engine-integration-scenarios) hash the resulting save bytes against a blessed baseline, the [VRAM diff harness](engine/verification.md#vram-diff-harness) diffs engine uploads against VRAM captured from save states, and the [record / replay](../tooling/determinism-replay.md) format requires the same input file to produce bit-identical state traces twice. Every parity measurement runs against that mode.

**The port is not bound to that mode.** Enhancements land as explicit toggles that leave the faithful mode bit-identical when off, which is why flipping one never touches replays or the oracles. Defaults follow the better experience: where an enhancement is clearly better it ships enabled; a knob that still defaults to retail marks an enhanced side that is maturing, not a policy of restraint.

```mermaid
flowchart LR
    SIM["retail simulation<br/>(damage, RNG, scripts, saves)"] --> FAITH["faithful frame"]
    FAITH --> ENH["enhancement toggles<br/>(lighting, fog, occlusion fade,<br/>camera, precise movement)"]
    ENH --> PLAY["what play hosts show"]
    FAITH --> ORA["parity oracles,<br/>replays, retail-compare"]
```

- [Engine: what retail-faithful means](engine/fidelity.md) - the one definition of retail-faithful, patcher features, the crop and cull under a scripted shot, leavable minigames.
- [Engine: current knobs and defaults](engine/knobs.md) - every fidelity and enhancement knob with its default.

## Runtime architecture

- [Engine: runtime architecture](engine/runtime.md) - the runtime data flow, `World`'s layout, the mode seat, the frame model and the principles.
- [Engine: the field frame-cost model](engine/field-frame-cost.md) - the counts a field frame is priced on, the placed objects the draw walk reaches and one-off tick work.
- [Engine: the derived field frame-cost model](engine/derived-frame-cost.md) - the derived per-unit cost table and the loops priced by path.
- [Engine: field cost terms, interrupts and the overworld frame](engine/frame-cost-terms.md) - the field cost terms together, a frame's interrupts, a kingdom overworld's frame and where a field frame's time goes.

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

- [Engine: gameplay systems](engine/gameplay-systems.md) - the ported gameplay systems and the LGSF save format.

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
| Engine scenarios | Save-byte hash after a fixed headless run. | [engine integration scenarios](engine/verification.md#engine-integration-scenarios) |
| VRAM diff harness | Engine VRAM uploads against a captured VRAM blob. | [VRAM diff harness](engine/verification.md#vram-diff-harness) |

- [Engine: integration scenarios and VRAM diffs](engine/verification.md) - the engine integration scenarios and the VRAM diff harness.

## See also

[Project overview](../overview.md) ·
[Boot sequence](boot.md) ·
[Renderer](renderer.md) ·
[Shading](shading.md) ·
[Audio](audio.md) ·
[Field / event VM](script-vm.md) ·
[VM inventory](vm-inventory.md) ·
[Host drift](../tooling/host-drift.md)
