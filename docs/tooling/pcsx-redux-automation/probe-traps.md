# PCSX-Redux automation: common probe errors and the forced-formation probe

Part of [PCSX-Redux automation](../pcsx-redux-automation.md): the things that catch a probe author out and the forced-formation battle probe.

<a id="things-that-catch-people-out"></a>

## Common errors

- **A vsync is shorter than a game frame.** The `GPU::Vsync` event fires several times per
  rendered frame under the interpreter, and a per-frame render pass runs on only some of them. A
  census that opens a window on one vsync and closes it on the next usually records zero hits,
  which looks as if the code never ran. Put a breakpoint on the routine's caller instead, count
  entries, and record between entry *n* and entry *n+1*, which is one complete pass.
  `autorun_field_ground_cells.lua` reads 1536 cells per pass this way; bracketed by vsyncs it read
  0, 784 and 0.
- **A framebuffer capture shows the displayed buffer, which is older than the draw.**
  `PCSX.GPU.takeScreenShot()` returns what is on screen, and a game tick spans several vsyncs at
  30fps, so a capture on the first vsync after a frame shows an earlier one. During an animation
  the measurements are then wrong (the confirm-dialog panels came out one 16px slide step low per
  frame). Capture something static, or wait a dozen vsyncs until it has stopped.
- **An uninitialised global is not a state flag.** Overlay animation timers hold whatever last
  used their address until their screen first runs (`DAT_801ef1a4` reads `0x8e45b450` on the
  field), so polling one to see whether a screen is up captures the wrong screen. Use an exec
  breakpoint on the code that draws it, which also gives the live arguments.
- **Check which save state was loaded.** Slots get overwritten, so a filename or an old comment
  can be out of date, and the symptom is a breakpoint that never fires.
  `autorun_identify_state.lua` tells in one run. Prefer the fingerprinted
  [library](setup.md#save-state-library-immutable-backups) to live slots.
- **The breakpoint width must match the access.** An `lbu` from a watched word triggers only when
  its byte is inside the breakpoint's range. A width-4 probe works on an `lw` target and a width-1
  probe on an `lbu` target; a mismatch misses hits without a message.
- **GP-relative addresses are known only at runtime.** A hard-coded address can be wrong after an
  overlay swap. Read `gp` from `PCSX.getRegisters()` after the state load and compute the address
  from it.
- **Register values are sign-extended.** PCSX-Redux returns them as signed Lua numbers, so
  `gp = 0xFFFFFFFF8007B318` is `0x8007B318`. Use `bit.band(v, 0xFFFFFFFF)` before formatting.
- **`bit.band` returns a signed value.** The literal `0x80000000` is 2147483648 and the result of
  `bit.band` is -2147483648, so `~=` is true even when the addresses match. Use the helpers'
  `bit.band(addr, 0x1FFFFFFF) < RAM_SIZE` to test whether an address is in RAM.
- **`GPU::Vsync` follows the game's `VSync(0)` calls, not the 60 Hz hardware.** These are rare
  during boot and CD DMA, so a probe that waits for `vsync_count >= 600` during boot can sit for
  minutes. For timing in the boot phase, watch a cell that the game writes at a known transition
  (for example the title countdown `_DAT_801EF16C`).
- **Keep the return value of `createEventListener`.** The proxy object's `__gc` deletes the C++
  listener (`src/core/eventslua.cc`), so a discarded one stops at the next Lua garbage collection,
  and the probe records nothing more without an error. Collecting the proxy inside an event can
  also corrupt the event bus and crash the emulator. The shared probes keep every handle in the
  global `PROBE_LISTENER_ANCHORS` table.
- **Unpatched PCSX-Redux stops every Lua listener after about 32.7k vsync events.** The dispatch
  in `src/core/eventslua.cc` leaves two values on the Lua stack per event and reaches LuaJIT's
  limit of about 65500 slots near tick 32716. The log then shows many `N: (Table)` lines and a
  fatal exception that can close the whole application. The local build has a patch
  (`int base = L.gettop()` before the dispatch, pop back to `base` after; verified past tick
  33500). Apply it again after any emulator update until it is upstream.
- **Do not call `readAt(2 MiB, 0)` inside a vsync callback.** The allocation triggers the garbage
  collection described above, and later `GPU::Vsync` callbacks fire rarely or not at all. Even
  with the handle kept, a full-RAM read per vsync stalls the frame; 64 KiB at a time is safe.
- **`Support.File.open(path, "CREATE")` does not truncate.** Only `TRUNCATE` adds `O_TRUNC`
  (`src/support/uvfile.cc`), so a state written over a longer one keeps the old tail. The file
  still parses on the host (`pcsxr-state info` reads its RAM), but PCSX-Redux loads it as a zeroed
  machine. Every state writer here opens `"TRUNCATE"`.
- **A movie frame is a 24-bit screenshot.** Under the MDEC display mode `takeScreenShot` returns
  `width * height * 3` bytes while its `bpp` field still reads `16`, so take the size from the
  byte count.
- **`PCSX.quit(0)` does not always end the process.** Wrap every run with
  `timeout --kill-after=10s <budget>`. The data is already on disk when the quit is called.
- **`--fast` has to pass `-dynarec`.** PCSX-Redux saves the CPU and debugger choice in `pcsx.json`
  (`"Dynarec": false`, `"Debug": true` once the debugger has been used), and those values apply
  when no CPU flag is given. `run_probe.sh --fast` therefore passes `-dynarec`. Check that the top
  bar reads `CPU: Dynarec` and not `CPU: Interpreted`. The debugger window may stay open, but
  turning the debugger off avoids some crashes at scene transitions, and the breakpoint probes
  turn it on again for their own runs.
- **A volunteer's saved configuration applies to everything else**, such as a broken hardware-GPU
  choice, a low frame limit or leftover debugger windows. `run_probe.sh --fast` and
  `run_probe.ps1 -Fast` therefore use a separate profile by default; see
  [below](#isolated-profile).

### Isolated profile

PCSX-Redux reads its whole profile (settings, memory cards, imgui layout) from
`getPersistentDir()` (`src/core/system.cc`): `$HOME/.config/pcsx-redux` on Linux and
`%APPDATA%\pcsx-redux` on Windows. It ignores `XDG_CONFIG_HOME`. The `-portable <PATH>` flag
points it at another directory (`src/core/arguments.cc`: the value sets `m_portable` and
`m_portablePath`).

The fast runners write a minimal profile into `LEGAIA_PCSX_PROFILE_DIR` (default
`captures/.pcsx-profile`) on every run and start the emulator with `-portable` there:

- `Dynarec` on, `Debug` off, auto-update off, the default renderer (`LEGAIA_PCSX_HARDWARE_GPU=1`
  forces OpenGL). Every other key takes the emulator's built-in default
  (`src/core/psxemulator.h`).
- `Scaler` 100. `LEGAIA_SCALER=N` changes the speed (300 is 3x, for a person playing through with
  the poll); keep breakpoint probes at 100.
- Memory cards point at the real configuration directory with absolute `Mcd1`/`Mcd2` paths, so
  card saves still work (`memorycard.cc` prepends the profile directory only to relative names).

`--no-isolate-config` / `-NoIsolateConfig` (or `LEGAIA_NO_ISOLATE=1`) uses the saved profile
instead.

## The forced-formation battle probe

[`autorun_forced_battle.lua`](../../../scripts/pcsx-redux/autorun_forced_battle.lua), driven by
[`forced_battle.py`](../../../scripts/pcsx-redux/forced_battle.py), shows what retail does when a
given fight, party action and RAM value meet. It starts from a catalogued retail battle state, so
no new state has to be made by hand. One run can:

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

Two rules for using it:

- Hold a party member's HP with `--tough` and not with `--hold`. State `0x51` waits until each
  party seat's displayed HP `+0x172` equals its live HP `+0x14C` with the pending delta `+0x10` at
  zero, and with a held `+0x14C` the battle waits there forever. `--tough` writes all three, and
  skips a seat at 0 HP.
- A breakpoint in the module window fires for any module that is loaded there.
  `hits.csv` carries the loader byte; filter on it, or gate a `--setreg` with
  `@loader`.

A run that forces a row, injects an action or writes RAM is a capture of a modified state, and
text that cites it must say so.
