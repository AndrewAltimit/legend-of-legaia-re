-- autorun_bind_pass.lua
--
-- Which pass first draws a clip an `A2 <id> <clip>` ExecMove binds. Logs, in
-- order, the A2 arm's own clip-driver call (`jal 0x800204F8` at 0x801DEAB4,
-- a0 = actor), the clip driver's entry (0x800204F8, a0) and epilogue
-- (0x80020730, s0), the pose read (0x8001BAC0 in FUN_8001B964, s0) and
-- DrawOTag (0x80058704), for the flats in LEGAIA_WATCH_FLATS (actor +0x50)
-- plus every actor an A2 binds. Each line carries the requested / bound clip
-- (+0x5C / +0x5E), the cursor +0x68, the control word +0x62, the bound clip
-- pointer +0x4C and the frame step DAT_1F800393; `p<N>` counts DrawOTags.
--
--   timeout --kill-after=30s 500s bash scripts/pcsx-redux/run_probe.sh \
--       --headless --lua scripts/pcsx-redux/autorun_bind_pass.lua \
--       --scenario urudre2_dark_floor --frames 600
--
-- Output: LEGAIA_OUT (default <out>/bind_pass.log). Cursor integers and
-- addresses only.
package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local probe = require("probe")
local SS = probe.getenv("LEGAIA_SSTATE", "")
local OUT = probe.getenv("LEGAIA_OUT", probe.out_path("bind_pass.log"))
local WATCH = probe.getenv("LEGAIA_WATCH_FLATS", "37,40")
local fh = io.open(OUT, "w")
local function tou32(v) v = tonumber(v) or 0; if v < 0 then v = v + 0x100000000 end; return v end
local function u16(a) return probe.mem.read_u16(a) or -1 end
local function s16(a) local v = u16(a); if v >= 0x8000 then v = v - 0x10000 end; return v end
local function u32(a) return probe.mem.read_u32(a) or 0 end
local watched = {}
for f in string.gmatch(WATCH, "%d+") do watched[tonumber(f)] = true end
local wact = {}
local pass = 0
local function is_w(a)
    if not probe.in_ram(a + 0x70) then return false end
    if wact[a] then return true end
    local flat = u16(a + 0x50)
    if watched[flat] then wact[a] = true return true end
    return false
end
local function st(a)
    return string.format("flat=%d id5c=%d id5e=%d cur=%d ctl=%04X clip=%08X kind56=%d step=%d",
        u16(a + 0x50), s16(a + 0x5C), s16(a + 0x5E), s16(a + 0x68), u16(a + 0x62),
        u32(a + 0x4C), u16(a + 0x56), probe.mem.read_scratch_u8(0x1F800393) or -1)
end
local function w(s) fh:write(string.format("p%d %s\n", pass, s)); fh:flush() end
probe.run({
    sstate = SS,
    capture_frames = probe.getenv_num("LEGAIA_FRAMES", 400),
    on_arm = function()
        probe.arm_breakpoint(0x801DEAB4, "Exec", 4, "a2_bind", function()
            local a = tou32(PCSX.getRegisters().GPR.n.a0)
            wact[a] = true
            w("A2 " .. string.format("%08X ", a) .. st(a))
        end)
        probe.arm_breakpoint(0x800204F8, "Exec", 4, "tick_in", function()
            local n = PCSX.getRegisters().GPR.n
            local a = tou32(n.a0)
            if is_w(a) then w(string.format("TIN %08X ra=%08X ", a, tou32(n.ra)) .. st(a)) end
        end)
        probe.arm_breakpoint(0x80020730, "Exec", 4, "tick_out", function()
            local a = tou32(PCSX.getRegisters().GPR.n.s0)
            if is_w(a) then w(string.format("TOUT %08X ", a) .. st(a)) end
        end)
        probe.arm_breakpoint(0x8001BAC0, "Exec", 4, "pose", function()
            local n = PCSX.getRegisters().GPR.n
            local a = tou32(n.s0)
            if is_w(a) then w(string.format("POSE %08X ", a) .. st(a)) end
        end)
        probe.arm_breakpoint(0x80058704, "Exec", 4, "drawotag", function()
            local n = PCSX.getRegisters().GPR.n
            w(string.format("DRAWOTAG a0=%08X ra=%08X", tou32(n.a0), tou32(n.ra)))
            pass = pass + 1
        end)
        return {}
    end,
    on_done = function() fh:close() end,
})
