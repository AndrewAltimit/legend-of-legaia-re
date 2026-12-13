# PCSX-Redux automation: probe traps and the forced-formation probe

Part of [PCSX-Redux automation](../pcsx-redux-automation.md): the things that catch a probe author out and the forced-formation battle probe.

## Things that catch people out

- **One vsync is not one game frame, so "sample for a vsync" can sample
  nothing.** The `GPU::Vsync` event a probe's state machine ticks on fires
  several times per rendered frame under the interpreter, and a per-frame
  render pass therefore runs on only some of them. A census that opens a
  window on one `on_capture` and closes it on the next records zero hits most
  of the time - and zero hits reads exactly like "the code never ran", which
  is the wrong conclusion to draw about a routine that is in fact running
  every frame. Bracket the window on the routine's **own caller** instead:
  arm a breakpoint on the call site, count entries, and record between entry
  *n* and entry *n+1*. That is one complete pass by construction, whatever
  the vsync cadence is doing. (`autorun_field_ground_cells.lua` reads 1536
  cells per pass this way; the vsync-bracketed version of the same probe read
  0, then 784, then 0 again.)
- **A framebuffer capture shows the *displayed* buffer, which lags the draw.**
  `PCSX.GPU.takeScreenShot()` returns what is on screen, and a game tick spans
  several vsyncs at 30fps, so grabbing on the first vsync after the frame you
  want yields an *earlier* frame. Mid-animation this is silent and dangerous:
  the capture looks right and measures wrong (the confirm-dialog panels came
  out one 16px slide step low per frame of lag). Capture something static, or
  let the state settle for a dozen vsyncs and confirm it stopped moving.
- **An uninitialised global is not a state flag.** Overlay-resident animation
  timers and their kin hold stale bytes from whatever last used that address
  until their screen first runs, so polling one as "is this UI up?" happily
  compares against garbage and captures the wrong screen with full confidence
  (`DAT_801ef1a4` reads `0x8e45b450` on the field). Trigger on an exec
  breakpoint at the code that draws the thing instead - it cannot fire unless
  the thing is really being drawn, and it hands you the live arguments too.
- **Verify a save state's identity before blaming the probe.** Slots get
  overwritten, so a filename or an old comment ("sstate9 = the load screen")
  rots silently; the symptom is a breakpoint that never fires.
  `autorun_identify_state.lua` answers it in one run. Prefer the fingerprinted
  [library](setup.md#save-state-library-immutable-backups) over live slots.
- **Breakpoint width matters.** `lbu` from a watched word triggers
  only when the width-1 byte falls inside the breakpoint's range.
  Arming a width-4 probe at an LW target works; arming a width-1
  probe at an LBU target works; mismatches silently miss hits.
- **GP-relative addresses are decided at runtime.** A naive
  hard-coded address can be wrong across overlay swaps. Read `gp`
  from `PCSX.getRegisters()` after the save-state load, then
  compute breakpoint addresses from there.
- **Sign-extended u64s in Lua.** PCSX-Redux returns CPU register
  values as signed Lua numbers (64-bit doubles). `gp = 0xFFFFFFFF8007B318`
  is the sign-extended display of `0x8007B318`. Use `bit.band(v,
  0xFFFFFFFF)` to normalise before formatting.
- **In-RAM guard predicates.** Pure bitwise comparisons against
  literals like `0x80000000` interact with Lua's 32-bit signed
  return shape from `bit.band` - the literal is the
  unsigned 2147483648 while the bit-result is the signed
  -2147483648, so `~=` returns true even when the addresses match.
  Use the explicit `bit.band(addr, 0x1FFFFFFF) < RAM_SIZE` form
  from the existing helpers; don't reinvent it.
- **`GPU::Vsync` events fire on game-driven `VSync(0)` calls, not 60 Hz hardware.** PCSX-Redux delivers `GPU::Vsync` when the game calls libcd's `VSync(0)` syscall, which is sparse during boot init / CD-DMA phases. A probe waiting on `vsync_count >= 600` to fire during boot can sit for minutes of wall time even when emulator-time has advanced past the target. For boot-phase timing use a memory watchpoint at a known transition register (e.g. `_DAT_801EF16C` title countdown) instead of a vsync-count target - the watchpoint fires precisely when the game writes the state transition.
- **Keep the `createEventListener` return value alive - a GC'd handle silently kills the listener.** `PCSX.Events.createEventListener` returns a proxy object whose `__gc` deletes the underlying C++ listener (see `src/core/eventslua.cc`). Discard it and the listener dies at the next Lua GC cycle: the probe goes silent mid-session with no error, exactly when allocation churn triggers a collect.
  A forced-`collectgarbage` A/B test kills an unanchored listener on the first pass while an anchored one survives indefinitely. GC of the proxy from inside an event dispatch can also corrupt the event bus and segfault the emulator (the `eventslua.cc` nested-GC comment). The shared probes anchor every handle in the global `PROBE_LISTENER_ANCHORS` table - follow that pattern in new probes.
- **Unpatched PCSX-Redux caps every Lua listener session at ~32.7k vsync events.** The event dispatch in `src/core/eventslua.cc` pushes the `EVENT_LISTENERS` table + the listener-info table per event and never pops them - 2 leaked Lua stack slots per dispatch, hitting LuaJIT's ~65500-slot ceiling at almost exactly tick 32716 (the error dump is a wall of `N: (Table)` lines, then a fatal escaped exception; on a live display it takes the whole app down). Deterministic and content-independent - any long-running probe dies there.
  The local build carries a rebalance patch (`int base = L.gettop()` before dispatch, pop back to `base` after; verified alive past tick 33500 by a forced counter probe). Rebuilding PCSX-Redux from clean upstream REINTRODUCES the cap until the patch is upstreamed - re-apply it after any emulator update.
- **Don't `readAt(2 MiB, 0)` inside a vsync callback.** A single 2 MiB `PCSX.getMemoryAsFile():readAt(...)` call permanently degrades subsequent `GPU::Vsync` event delivery in the same emulator launch - subsequent callbacks fire rarely or not at all. This is the listener-GC trap above wearing a different hat: the multi-MiB garbage burst triggers the collect that kills an unanchored listener. With the handle anchored, prefer small reads anyway (64 KiB at a time is safe) - full-RAM materialisation per vsync still stalls the frame.
- **`Support.File.open(path, "CREATE")` does not truncate.** `CREATE` opens
  `O_RDWR | O_CREAT` and only `TRUNCATE` adds `O_TRUNC` (`src/support/uvfile.cc`
  in the PCSX-Redux tree), so a checkpoint written over a longer earlier one
  keeps that state's tail. The file still parses on the host (`pcsxr-state
  info` reads its RAM), but PCSX-Redux loads it as a zeroed machine. Every
  checkpoint writer here opens `"TRUNCATE"`, as `probe.sstate.save` always
  did.
- **A movie frame is a 24-bit screenshot.** Under the MDEC display mode
  `takeScreenShot` returns `width * height * 3` bytes while its `bpp` field
  still reads `16`; size the decode off the byte count, not the field.
- **PCSX.quit(0) doesn't always exit the process.** Wrap every probe invocation with `timeout --kill-after=10s <budget>` so a hung emulator gets reliably killed. The captured data is already on disk by the time PCSX.quit fires - the timeout-kill is purely cleanup.
- **`--fast` must FORCE `-dynarec`, not just omit `-interpreter`.** PCSX-Redux
  persists CPU + debugger choice in `pcsx.json` (`"Dynarec": false`,
  `"Debug": true` once the debugger has ever been used). With no CPU flag on
  the command line those saved values win, so a run launched `--fast` still
  comes up on the interpreter with the debugger enabled - the top bar reads
  `CPU: Interpreted` and fps stays at the slow-core rate. `run_probe.sh --fast`
  therefore passes `-dynarec` explicitly to override the persisted setting
  per-run (the interpreter path still forces `-interpreter -debugger` its own
  way). Always confirm the top bar reads **`CPU: Dynarec`**. The dynarec runs
  happily with the debugger window still open (no BPs = nothing to
  single-step); leaving the debugger unchecked is cleaner and drops it out of
  the sporadic scene-transition crash surface, and is safe because the exec-bp
  probes re-enable it per-run.
- **Config isolation makes the community kit config-independent.** The
  `-dynarec` override ([one-shot wrappers](offline-tools.md#one-shot-wrappers)) pins the *CPU*, but a volunteer's persisted
  `pcsx.json` still rides in for everything else - a broken hardware-GPU pick, a
  low frame limit, leftover debugger windows - because PCSX-Redux reads its
  whole profile (settings + memcards + imgui layout) from `getPersistentDir()`
  (`src/core/system.cc`): `$HOME/.config/pcsx-redux` on Linux, `%APPDATA%\pcsx-redux`
  on Windows. It does **not** honour `XDG_CONFIG_HOME`. The override hook is the
  `-portable <PATH>` flag, which repoints `getPersistentDir()` at any dir
  (`src/core/arguments.cc`: the flag's value sets both `m_portable` and
  `m_portablePath`). So `run_probe.sh --fast` (and `run_probe.ps1 -Fast`) now
  default to **isolation**: they write a minimal fast profile - `Dynarec` on,
  `Debug` off, ship-default renderer, `Scaler` 100 (`LEGAIA_SCALER=N` overrides
  the speed-scaler percent - 300 = 3x for a human-navigated poll-tier cruise;
  BP-tier probes should stay at 100), auto-update off; every
  unset key falls back to the emulator's compile-time ship default
  (`src/core/psxemulator.h`), so nothing drifts from a volunteer's oddities -
  into `LEGAIA_PCSX_PROFILE_DIR` (default `captures/.pcsx-profile`) and launch
  `-portable` at it. Memory cards are pointed at the real config dir via
  **absolute** `Mcd1`/`Mcd2` paths (`memorycard.cc` only prepends the persistent
  dir to *relative* names), so card saves still load and save. Opt out with
  `--no-isolate-config` / `-NoIsolateConfig` (or `LEGAIA_NO_ISOLATE=1`) to use
  your own saved layout; force the OpenGL renderer with
  `LEGAIA_PCSX_HARDWARE_GPU=1`. The isolated profile is rewritten fresh every
  run, so the pins can't drift even after PCSX rewrites `pcsx.json` on exit.

## The forced-formation battle probe

[`autorun_forced_battle.lua`](../../../scripts/pcsx-redux/autorun_forced_battle.lua), driven by
[`forced_battle.py`](../../../scripts/pcsx-redux/forced_battle.py), answers "what does retail do if
this fight, this party action and this RAM value meet" from a catalogued retail battle state,
with no new human-made state. One run can:

- **force the formation**: `--row 01,00,00,01,9C,00,00,00` overwrites the formation row at
  `0x801DA600`, the scripted-fight read of row byte 0, where `v0` is the row. Byte 0 is the
  scripted-fight header, byte 3 the count, bytes 4.. the monster ids. It needs a state saved before
  the battle loads its row (`rim_elm_queen_bee_battle` is the usual base: the Queen Bee ambush,
  Vahn alone);
- **inject actions**: `--inject seat:cat:id:target[:times[:round]]` writes a party seat's queue
  (`+0x1DE` category, `+0x1DF` id, `+0x1DD` target) on every action state `0x0A`, whichever seat
  `0x0A` names, because state `0x0C` re-picks the actor. A use is spent when the seat acts past
  `0x0C`. A monster seat (`3..7`) is written at the AI pick's return `0x801DAF50` instead;
- **poke RAM**: `--poke` once at the first round prompt (the monsters' stats are loaded by then),
  `--hold` every battle vsync from `--hold-round`, `--inject-poke` with each queue rewrite,
  `--when spec=value` plus `--when-poke` once on the first vsync a value is seen, `--learn
  seat:spell:level` for a spell the caster does not own, `--tough` for a party that must outlast
  the run;
- **force a branch**: `--setreg addr:reg=value[:times][@loader]` writes a register at an
  instruction (a `rand()` result after its mask, say), optionally only while the cast-module
  loader byte `0x8007BC4C` names one module (`PROT entry - 895`), since every module links at
  `0x801F69D8`;
- **drive the menus**: Spirit for every seat by default, `--seat-ring` / `--arts` for a seat that
  types an attack string by hand, `--pad` for a scripted sequence (a pause-menu state, say, with
  `--poke-at vsync:spec=value` for a write outside battle; samples and absolute write watches run
  in every game mode);
- **record**: `--sample name=spec` every vsync (a row when anything moves), `--exec` and `--write`
  breakpoints with the registers, `--shot-at` frames for `raw2png.py`, `--ram-at` RAM and state
  dumps.

A location `spec` is an absolute address or `sN+0xOFF` (battle pool slot `N`'s actor),
`rN+0xOFF` (enemy seat `3 + N`'s monster record), `nN+0xOFF` (slot `N`'s draw node) or
`ctx+0xOFF`, with a `/1`, `/2` or `/4` width. Outputs: `flow.csv` (menu flow, action state,
acting seat, round, turn cursor, ids and HP whenever they move), `samples.csv`, `hits.csv`,
`inject.csv` and `summary.txt`.

```bash
# A level-9 Aluru on a lone Evil Fly in an unscripted fight.
scripts/pcsx-redux/forced_battle.py --state rim_elm_queen_bee_battle \
    --iso <a link to the disc in a directory you control> --out-dir <scratch>/evilfly \
    --row 0,0,0,1,1,0,0,0 --inject 0:2:0x8E:3 --inject-poke s0+0x150/2=999 \
    --learn 0:0x8E:9 --tough --sample scripted=ctx+0x287 --sample rec20=r0+0x20 \
    --sample hp3=s3+0x14C/2 --exec 0x801F6D44@gate --exec 0x801F6D70@recload \
    --exec 0x801F7E14@kill
```

Two traps it is built around:

- **Hold a party member's HP with `--tough`, not `--hold`.** State `0x51` waits for each party
  seat's displayed HP `+0x172` to meet its live HP `+0x14C` with the pending delta `+0x10` at zero;
  a held `+0x14C` leaves the readout chasing it and the battle parks there. `--tough` writes all
  three, and skips a seat at 0 HP.
- **Every module-window breakpoint fires for whichever module is paged in.** `hits.csv` carries
  the loader byte; filter on it, or gate a `--setreg` with `@loader`.

Each run is a capture on a poked state when it forces a row, injects an action or writes RAM;
a write-up citing one says which.
