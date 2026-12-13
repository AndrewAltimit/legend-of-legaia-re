-- autorun_hud_glide_film.lua
--
-- Film the battle command HUD's surface glides: load a battle save state,
-- drive the pad from a schedule, and each vsync write the menu SM's flow
-- byte, the frame step and every live record of the glide table, beside a
-- screenshot. The retail half of a frame-by-frame compare against
-- play-window's `--screenshot-every 1` with `LEGAIA_DIAG_HUD_GLIDE=1`
-- (docs/subsystems/battle-hud/step-glides.md#every-steps-glide).
--
-- The glide table is the stepper FUN_801D9BBC's: slot k at
-- ctx[+0x11B4 + 0xC*k] = [total][elapsed][-][flag][target x][target y]
-- [start x][start y] (u8 x4, s16 x4), its text actor at ctx[+0x1074 + 4*k]
-- with the drawn seat at actor +0x0A / +0x0C (0x801D9BBC..0x801D9D20). A
-- slot whose total reads 0 is retired.
--
-- Poll-only (no breakpoints) - safe to run --fast.
--
-- Env:
--   LEGAIA_SSTATE      save state (or --scenario on the runner)
--   LEGAIA_FRAMES      vsyncs to film after load (default 900)
--   LEGAIA_PAD_SCRIPT  comma-separated `V:BTN` (tap, held 4 vsyncs) or
--                      `A-B:BTN`, vsyncs from the load (probe.BTN names)
--   LEGAIA_SHOT_EVERY  vsyncs between screenshots (default 1; 0 = none)
--
-- Output: glide.csv (one row per vsync: el, flow, step, then
-- slot:total:elapsed:x:y:tx:ty:sx:sy for each live slot) and
-- shot_<vsync>.raw (+ .raw.meta); convert with raw2png.py.

package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local probe = require("probe")

local SSTATE = probe.getenv("LEGAIA_SSTATE", "")
local FRAMES = probe.getenv_num("LEGAIA_FRAMES", 900)
local EVERY = probe.getenv_num("LEGAIA_SHOT_EVERY", 1)
local SCRIPT = probe.getenv("LEGAIA_PAD_SCRIPT", "")
local CTX_PTR = 0x8007BD24
local SLOTS = 0x20

local spans = {}
for item in string.gmatch(SCRIPT, "[^,]+") do
    local a, b, name = string.match(item, "^%s*(%d+)-(%d+):(%a+)%s*$")
    if a == nil then
        a, name = string.match(item, "^%s*(%d+):(%a+)%s*$")
        if a ~= nil then b = tonumber(a) + 4 end
    end
    local btn = name and probe.BTN[string.upper(name)]
    if a ~= nil and btn ~= nil then
        spans[#spans + 1] = { from = tonumber(a), to = tonumber(b), btn = btn }
    end
end

local function s16(v) if v >= 0x8000 then return v - 0x10000 end return v end

local function screenshot(stem)
    local ok, ss = pcall(PCSX.GPU.takeScreenShot)
    if not ok or ss == nil then return end
    local fh = io.open(probe.out_path(stem .. ".raw"), "wb")
    if fh == nil then return end
    fh:write(tostring(ss.data)); fh:close()
    local mh = io.open(probe.out_path(stem .. ".raw.meta"), "w")
    if mh then
        mh:write(string.format("width=%d\nheight=%d\nbpp=%d\n",
            ss.width or 320, ss.height or 240,
            (ss.bpp == "BPP_24") and 24 or 16))
        mh:close()
    end
end

local held = {}
local out = nil

probe.run({
    sstate = SSTATE,
    capture_frames = FRAMES,
    on_arm = function()
        probe.env.write_manifest("autorun_hud_glide_film.lua",
            { sstate = SSTATE, frames = FRAMES, pad = SCRIPT, every = EVERY })
        out = io.open(probe.out_path("glide.csv"), "w")
        return {}
    end,
    on_capture = function(_, el)
        local want = {}
        for _, s in ipairs(spans) do
            if el >= s.from and el < s.to then want[s.btn] = true end
        end
        for btn, _ in pairs(held) do
            if not want[btn] then probe.pad_release(btn); held[btn] = nil end
        end
        for btn, _ in pairs(want) do
            if not held[btn] then probe.pad_force(btn); held[btn] = true end
        end
        local ctx = probe.read_u32(CTX_PTR)
        local row = { tostring(el) }
        if ctx ~= nil and probe.in_ram(ctx) then
            row[#row + 1] = string.format("%02x", probe.read_u8(ctx + 6))
            row[#row + 1] = tostring(probe.read_scratch_u8(0x1F800393))
            for k = 0, SLOTS - 1 do
                local slot = ctx + 0x11B4 + 0xC * k
                local total = probe.read_u8(slot)
                local actor = probe.read_u32(ctx + 0x1074 + 4 * k)
                if total ~= 0 and actor ~= nil and probe.in_ram(actor) then
                    row[#row + 1] = string.format("%d:%d:%d:%d:%d:%d:%d:%d:%d", k,
                        total, probe.read_u8(slot + 1),
                        s16(probe.read_u16(actor + 0xA)), s16(probe.read_u16(actor + 0xC)),
                        s16(probe.read_u16(slot + 4)), s16(probe.read_u16(slot + 6)),
                        s16(probe.read_u16(slot + 8)), s16(probe.read_u16(slot + 0xA)))
                end
            end
        end
        if out then out:write(table.concat(row, ",") .. "\n"); out:flush() end
        if EVERY > 0 and el % EVERY == 0 then
            screenshot(string.format("shot_%05d", el))
        end
    end,
})
