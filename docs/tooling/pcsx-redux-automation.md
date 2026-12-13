# PCSX-Redux automation

PCSX-Redux ships a Lua scripting API + a breakpoint debugger over the live
PSX CPU. The `scripts/pcsx-redux/` directory contains closed-loop probes
that use this combination to answer questions static analysis can't:
*"what code reads this address?"*, *"when does this RAM region get
populated?"*, *"what's the dispatch path between two functions?"*.

The same shape applies across the catalogue: a Lua autorun script
loads a save state, arms a set of breakpoints, captures N VSyncs of
data, and writes a CSV / snapshot file. A wrapper shell script
launches the emulator headless with the right flags.

```mermaid
flowchart LR
    run["run_probe.sh"] --> stage["stage disc in a private dir (no stray .ppf)"]
    stage --> emu["PCSX-Redux: interpreter + debugger"]
    emu --> boot["WAIT_BOOT: count vsyncs"]
    boot --> load["load save state, arm breakpoints"]
    load --> cap["capture N vsyncs: hits to CSV"]
    cap --> done["final snapshot, PCSX.quit"]
    done --> an["probe.py / offline analysis"]
```

This page documents the pattern, the harness, and the catalogue. Three traps
apply to every probe and are worth knowing before reading a result:

- **A save state replays the RAM of the disc that booted it.** Disc edits are
  masked until the game re-loads them; verify from a cold boot or a memory-card
  load ([patched-disc taint](#patched-disc-taint)).
- **PCSX-Redux applies a `.ppf` sitting beside the image it is handed**, logging
  only `[+ppf]`. The runner stages the disc to prevent it
  ([the harness](#the-harness)).
- **Both `-interpreter` and `-debugger` are required** for Lua breakpoints to
  fire ([why PCSX-Redux](#why-pcsx-redux)).

## Contents

The topic pages under `docs/tooling/pcsx-redux-automation/`:

| Page | Covers |
|---|---|
| [Setup, the harness and headless runs](pcsx-redux-automation/setup.md) | Installing the emulator, save-state shapes and the library, the runner script and headless runs. |
| [The probe pattern](pcsx-redux-automation/probe-pattern.md) | The probe skeleton, call-context capture, write watches, instruction tracing and symbolic addresses. |
| [Probe traps and the forced-formation probe](pcsx-redux-automation/probe-traps.md) | The things that catch a probe author out and the forced-formation battle probe. |
| [Fast whole-playthrough capture](pcsx-redux-automation/two-tier.md) | The two-tier capture model for a whole playthrough. |
| [Patched-disc taint](pcsx-redux-automation/patched-disc.md) | Patch families in the save-state library, the sibling `.ppf`, verdicts on capture-graded claims and re-shot anchors. |
| [PCSX-Redux probes: utilities and playthrough coverage](pcsx-redux-automation/catalogue-coverage.md) | The input drivers and utilities, and the playthrough, anchor and story-flag probes. |
| [PCSX-Redux probes: boot, menus, field, world map and battle load](pcsx-redux-automation/catalogue-field.md) | The boot, title, menu, dialogue, field, world-map and battle-load probes. |
| [PCSX-Redux probes: battle flow, casts and audio](pcsx-redux-automation/catalogue-battle.md) | The battle flow, camera, UI, animation, cast-module and audio probes. |
| [PCSX-Redux probes: minigames, patched discs and one-question probes](pcsx-redux-automation/catalogue-other.md) | The minigame, patched-disc, inventory and debug-flag probes and the one-question probes. |
| [PCSX-Redux probe details: watches, slot 4 and asset sources](pcsx-redux-automation/probe-details-1.md) | Per-probe details from the Write-watch probes to the load-screen dump. |
| [PCSX-Redux probe details: script flow, battle render and casts](pcsx-redux-automation/probe-details-2.md) | Per-probe details from the script-flow probe to the scene-entry eye seed. |
| [PCSX-Redux probe details: pad ring and scene-name hijack](pcsx-redux-automation/probe-details-3.md) | The field pad ring probe and the scene-name hijack. |
| [Offline analysis and bridges](pcsx-redux-automation/offline-tools.md) | Save-state to Python, the one-shot wrappers, the GDB-stub bridge and `probe.py`. |
| [Authoring a new probe](pcsx-redux-automation/authoring.md) | Declarative `.probe.toml` probes, Lua autoruns and pass-keyed contexts. |

## Why PCSX-Redux

Three properties make it the right tool for runtime probes:

- **Open-source + scriptable.** The Lua API exposes the CPU register
  file, main RAM as a file-like object, and a breakpoint manager.
- **Interpreter CPU + debug mode.** The interpreter (`-interpreter`)
  is the only CPU back-end that hits Lua breakpoints, and the
  interpreter only invokes the debug-process hook when
  `DebugSettings::Debug` is set (`-debugger`). Both flags are required;
  silently neither alone fires Lua breakpoints. (Source:
  `psxinterpreter.cc:1652` - `if constexpr (debug)`.)
- **Save-state load from Lua.** `PCSX.loadSaveState(zReader(file))`
  loads a `.sstate` file at runtime, which lets the autorun script
  reach any captured game state without driving the GUI.

Mednafen's binary save-state format is supported for offline RAM scans
via the [`mednafen-state`](mednafen-automation.md) crate, but its
runtime debugger is GUI-only; PCSX-Redux is where the breakpoint
probes run.

## Setup

- [PCSX-Redux automation: setup, the harness and headless runs](pcsx-redux-automation/setup.md) - installing the emulator, save-state shapes and the library, the runner script and headless runs.

## The harness

- [PCSX-Redux automation: setup, the harness and headless runs](pcsx-redux-automation/setup.md) - installing the emulator, save-state shapes and the library, the runner script and headless runs.

## Headless runs

- [PCSX-Redux automation: setup, the harness and headless runs](pcsx-redux-automation/setup.md) - installing the emulator, save-state shapes and the library, the runner script and headless runs.

## The probe pattern

- [PCSX-Redux automation: the probe pattern](pcsx-redux-automation/probe-pattern.md) - the probe skeleton, call-context capture, write watches, instruction tracing and symbolic addresses.
- [PCSX-Redux automation: probe traps and the forced-formation probe](pcsx-redux-automation/probe-traps.md) - the things that catch a probe author out and the forced-formation battle probe.

## Fast whole-playthrough capture (two-tier model)

- [PCSX-Redux automation: fast whole-playthrough capture](pcsx-redux-automation/two-tier.md) - the two-tier capture model for a whole playthrough.

## Patched-disc taint

- [PCSX-Redux automation: patched-disc taint](pcsx-redux-automation/patched-disc.md) - patch families in the save-state library, the sibling `.ppf`, verdicts on capture-graded claims and re-shot anchors.

## Catalogue

The committed scripts live in
[`scripts/pcsx-redux/`](../../scripts/pcsx-redux/). Each Lua file
documents its purpose in a header comment block; the catalogue here
is the high-level index.

- [PCSX-Redux probes: utilities and playthrough coverage](pcsx-redux-automation/catalogue-coverage.md) - the input drivers and utilities, and the playthrough, anchor and story-flag probes.
- [PCSX-Redux probes: boot, menus, field, world map and battle load](pcsx-redux-automation/catalogue-field.md) - the boot, title, menu, dialogue, field, world-map and battle-load probes.
- [PCSX-Redux probes: battle flow, casts and audio](pcsx-redux-automation/catalogue-battle.md) - the battle flow, camera, UI, animation, cast-module and audio probes.
- [PCSX-Redux probes: minigames, patched discs and one-question probes](pcsx-redux-automation/catalogue-other.md) - the minigame, patched-disc, inventory and debug-flag probes and the one-question probes.
- [PCSX-Redux probe details: watches, slot 4 and asset sources](pcsx-redux-automation/probe-details-1.md) - per-probe details from the Write-watch probes to the load-screen dump.
- [PCSX-Redux probe details: script flow, battle render and casts](pcsx-redux-automation/probe-details-2.md) - per-probe details from the script-flow probe to the scene-entry eye seed.
- [PCSX-Redux probe details: pad ring and scene-name hijack](pcsx-redux-automation/probe-details-3.md) - the field pad ring probe and the scene-name hijack.
- [PCSX-Redux automation: offline analysis and bridges](pcsx-redux-automation/offline-tools.md) - save-state to Python, the one-shot wrappers, the GDB-stub bridge and `probe.py`.

### Memory-card capture tier

[`capture_battle_mesh.sh`](../../scripts/pcsx-redux/capture_battle_mesh.sh)
is the chain for observing what a **patched disc** actually loads: cold
boot the patched image, load a save from a **memory card**, force the
battle under test, dump the full 2 MiB of RAM
(`autorun_battle_mesh_dump.lua`), then decode offline
(`decode_battle_mesh.py`). Three rules make the tier what it is:

- **A save state replays stale RAM and masks the disc bytes under test.**
  Any content the loader builds at load time (battle meshes, staged
  record rows, rebased modules) arrives from whatever disc the *state*
  was made against; only a cold path through the loader observes the
  patched image. This is the savestate RAM-cache trap in probe form.
- **PCSX-Redux auto-applies a sibling `.ppf`** sitting next to the image
  it is handed (`cdrom/ppf.cc`: the image path with its extension replaced
  by `.ppf`), silently bar a `[+ppf]` log token - an unstaged disc
  directory can test a different image than the one named on the command
  line. `run_probe.sh` stages every image itself (see
  [The harness](#the-harness)); a script that launches the emulator
  directly must stage too, as `capture_battle_mesh.sh` does.
- **Card selection is env-only** (`LEGAIA_MCD1`/`LEGAIA_MCD2` - see
  [the one-shot wrappers](pcsx-redux-automation/offline-tools.md#one-shot-wrappers) for why `-memcard2` cannot be used).

## Authoring a new probe

- [PCSX-Redux automation: authoring a new probe](pcsx-redux-automation/authoring.md) - declarative `.probe.toml` probes, Lua autoruns and pass-keyed contexts.

## See also

- [`playthrough-coverage.md`](playthrough-coverage.md) - the trace-driven-coverage program these gap-set traces feed (segment ledger + gap-burndown).
- [`mednafen-automation.md`](mednafen-automation.md) - the save-state diff / bisect sibling of these live probes.
- [`overlay-capture.md`](overlay-capture.md) - capturing overlay RAM slices for Ghidra import.
- [`docs/reference/memory-map.md`](../reference/memory-map.md) - the RAM addresses the probes break on and watch.
