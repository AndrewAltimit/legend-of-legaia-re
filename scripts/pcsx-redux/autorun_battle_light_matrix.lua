-- autorun_battle_light_matrix.lua
--
-- Which light matrix shades a battle body's light-source rows?
--
-- The battle body draw `FUN_80048A08` loads the rotation and translation and
-- no light matrix, yet a body or weapon part with TMD flags `0x10..0x17` goes
-- to the lit leaves of `FUN_80043390` (kinds 8..11). This probe logs, in the
-- order they run within a frame, every load of GTE control registers 8..12
-- and every entry of the four lit leaves, with the registers they read.
--
-- Sites:
--   0x8001E0FC  the mode initialiser FUN_8001DCF8, behind its SetLightMatrix
--   0x80017300  the field's frame build FUN_800172C0, behind its SetLightMatrix
--   0x80026FE8  the other modes' frame build FUN_80026F50, behind its
--               SetRotMatrix (it loads no light matrix)
--   0x8001B36C  FUN_8001ADA4, behind its inline light load (or past the skip
--               of an object without normals; the row says which by the regs)
--   0x8004409C / 0x8004423C / 0x80044434 / 0x800445B0   the lit leaves
--   0x80048A08  the battle body draw's entry (a0 = node)
--
-- Env vars: LEGAIA_SSTATE, LEGAIA_FRAMES (default 120), LEGAIA_MAX_ROWS
-- (default 4000), LEGAIA_OUT. A lit leaf logs its first LEGAIA_LEAF_CAP
-- entries a vsync (default 6). LEGAIA_WARP_BTN (UP / DOWN / LEFT / RIGHT)
-- holds a direction, for a run from the field into a fight; a site whose
-- registers repeat its last row is counted and not written.
--
-- Output: light_matrix.csv

package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local probe = require("probe")

local FRAMES   = probe.getenv_num("LEGAIA_FRAMES", 120)
local MAX_ROWS = probe.getenv_num("LEGAIA_MAX_ROWS", 4000)
local LEAF_CAP = probe.getenv_num("LEGAIA_LEAF_CAP", 6)
local OUT_PATH = probe.out_path("light_matrix.csv")
local SSTATE   = probe.getenv("LEGAIA_SSTATE",
    os.getenv("HOME") .. "/Tools/pcsx-redux/SCUS94254.sstate1")

local SITES = {
    { name = "init",  addr = 0x8001E0FC },
    { name = "field", addr = 0x80017300 },
    { name = "view",  addr = 0x80026FE8 },
    { name = "node",  addr = 0x8001B36C },
    { name = "body",  addr = 0x80048A08 },
    { name = "leaf8",  addr = 0x8004409C, leaf = true },
    { name = "leaf9",  addr = 0x8004423C, leaf = true },
    { name = "leaf10", addr = 0x80044434, leaf = true },
    { name = "leaf11", addr = 0x800445B0, leaf = true },
}

local function n32(v) return bit.band(tonumber(v) or 0, 0xFFFFFFFF) end
local function hex(v) return bit.tohex(n32(v)) end

local csv = probe.csv_open(OUT_PATH,
    "vsync,site,a0,a1,a2,s0,ra,l0,l1,l2,l3,l4,bk0,bk1,bk2,lc0,lc1,lc2,lc3,lc4,"
    .. "ang_790,ang_794,light_780,light_784,back_788,rgbc,hits")

local rows, vsync = 0, 0
local last = {}
local HOLD = probe.BTN[probe.getenv("LEGAIA_WARP_BTN", "NONE")]
local leaf_hits, totals = {}, {}

local function log_site(site)
    totals[site.name] = (totals[site.name] or 0) + 1
    if site.leaf then
        leaf_hits[site.name] = (leaf_hits[site.name] or 0) + 1
        if leaf_hits[site.name] > LEAF_CAP then return end
    end
    if rows >= MAX_ROWS then return end
    local r = PCSX.getRegisters()
    local g = r.GPR.n
    local c = r.CP2C.r
    local t = { tostring(vsync), site.name, hex(g.a0), hex(g.a1), hex(g.a2),
        hex(g.s0), hex(g.ra) }
    for i = 8, 20 do t[#t + 1] = hex(c[i]) end
    local key = table.concat(t, ",", 8, 12)
    if not site.leaf and last[site.name] == key then return end
    last[site.name] = key
    rows = rows + 1
    for _, a in ipairs({ 0x8007B790, 0x8007B794, 0x8007B780, 0x8007B784,
        0x8007B788 }) do
        t[#t + 1] = hex(probe.read_u32(a))
    end
    t[#t + 1] = hex(r.CP2D.r[6])
    t[#t + 1] = tostring(totals[site.name])
    csv:row("%s", table.concat(t, ","))
end

probe.run({
    sstate         = SSTATE,
    capture_frames = FRAMES,
    on_arm = function()
        for _, s in ipairs(SITES) do
            probe.arm_breakpoint(s.addr, "Exec", 4, s.name,
                function() log_site(s) end)
        end
        return {}
    end,
    on_capture = function(ctx, elapsed)
        vsync = elapsed
        leaf_hits = {}
        if HOLD then probe.pad_force(HOLD) end
        if rows >= MAX_ROWS then ctx.request_quit = true end
    end,
    on_done = function()
        csv:close()
        local t = {}
        for k, v in pairs(totals) do t[#t + 1] = k .. "=" .. v end
        table.sort(t)
        PCSX.log("[battle_light] rows=" .. rows .. " " .. table.concat(t, " "))
    end,
})
