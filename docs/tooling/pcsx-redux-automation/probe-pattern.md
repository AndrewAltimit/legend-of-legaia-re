# PCSX-Redux automation: the probe pattern

Part of [PCSX-Redux automation](../pcsx-redux-automation.md): the probe skeleton, call-context capture, write watches, instruction tracing and symbolic addresses.

Every autorun script under `scripts/pcsx-redux/` follows the same
state machine:

1. **WAIT_BOOT** - vsync listener counts up while the emulator
   boots the BIOS to a known state (typically 60 vsyncs = 1s).
2. **ARMED_LOADED** - load the save state, read the register
   file, compute breakpoint addresses (often GP-relative), arm the
   probes, write an initial snapshot. Capture for `LEGAIA_FRAMES`
   vsyncs while breakpoints log hits to the CSV.
3. **DONE** - disarm breakpoints, write a final snapshot,
   `PCSX.quit(0)`.

This pattern is factored out as a shared library at
[`scripts/pcsx-redux/lib/probe.lua`](../../../scripts/pcsx-redux/lib/probe.lua),
which is an umbrella that re-exports the per-concern submodules under
[`scripts/pcsx-redux/lib/probe/`](../../../scripts/pcsx-redux/lib/probe/) -
`env`, `mem`, `sstate`, `pad`, `bp`, `csv`, `snapshot`, `sm`, `watch`, `step`,
and `symbols`, plus `spu` (not re-exported; `require("probe.spu")`), which
streams the SPU sub-message of a live state in the `LEGSPU01` layout. A new probe doesn't reimplement the state machine, the
memory readers + writers, the save-state loader, the pad-override helpers, the
CSV writer, or the live-snapshot writer - it imports them:

```lua
package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local probe = require("probe")

local csv = probe.csv_open("/tmp/x.csv", "addr,pc,ra")

probe.run({
    sstate         = probe.getenv("LEGAIA_SSTATE", DEFAULT),
    capture_frames = probe.getenv_num("LEGAIA_FRAMES", 600),
    snapshot_path  = "/tmp/x.hits.txt",
    on_arm = function()
        local descs = {}
        for _, addr in ipairs({ 0x801E76D4 }) do
            local d = { addr = addr, name = string.format("0x%08X", addr),
                        hits_ref = { n = 0 } }
            probe.arm_breakpoint(addr, "Exec", 4, d.name, function()
                d.hits_ref.n = d.hits_ref.n + 1
                local r = PCSX.getRegisters()
                csv:row("0x%08X,0x%08X,0x%08X",
                    addr, tonumber(r.pc), tonumber(r.GPR.n.ra))
            end)
            descs[#descs + 1] = d
        end
        return descs
    end,
    on_done = function() csv:close() end,
})
```

`probe.ram_offset(addr)` is `bit.band(addr, 0x1FFFFFFF)` - strips
the KSEG segment selector so KSEG0 (`0x80xxxxxx`) and KSEG1
(`0xA0xxxxxx`) map to the same physical byte. Always work in
absolute PSX virtual addresses on input; convert at the boundary.

## Call-context capture

`probe.capture_call_context(label)` returns a multi-line text snapshot
of the CPU at the moment of a breakpoint hit:

* All 32 GPRs by MIPS name (`zero`, `at`, `v0`, …, `ra`), four per
  row.
* The 8 instruction words straddling PC (`pc-0x20..pc+0x60`), one row
  per 16 bytes, with a `<- pc` marker on the row containing PC. Lets
  the reader see the calling instruction context without round-tripping
  through Ghidra.
* The 32 stack words at `sp` (`sp..sp+0x80`), 4 per row. The MIPS
  calling convention saves `ra` into a sp-relative prologue slot for
  any non-leaf function, so this captures the visible ra-chain
  without DWARF unwind info. Walking the chain still requires
  reading the prologue offsets out of the disassembly post-hoc, but
  the bytes you need to do that are already in the snapshot.

`probe.append_call_context(path, snap)` is the matching writer; it
opens the file in append mode so multi-shot probes can stack
snapshots without overwriting earlier ones. The slot-4 reader and the
XP-table probe both use this for first-hit detail dumps.

## Write-watchpoint logging (`probe.watch`)

The recurring "*what writes this address?*" probe arms a Write breakpoint
and, in the callback, logs `(elapsed, label, addr, pc, ra, prev_value)` - the PRE-store value, since the debug hook runs before the instruction - to a
CSV plus a first-N call-context dump. `probe.watch` factors that closure out
(it composes `bp` + `mem` + `snapshot`, adding no new emulator interaction):

```lua
local w = probe.watch.new{
    csv         = probe.csv_open(probe.out_path("hits.csv"),
                                 "tick,label,addr,pc,ra,value"),
    detail_path = probe.out_path("hits.detail.txt"),  -- optional
    elapsed     = function() return g_elapsed end,
}
w:arm(player_ptr + 0x14, 2, "playerX")  -- width 1/2/4; kind defaults "Write"
-- ... at end: print("total writes:", w:total())
```

## Instruction tracing + write attribution (`probe.step`)

PCSX-Redux's Lua FFI exposes **no native single-step** (only `pauseEmulator` /
`resumeEmulator` and non-pausing breakpoints - the internal `m_debug->stepIn()`
is not bound). `probe.step` reconstructs the two things single-stepping is used
for, on top of breakpoints, so fine-grained RE stays scriptable instead of
needing the GUI debugger:

```lua
-- Observational single-step over a code region: an Exec BP on every 4-byte
-- instruction in [lo, hi); each fires in execution order with LIVE
-- pre-execution registers. opts.gate() restricts recording to a window.
local tr = probe.step.trace(0x801de840, 0x801df000, { gate = on_door_frame })

-- Width-correct range write-finder: arms width-`unit` (default 2) Write BPs
-- across [addr, addr+len) so a store of unknown width/alignment to a struct
-- is caught with the correct faulting PC + live registers + post-store bytes.
local fw = probe.step.find_writer(player + 0x10, 0x10, { on_write = log })
-- ... fw:count() / fw:records() / fw:dump(path)
```

Two gotchas these encode:

- **Watch *width* matters as much as address.** A `Write` BP only matches
  accesses overlapping `[addr, addr+width)`, and PCSX supports width 1/2/4 only
  - a width-2 watch at exactly `+0x14` **misses** a wider/offset store into the
  same struct. `find_writer` covers a range by arming a unit BP per slot. (This
  is what hid the Mei's-house door reposition behind a 2-byte no-op re-store;
  the range watch found the real writer - a field-VM `0x23 MOVE_TO` - in one run.)
- **A Write BP fires *at* the store with live registers** (not after the
  function returns); read `getRegisters()` directly. The earlier "stale
  registers" symptom was a misread - the store instruction simply didn't use the
  register in question.

## Early-quit signal

`probe.run` polls `ctx.request_quit` each vsync and exits the
capture loop on the next tick if it's set. Probes use this to bail as
soon as their stop condition is met (e.g. every probe in a sweep has
hit at least once), instead of waiting for `LEGAIA_FRAMES` to elapse:

```lua
on_capture = function(ctx, _elapsed)
    if every_probe_hit() then
        ctx.request_quit = true
    end
end,
```

The emulator quits `quit_delay` vsyncs (30) after the capture ends, wherever in
`LEGAIA_FRAMES` that was.

## Symbolic breakpoint addresses

Hard-coded `0x801DA51C`-style breakpoint targets break across overlay
re-imports that shift function entry points. The symbol resolver
accepts Ghidra-canonical names from two sources:

* **Function entry points** (`FUN_801DA51C`, slot-4 `k10_shared` labels,
  named overlays). Source: per-function dump headers under
  `ghidra/scripts/funcs/*.txt`.
* **Global data labels** (`DAT_8007078C` / `_DAT_8007BCD0`, both case
  forms accepted). Source: the same dump-header walk, plus a regex
  harvest of `DAT_xxxxxxxx` references from the decomp body content
  (so DAT names show up even before `dump_globals.py` has been run
  for a given program), plus a dedicated `dump_globals.py` Jython
  script for authoritative names + lengths.

Three ways to use it:

```lua
-- Bespoke autorun:
local symbols = require("probe.symbols").load()
probe.arm_breakpoint(symbols.FUN_801DA51C, "Exec", 4, "world_map_sm", cb)
```

```toml
# .probe.toml: addr/base accept either an int or a symbol-name string.
[[breakpoint]]
addr = "FUN_801DD35C"     # resolves at spec-load time
kind = "Exec"
[[breakpoint]]
addr  = "_DAT_801EF16C"
kind  = "Read"
width = 4
```

```bash
# Regenerate after adding new dumps (covers funcs/* dumps and globals_*).
python3 scripts/pcsx-redux/build-symbols.py
```

```bash
# Authoritative globals (one-time per program; optional but lossless):
docker compose exec ghidra /ghidra/support/analyzeHeadless /projects legaia \
    -process SCUS_942.54 -noanalysis -postScript /scripts/dump/dump_globals.py
# ... or pass `-process overlay_<name>.bin` for per-overlay globals.
python3 scripts/pcsx-redux/build-symbols.py
```

The resolver fails loudly on a typo'd symbol name - arming a
breakpoint at `nil` otherwise silently captures zero hits and the probe
runs to completion with no diagnostic. The hex portion of the name is
case-insensitive: docs use `FUN_801DD35C`, Ghidra emits
`FUN_801dd35c`, both resolve identically.

`scripts/pcsx-redux/probes/_check_specs.py` cross-validates every
`.probe.toml` spec's symbol references against `symbols.json` so a
typo'd symbol fails CI rather than the probe run.
