-- autorun_ring_drain_kon.lua
--
-- Where a battle ring cue keys against the frame that drains it: the frame
-- driver FUN_80016B6C's entry (fd), its VSync return (open), its two calls of
-- the cue key-on FUN_80065034 (drain / drainB, with the call's a0..a2), the
-- frame time FUN_800173BC returns (cost, v0), each sound tick FUN_80062F98
-- (calc, ra) and its flush FUN_80065BAC (flush), and each KON write through
-- FUN_8006B854(1, mask) (kon, 24-bit voice mask). A drained cue keys at the
-- first flush after its drain.
--
-- Output CSV: kind,cycle,a0,a1,a2
--
-- Run:
--   bash scripts/pcsx-redux/run_probe.sh --headless \
--       --scenario battle_map01_gobu_gobu_strike \
--       --lua scripts/pcsx-redux/autorun_ring_drain_kon.lua --frames 400 --out <path>.csv
package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local probe = require("probe")
local SSTATE = probe.getenv("LEGAIA_SSTATE", "")
local FRAMES = probe.getenv_num("LEGAIA_FRAMES", 600)
local csv = probe.csv_open(probe.out_path("ring_kon.csv"), "kind,cycle,a0,a1,a2")
local function n32(v) return (tonumber(v) or 0) % 0x100000000 end
local function cyc() return tonumber(PCSX.getCPUCycles()) end
local function row(kind, a0, a1, a2)
    if csv then pcall(function() csv:row("%s,%.0f,%X,%X,%X", kind, cyc(), a0, a1, a2) end) end
end
probe.run({
    sstate = SSTATE, capture_frames = FRAMES, boot_delay = 60, snapshot_every = 1000000,
    on_arm = function()
        probe.arm_breakpoint(0x80016B6C, "Exec", 4, "fd", function() row("fd", 0, 0, 0) end)
        probe.arm_breakpoint(0x80016D94, "Exec", 4, "drainA", function()
            local r = PCSX.getRegisters().GPR.n
            row("drain", n32(r.a0), n32(r.a1), n32(r.a2)) end)
        probe.arm_breakpoint(0x80016E70, "Exec", 4, "drainB", function()
            local r = PCSX.getRegisters().GPR.n
            row("drainB", n32(r.a0), n32(r.a1), n32(r.a2)) end)
        probe.arm_breakpoint(0x80017044, "Exec", 4, "cost", function()
            local r = PCSX.getRegisters().GPR.n
            row("cost", n32(r.v0), 0, 0) end)
        probe.arm_breakpoint(0x800171C8, "Exec", 4, "open", function() row("open", 0, 0, 0) end)
        probe.arm_breakpoint(0x80062F98, "Exec", 4, "calc", function()
            local r = PCSX.getRegisters().GPR.n
            row("calc", n32(r.ra), 0, 0) end)
        probe.arm_breakpoint(0x80065BAC, "Exec", 4, "flush", function() row("flush", 0, 0, 0) end)
        probe.arm_breakpoint(0x8006B854, "Exec", 4, "kon", function()
            local r = PCSX.getRegisters().GPR.n
            local mask = bit.band(n32(r.a1), 0xFFFFFF)
            if n32(r.a0) == 1 and mask ~= 0 then row("kon", mask, n32(r.ra), 0) end
        end)
        return {}
    end,
    on_capture = function(ctx, elapsed) if elapsed >= FRAMES then ctx.request_quit = true end end,
})
