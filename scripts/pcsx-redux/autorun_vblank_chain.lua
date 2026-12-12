-- autorun_vblank_chain.lua
--
-- Where in its vsync the score's calc runs: cycle stamps of the exception
-- vector 0x80000080 and libetc's dispatcher FUN_8005FFFC (each within 40000
-- cycles of a vsync), the libsnd chain FUN_80062D98 on interrupt 0, libetc's
-- vsync handler FUN_80060550, SsSeqCalc FUN_80062F98, the flush FUN_80065BAC,
-- the cue key-on FUN_80065034, the CD callback FUN_8005DAB0, the DMA callback
-- FUN_80060670 and each KON write FUN_8006B854(1, mask). A chain with no
-- exception between it and its vsync row was taken by a dispatcher already
-- looping on another interrupt (docs/subsystems/audio/pcm-cast-core.md, "The calc's place
-- in the vblank").
--
-- Output CSV: kind,cycle,a,b   (kon: a = mask, b = ra; cue: a = ra)
--
-- Run:
--   bash scripts/pcsx-redux/run_probe.sh --headless \
--       --scenario theeder_pre_cast_vs_gobu_gobu \
--       --lua scripts/pcsx-redux/autorun_vblank_chain.lua --frames 1400 --out-dir <dir>

package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local probe = require("probe")

local SSTATE = probe.getenv("LEGAIA_SSTATE", "")
local FRAMES = probe.getenv_num("LEGAIA_FRAMES", 900)
local csv = probe.csv_open(probe.out_path("vblank_chain.csv"), "kind,cycle,a,b")

local function n32(v) return (tonumber(v) or 0) % 0x100000000 end
local function cycles() return tonumber(PCSX.getCPUCycles()) end
local lastv = 0
local function row(kind, a, b)
    if csv then
        pcall(function() csv:row("%s,%.0f,%08X,%08X", kind, cycles(), a or 0, b or 0) end)
    end
end
local function near(kind)
    return function() if cycles() - lastv < 40000 then row(kind) end end
end

probe.run({
    sstate         = SSTATE,
    capture_frames = FRAMES,
    boot_delay     = 60,
    snapshot_every = 1000000,
    on_arm = function()
        probe.arm_breakpoint(0x80000080, "Exec", 4, "exc", near("exc"))
        probe.arm_breakpoint(0x8005FFFC, "Exec", 4, "disp", near("disp"))
        probe.arm_breakpoint(0x8005DAB0, "Exec", 4, "cdirq", function() row("cdirq") end)
        probe.arm_breakpoint(0x80060670, "Exec", 4, "dmairq", function() row("dmairq") end)
        probe.arm_breakpoint(0x80062D98, "Exec", 4, "chain", function() row("chain") end)
        probe.arm_breakpoint(0x80060550, "Exec", 4, "etcvs", function() row("etcvs") end)
        probe.arm_breakpoint(0x80062F98, "Exec", 4, "calc", function() row("calc") end)
        probe.arm_breakpoint(0x80065BAC, "Exec", 4, "flush", function() row("flush") end)
        probe.arm_breakpoint(0x80065034, "Exec", 4, "cue", function()
            row("cue", n32(PCSX.getRegisters().GPR.n.ra))
        end)
        probe.arm_breakpoint(0x8006B854, "Exec", 4, "kon", function()
            local r = PCSX.getRegisters()
            local mask = bit.band(n32(r.GPR.n.a1), 0xFFFFFF)
            if n32(r.GPR.n.a0) == 1 and mask ~= 0 then row("kon", mask, n32(r.GPR.n.ra)) end
        end)
        return {}
    end,
    on_capture = function(ctx, elapsed)
        row("vsync")
        lastv = cycles()
        if elapsed >= FRAMES then ctx.request_quit = true end
    end,
})
