# `psx-mednafen`

Mednafen save-state parser + watchpoint-equivalent automation toolkit.

## Scope

- Parse gzipped `MDFNSVST` save states (`.mc{0..9}` files in
  `~/.mednafen/mcs/`). Note `~/.mednafen/sav/*.mcr` are **memory cards**, not
  states - 128 KiB card images carrying save blocks, with no main RAM in them.
- Index PSX-module sections (`MAIN`, `GPU`, `SPU`, `CDC`, …) and resolve
  `MAIN.MainRAM.data8` as 2 MiB of main RAM.
- Typed accessors over the `GPU` section (`PsxGpu` - VRAM bytes + control
  registers) and the `SPU` section (`PsxSpu` - 512 KiB SPU RAM, per-voice
  state snapshots, key-on/-off masks, master volume, reverb mode, the 32
  reverb coefficient registers + work area, and the per-voice reverb-send
  `EON` mask). The SPU accessor backs the audio-trace parity oracle in
  `legaia-parity`; the reverb-routing accessors are what pin retail's global
  Studio C reverb (see `docs/subsystems/audio.md`).
- Decode the frame's GPU primitive pool and libgpu ordering table
  (`prim_pool`, with `source_hunt` for the tables behind it): every standard textured and untextured polygon plus both
  sprite sizes, pool discovery, ordering-table discovery by the `ClearOTagR`
  signature, and a cycle-guarded chain walk that recovers true draw order.
- Diff main RAM between two snapshots - coalesce per-byte changes into
  contiguous "regions" with PSX virtual addresses, suitable for handing to
  Ghidra to look up writers.
- Bisect a sequence of snapshots to find when a target address crossed a
  predicate boundary (zero → nonzero, etc.).
- A declarative scenario manifest (`scripts/scenarios.toml`) maps
  each save slot to a labelled scenario with watchpoint regions; the CLI's
  `watch` subcommand runs all configured watchpoints against sister
  scenarios in one shot. `ScenarioManifest::mednafen_save_path` resolves a
  scenario's save preferring its immutable `saves/library` backup (by
  `backup_fingerprint`) over the wipe-prone live `.mc{slot}`.

Modules: `container` (MDFNSVST section index), `psx` (CPU / GTE register
snapshot), `gpu` / `spu` (typed section accessors). The emulator-neutral
analysis of the RAM a state carries - `extract`, `game_anchors`, `diff`,
`bisect`, `prim_pool` + `source_hunt`, `prim_dispatch`, `scenarios` - lives in
[`psx-ram-image`](../ram-image/README.md); the CLI below drives both.

The library reads any PSX game's states: `main_ram_structured()` returns the
`MAIN.MainRAM.data8` entry from mednafen's own section layout, `main_ram()`
takes it and only falls back to a search for Legaia's executable strings when
that entry is missing, and `main_ram_with_anchors(exe, profile)` is that
fallback for another game (its executable, and the strings a
`psx_ram_image::GameProfile` names). The CLI is narrower: its `cli`
feature pulls in `legaia-actor-formats` and `legaia-cheats`, and `identify`,
`display-list`, `write-taxonomy`, `clut-trace`, `prim-dispatch-*` and
`world-map-camera` read Legaia structures. See
[reusing for other PS1 games](../../docs/tooling/reusing-for-other-ps1-games.md#emulator-save-states-psx-mednafen-psx-pcsx-redux-psx-ram-image).

## CLI

```text
mednafen-state info SAVE              # section table + PSX register snapshot
mednafen-state extract SAVE [--start ADDR --end ADDR --out PATH]  # main RAM, or the 0x1F800000 scratchpad
mednafen-state diff LEFT RIGHT [--start ADDR --end ADDR --json PATH]
mednafen-state write-taxonomy LEFT RIGHT [--start ADDR --end ADDR --samples N]
mednafen-state bisect --addr ADDR SAVE...
mednafen-state trace  --addr ADDR SAVE...
mednafen-state watch LABEL [--manifest PATH]
mednafen-state vram-dump SAVE [--out PNG --out-bin BIN --regs --display-crop]
mednafen-state spu SAVE [--all]      # reverb routing: master enable, mode, EON mask, per-voice
mednafen-state clut-trace --pack PROT_ENTRY SAVE... [--json PATH --include-tmd-body]
mednafen-state prim-trace SAVE [--pool-base ADDR --pool-end ADDR]
mednafen-state prim-dispatch-table SAVE [--overlay-targets-only]
mednafen-state prim-dispatch-survey SAVE...
mednafen-state world-map-camera SAVE... [--table]
mednafen-state identify SAVE...      # scene / game mode / player position
mednafen-state display-list SAVE [--coincident --list --all-ots --ot-addr ADDR]
mednafen-state scenarios [--manifest PATH]
```

`prim-trace` walks the primitive pool and scans the RAM windows behind it for
fixed-stride source tables. `prim-dispatch-survey` runs the dispatch-table
decode across several saves and asserts the SCUS-resident table is
byte-identical in all of them (it lives in code, so a RAM write cannot legally
touch it). `world-map-camera` decodes the top-view camera globals - the X/Z
scrolls are stored negated, so the printed `cam_x` / `cam_z` are the camera
target in world units, alongside the walk-view / top-view mode flag.

`identify` prints the scene name, game mode and player position of a batch of
states, mirroring `pcsxr-state identify` so `scripts/mednafen/state-index.py`
can sweep both emulators' corpora into one scene index. Unreadable states report
as an `!` row instead of aborting the sweep. The anchors live in
`psx_ram_image::game_anchors`, which `psx-pcsx-redux` reads through too - so a mednafen `.mc`
and a PCSX-Redux `.sstate` answer "which scene is this?" identically.

`display-list` reads a frame's libgpu ordering table straight out of a RAM
image: the packets retail submitted are sitting in the bytes, so whether
retail draws something can be read directly instead of inferred from an emitter's
gate condition. It reports the packet census by opcode and by `(clut, tpage)`
texture family, and the chain in draw order; `--coincident` groups packets whose
projected screen geometry is identical, which shows where retail
stacks two copies of a surface and which is drawn last.

Three things decide whether a `display-list` report means anything:

- **The pool is not the frame.** Stale packets from earlier frames sit in the
  packet pool; only the chain reachable from an ordering table is live. A
  scene-transition state can show hundreds of pool packets over a live chain of
  44 fade quads.
- **Draw order is chain order, not address order.** The PSX has no depth buffer,
  so the ordering table decides depth and a later packet covers an earlier one.
- **Retail double-buffers.** Ordering tables come in pairs holding frame N and
  N-1 at near-identical counts, so merging a pair makes every surface look
  stacked with itself. One table is walked by default; `--all-ots` opts into the
  merged view and `--ot-addr` selects one explicitly.
- **Absence is only as good as the acceptance table.** A packet whose
  `(command, length)` the decoder does not accept is walked past, not reported
  as a primitive - a table expecting six payload words for a seven-word
  `POLY_FT3` drops every one of them silently. The report therefore
  lists every such link (`walked but not decoded`, from
  `prim_pool::chain_undecoded`) and says how many carry a polygon command.
  Across the save-state library that count is zero; what remains undecoded is
  one screen-clear `TILE` (`0x60`, three words) per table, GP0 attribute
  packets and rare `LINE_F2` (`0x40..0x43`) / transfer links. A "retail draws no
  X" reading should quote that line alongside the census.

`vram-dump --display-crop` writes only the **on-screen framebuffer** (the
display-area sub-rect: `display_fb` origin sized by the resolution decoded from
the `DisplayMode` bits, e.g. 320×240) instead of the full 1024×512 VRAM - the
right crop for comparing menu / HUD pixels against the engine renderer. Without
the flag you get whole VRAM (all texpages + CLUTs + both display buffers).

`prim-dispatch-table` decodes `FUN_80043390`'s SCUS-resident per-prim
renderer table (`0x8007657C`, 4 alpha rows × 20 slots) and the overlay
variant (`0x801F8968`, 1 row - the overlay path skips the alpha offset).
The eight overlay-resident high-mode renderers at `0x801F7644..0x801F8690`
are the per-prim emit leaves the world-map top-view routes its TMD
prims through - the bulk-continent emit mechanism. A static search for
`addprim` call sites does not find them: the command byte is loaded from a
descriptor table, and the leaves sit above `0x801F0000`.

See `docs/tooling/mednafen-automation.md` for the full workflow.

## State diffing instead of watchpoints

Mednafen's memory-watchpoint debugger is interactive and has no scripting
interface. The substitute is to take save states at successive points of a
sequence (for example three during a scene load) and diff the RAM regions of
interest. Any byte that changed was written by code that ran between the two
states, and its address can be looked up with Ghidra's "Find references to
this address". This crate scripts that workflow. Where a real scripted
breakpoint is needed, use a
[PCSX-Redux Lua probe](../../docs/tooling/pcsx-redux-automation.md).

## Composition

- Library API for engine-side tools that want to read live RAM out of a
  save state (e.g. validating an in-engine VM trace against the retail
  result).
- CLI binary for the per-PR manual workflow.
- Disc-gated integration tests in `crates/parity/tests/real_saves.rs` skip cleanly
  when `LEGAIA_MEDNAFEN_DIR` is unset.
- Library-gated save oracles that pin a runtime invariant against the
  content-hashed backup corpus (`saves/library/mednafen/`, resolved via each
  scenario's `backup_fingerprint`) and skip-pass when the corpus is absent -
  e.g. `tests/training_formation.rs` (the lone-Tetsu formation cell) and
  `tests/summon_model_base.rs` (the battle effect-model-library base
  `gp[0x754] = party_count + 2`).

## Game data

Save states capture the user's runtime memory, which contains Sony-owned
bytes. The crate ships with no fixtures; tests that read real saves are
behind `LEGAIA_MEDNAFEN_DIR` and skip-pass without it.
