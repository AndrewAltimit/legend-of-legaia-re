-- autorun_frame_span.lua
--
-- A field frame's span against its CPU time: the cycle of each frame end's
-- VSync(n) return (0x800171C8), each CPU-done VSync(1) (0x800174CC), each
-- entry of the libsnd chain on interrupt 0 (0x80062D98) and each emulator
-- vsync. Per frame, the return's place in its vsync, the CPU time and the
-- vsyncs to the next return give the span rule
-- (docs/subsystems/cutscene.md, "A loaded frame's span").
--
-- Output CSV: kind,cycle   (kind: vsync, vsyncret, cpudone, chain)
--
-- Run:
--   LEGAIA_PRESS_AT=20,28,36,... bash scripts/pcsx-redux/run_probe.sh --headless \
--       --scenario chapter2_garmel_pre_zeto \
--       --lua scripts/pcsx-redux/autorun_frame_span.lua --frames 1000 --out-dir <dir>
--
-- Env: LEGAIA_SSTATE, LEGAIA_FRAMES, LEGAIA_PRESS_AT (vsyncs Cross goes down on, held 4).

package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local probe = require("probe")
local FRAMES = probe.getenv_num("LEGAIA_FRAMES", 1000)
local csv = probe.csv_open(probe.out_path("span.csv"), "kind,cycle")
local PRESS = {}
for h in string.gmatch(probe.getenv("LEGAIA_PRESS_AT", ""), "[^,]+") do PRESS[tonumber(h)] = true end
local function row(k) pcall(function() csv:row("%s,%.0f", k, tonumber(PCSX.getCPUCycles())) end) end
probe.run({
    sstate = probe.getenv("LEGAIA_SSTATE", ""), capture_frames = FRAMES, boot_delay = 60, snapshot_every = 1000000,
    on_arm = function()
        probe.arm_breakpoint(0x800171C8, "Exec", 4, "vsyncret", function() row("vsyncret") end)
        probe.arm_breakpoint(0x800174CC, "Exec", 4, "cpudone", function() row("cpudone") end)
        probe.arm_breakpoint(0x80062D98, "Exec", 4, "chain", function() row("chain") end)
        return {}
    end,
    on_capture = function(ctx, elapsed)
        row("vsync")
        if PRESS[elapsed] then probe.pad_force(probe.BTN.CROSS)
        elseif PRESS[elapsed - 4] then probe.pad_release(probe.BTN.CROSS) end
        if elapsed >= FRAMES then ctx.request_quit = true end
    end,
})
