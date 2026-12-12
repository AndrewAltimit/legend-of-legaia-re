-- autorun_score_first_key.lua
--
-- Where the score's first key-on falls against the play flag's rise and the
-- walk film's once-a-vsync sample. Logs, each with the CPU cycle and the
-- probe's vsync count:
--   vs    the vsync sample (on_capture): the field-BGM sequence's play flags
--         (+0x98), read offset (+0x00 - +0x04) and the sounding score voice
--         records (0x801CDB50 + i * 0x36, +0x6 non-zero, owner +0x10 ~= 0x21),
--         as autorun_field_walk_film.lua reads them
--   calc  FUN_80062F98 entered (the libsnd calc), with the same flags/offset
--   kon   SpuSetKey(1, mask) FUN_8006B854
--
-- Run:
--   bash scripts/pcsx-redux/run_probe.sh --headless --scenario kor5_post_436_organic \
--       --lua scripts/pcsx-redux/autorun_score_first_key.lua --frames 40 --out-dir <dir>
package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local probe = require("probe")
local SSTATE = probe.getenv("LEGAIA_SSTATE", "")
local FRAMES = probe.getenv_num("LEGAIA_FRAMES", 60)
local csv = probe.csv_open(probe.out_path("score_first_key.csv"), "kind,frame,cycle,flags,off,mv,mask,ra")
local frame = 0
local function n32(v) return (tonumber(v) or 0) % 0x100000000 end
local function cycles() return tonumber(PCSX.getCPUCycles()) end
local function seq()
    local s = probe.read_u16(0x8007052C + 0xA) or 0
    local rec = probe.read_u32(0x801CD2C0 + (s % 32) * 4) or 0
    if rec == 0 then return -1, 0 end
    return probe.read_u32(rec + 0x98) or -1, (probe.read_u32(rec) or 0) - (probe.read_u32(rec + 4) or 0)
end
local function mv()
    local m = 0
    for i = 0, 23 do
        local r = 0x801CDB50 + i * 0x36
        if (probe.read_u16(r + 6) or 0) ~= 0 and (probe.read_u16(r + 0x10) or 0) ~= 0x21 then m = m + 2 ^ i end
    end
    return m
end
probe.run({
    sstate = SSTATE, capture_frames = FRAMES, boot_delay = 60, snapshot_every = 1000000,
    on_arm = function()
        probe.arm_breakpoint(0x80062F98, "Exec", 4, "calc", function()
            pcall(function()
                local f, o = seq()
                csv:row("calc,%d,%.0f,%d,%d,%06X,0,%08X", frame, cycles(), f, o, mv(), n32(PCSX.getRegisters().GPR.n.ra))
            end)
        end)
        probe.arm_breakpoint(0x8006B854, "Exec", 4, "kon", function()
            local r = PCSX.getRegisters()
            local mask = bit.band(n32(r.GPR.n.a1), 0xFFFFFF)
            if n32(r.GPR.n.a0) == 1 and mask ~= 0 then
                pcall(function() csv:row("kon,%d,%.0f,0,0,0,%06X,%08X", frame, cycles(), mask, n32(r.GPR.n.ra)) end)
            end
        end)
        return {}
    end,
    on_capture = function(ctx, elapsed)
        frame = elapsed
        local f, o = seq()
        pcall(function() csv:row("vs,%d,%.0f,%d,%d,%06X,0,0", frame, cycles(), f, o, mv()) end)
        if elapsed >= FRAMES then ctx.request_quit = true end
    end,
})
