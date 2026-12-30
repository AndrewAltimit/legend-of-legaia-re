# Engine: runtime architecture

Part of [the engine reimplementation](../engine.md): the runtime data flow, `World`'s layout, the mode seat, the frame model and the principles.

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

<a id="how-world-is-laid-out"></a>

## Layout of `World`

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

## The mode seat

`ModeSeat` is the port of retail's outermost dispatch level, the 28-entry mode table at `0x8007078C` indexed by `_DAT_8007B83C`. It is a seat rather than a mirror because the session writes it where retail's code stores that word - field entry through `MAIN INIT`, the pause menu through `CARD INIT` - and each entry returns the INIT column's staging plan before the seat performs the mode's own hand-off store. It also runs the transition edge, whose observable half is the pad-edge swallow. `SceneMode` stays the scene sessions' state and is reconciled with the word once per frame; the lossy direction (five minigames share `OTHER MODE`) is closed by staging the warp sub-id beside it. See [boot](../boot.md#the-ports-seat-at-the-mode-table).

## The frame model

One `World::tick` is one retail vsync, and retail runs one sim step per vsync without ever catching up: a slow frame makes a slow game. The hosts render at the display's refresh instead, so the engine owns the rules that turn display frames into ticks, in `engine-field::frame_step` (through the `FrameStepWorld` trait that `World` implements, so the rules do not depend on `World`), and every host calls them rather than spelling them out:

| Rule | Kernel | What it pins |
|---|---|---|
| Ticks per display frame | `SimStepper::drain` | Whole 1/60 s ticks with the remainder carried, at most four a frame; a backlog past four is dropped, not carried. A display within 2 % of a whole divisor or multiple of 60 Hz runs a fixed count a frame. |
| Camera around the world tick | `camera_before_world_tick` / `camera_after_world_tick` | The compass azimuth the d-pad remap reads is published before the tick that reads it; op-`0x45` routing, the globals advance and the scene-entry reset (`FUN_80025C24`) follow it. |
| Move-VM strips on screen | `MoveVmGlobals::strip_frame` | The latest tick's `0x2C` strips, held across idle redraws and replaced when the next tick starts. |

The pause menu and a movie consume a frame's ticks without ticking the world, while the field runs on under the name-entry prompt; under the pause menu that is retail's own shape, since the CARD mode handler runs no master frame driver. Under a shop both hosts skip the whole tick tail as well - the field overlay is swapped out in retail - and keep only the menu session and the SFX scheduler step, as retail's mode-`0x17` handler does; see [host-drift](../../tooling/host-drift/decisions-frame-loop.md#the-frame-loop-rules-are-engine-side).

Retail's adaptive frame step (`DAT_1F800393`) is a different quantity: the number of vsyncs per *game* tick. Retail measures it - `FUN_80016B6C` steps by the longest of its last sixteen frame times over the floor `DAT_8007B9D8`, which the field init stores as `2` for a field scene and a world map alike. A world map, whose walked frames cost more than two fields, runs at `3` because of cost alone, and the engine estimates the cost of its frames in the same way as a field’s ([a kingdom overworld's frame](frame-cost-terms.md#a-kingdom-overworlds-frame)).

The cost of a field scene depends on what it draws, and about a quarter of the library’s field states run at `3` because of cost alone (`son`, `stone`, `kor3`, `uru2`, `concnow`, `jou`, `teien`, `bubu2`, `koin1`). The engine has no frame time to measure, so it prices each field frame off engine state ([the field frame-cost model](field-frame-cost.md#the-field-frame-cost-model)) and runs the ported law on that price. A harness standing the engine on a capture hands it the capture's step, or its whole frame-time ring ([walk film](../../tooling/walk-film.md#the-game-frames-phase)).

The step changes how often the per-actor passes run, never how many vsyncs a second of play contains, so it does not enter the host frame loop. Four minigame screens set a minimum frame step of their own. The Muscle Dome hub runs at its `2` ([Muscle Dome](../minigame-muscle-dome.md#screen-envelopes)) and the dance hall at its `3` ([dance](../minigame-dance.md)) in the port, and the fishing pond runs the resolver's law over its `2` on a per-phase price of each frame, `3` on the shore and through a reeled wait and the fight, `2` with the line idle ([fishing](../minigame-fishing.md#the-venues-game-tick)); a roll made once a game tick comes as often as retail's.
The Baka Fighter cabinet's floor is `1`, and its step is the law over each frame's price: a duel frame's work holds `1`, and the announcer's lines, whose CD polls take two thirds of PCSX-Redux's CPU, take the round's intro and the duel's opening to `3` and the KO to `4` ([Baka Fighter](../minigame-baka-fighter.md#frame-pacing)). The polls follow the battle's CD timing knob.

## Architectural principles

- **Deterministic gameplay.** RNG is seeded from a known value and the simulation ticks on a fixed timestep; the same input file produces bit-identical state traces.
- **Fixed-timestep tick, display-rate render.** The window presents with `wgpu::PresentMode::AutoVsync`; `SimStepper` keeps game logic at 60 Hz at any display refresh rate.
- **Mockable I/O.** The disc read path is abstracted behind `psx_iso::raw::RawDisc`, so tests run without a disc.
- Quirks are preserved in the faithful mode, fixable outside it. Quirky damage rounding and oddly-timed cutscenes are replicated where the oracles measure. Changing them lands as a toggle over the faithful path, never a silent edit to it.
- Behaviour is tested against runtime captures. Inputs, RNG and frame outputs captured from the original replay through the engine and diff against it.
