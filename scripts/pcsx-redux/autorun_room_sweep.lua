-- autorun_room_sweep.lua
--
-- From one field state, go through a list of the scene's own doors, one after
-- another, and save a state with its displayed-frame sidecar where each lands:
-- the rooms and far screens of a map that its free-run capture does not show.
-- The state is reloaded before every door, so the visits do not affect one
-- another. The door's record or map trigger runs as the disc wrote it (its
-- clear colour, tints, camera zone and landing); only the walk to it is
-- skipped. The player first stands a tile beside the door while the scene's
-- system record runs that region's arm: some arms install no floor ladder and
-- keep the one before, so a player poked from a far region straight onto the
-- door lands with a ladder no walk brings there. Then he stands on the door,
-- and where that does not carry him he walks into it from each side. A state
-- saved here must say in its scenario that it was reached by a position poke.
-- docs/tooling/capture-coverage.md, "Rooms of a scene".
--
-- Env: LEGAIA_SSTATE, LEGAIA_OUT_DIR,
--      LEGAIA_DOORS   `name:src_x:src_z:land_x:land_z;...` in world units
--      LEGAIA_SETTLE  vsyncs of free field after the landing (default 120)
--      LEGAIA_BESIDE  vsyncs beside the door before it (default 60)
--      LEGAIA_DISPLAYED_SIDECAR=1 for the sidecars, whose breakpoints need the
--                     interpreter (no --fast)
--
-- Output: `<name>.rawsstate` and its `.displayed.csv` per landing, and
-- `rooms.log` (SAVED / REFUSED / LEFT, the player and the scene).
package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local env       = require("probe.env")
local mem       = require("probe.mem")
local pad       = require("probe.pad")
local sstate    = require("probe.sstate")
local displayed = require("probe.displayed")

local PLAYER_PTR, FIELD_CTL = 0x8007C364, 0x801C6EA4
local GAME_MODE, SCENE, PAGER = 0x8007B83C, 0x8007050C, 0x801F2734
local CROSS = pad.BTN.CROSS
local START = env.getenv("LEGAIA_SSTATE", "")
local OUT = env.getenv("LEGAIA_OUT_DIR", ".")
local SETTLE = tonumber(env.getenv("LEGAIA_SETTLE", "120"))
local BESIDE = tonumber(env.getenv("LEGAIA_BESIDE", "60"))
local HOLD, WALK = 60, 24 -- vsyncs on the door, and per side and pad line
local GIVE_UP = 1500 -- vsyncs an arrival may take to hand the field back

local doors = {}
for n, a, b, c, d in string.gmatch(env.getenv("LEGAIA_DOORS", ""), "([%w_]+):(%-?%d+):(%-?%d+):(%-?%d+):(%-?%d+)") do
    doors[#doors + 1] = { name = n, x = tonumber(a), z = tonumber(b), lx = tonumber(c), lz = tonumber(d) }
end

local LOG = assert(io.open(OUT .. "/rooms.log", "w"))
local function log(s) PCSX.log("[rooms] " .. s); LOG:write(s .. "\n"); LOG:flush() end

local function s16(v) v = v or 0; if v >= 0x8000 then v = v - 0x10000 end; return v end
local function ok_ptr(p) return p ~= nil and p >= 0x80000000 and p < 0x80200000 end
local function player()
    local p = mem.read_u32(PLAYER_PTR)
    if not ok_ptr(p) then return nil end
    return p, s16(mem.read_u16(p + 0x14)), s16(mem.read_u16(p + 0x18))
end
local function scene()
    local out = {}
    for i = 0, 7 do
        local b = mem.read_u8(SCENE + i)
        if b == nil or b < 0x20 or b >= 0x7F then break end
        out[#out + 1] = string.char(b)
    end
    return table.concat(out)
end
local function busy()
    local c = mem.read_u32(FIELD_CTL)
    return (mem.read_u8(GAME_MODE) or 0) ~= 3
        or (ok_ptr(c) and (mem.read_u8(c + 0x62) or 0) ~= 0)
        or (mem.read_u32(PAGER) or 0) == 0x19
end

local SIDES = { { 128, 0 }, { -128, 0 }, { 0, 128 }, { 0, -128 } }
local LINES = { pad.BTN.UP, pad.BTN.RIGHT, pad.BTN.DOWN, pad.BTN.LEFT }
local function put(p, x, z)
    mem.write_u16(p + 0x14, x % 0x10000)
    mem.write_u16(p + 0x18, z % 0x10000)
end
-- The first neighbour tile of the door that is no trigger tile itself
-- (`cell & 0x600`, the crossing's own test at 0x801D2140).
local function beside(d)
    local map = mem.read_scratch_u32(0x1F8003EC)
    for _, s in ipairs(SIDES) do
        local x, z = d.x + s[1], d.z + s[2]
        local tx, tz = math.floor(x / 128), math.floor(z / 128)
        if ok_ptr(map) and tx >= 0 and tx < 128 and tz >= 0 and tz < 128 then
            local cell = mem.read_u16(map + 0x8000 + (tz * 128 + tx) * 2) or 0
            if math.floor(cell / 0x200) % 4 == 0 then return x, z end
        end
    end
    return d.x + 128, d.z
end
local held = nil
local function hold(b)
    if held and held ~= b then pad.release(held) end
    if b then pad.force(b) end
    held = b
end

local at, v, home, landed, free = 0, 0, nil, nil, 0

local function next_door()
    at, v, landed, free = at + 1, 0, nil, 0
    pad.release(CROSS)
    hold(nil)
    if at > #doors then log("DONE"); LOG:close(); PCSX.quit(0); return end
    if not sstate.load(START) then log("FATAL no state"); PCSX.quit(1) end
end

local boot = 0
local function on_vsync()
    if boot < 3 then
        boot = boot + 1
        if boot < 3 then return end
        if env.getenv("LEGAIA_DISPLAYED_SIDECAR", "") == "1" then displayed.arm() end
        next_door()
        return
    end
    if at > #doors then return end
    v = v + 1
    if v < 4 then return end
    home = home or scene()
    local d = doors[at]
    local p, x, z = player()
    if scene() ~= home then log("LEFT " .. d.name .. " to " .. scene()); next_door(); return end
    if v > GIVE_UP then log("STUCK " .. d.name); next_door(); return end
    if not p then return end
    if not landed then
        if math.abs(x - d.lx) < 200 and math.abs(z - d.lz) < 200 and v > 6 then
            landed = v
            hold(nil)
            pad.release(CROSS)
            return
        end
        local k = v - 4
        if k < BESIDE then
            put(p, beside(d))
        elseif k < BESIDE + HOLD then
            put(p, d.x, d.z)
        else
            k = k - BESIDE - HOLD
            local leg = math.floor(k / WALK)
            if leg >= 16 then
                log(string.format("REFUSED %s at (%d,%d)", d.name, x, z)); next_door(); return
            end
            local s = SIDES[math.floor(leg / 4) + 1]
            if k % WALK == 0 then put(p, d.x + s[1], d.z + s[2]) end
            hold(LINES[leg % 4 + 1])
            -- A door that wants a press gets one on each line.
            if k % WALK == 12 then pad.force(CROSS) elseif k % WALK == 16 then pad.release(CROSS) end
        end
        return
    end
    if busy() then
        free = 0
        if v % 24 == 0 then pad.force(CROSS) elseif v % 24 == 6 then pad.release(CROSS) end
        return
    end
    pad.release(CROSS)
    free = free + 1
    if free >= SETTLE then
        sstate.save(OUT .. "/" .. d.name .. ".rawsstate")
        log(string.format("SAVED %s player=(%d,%d) after %d vsyncs", d.name, x, z, v))
        next_door()
    end
end

PROBE_LISTENER_ANCHORS = PROBE_LISTENER_ANCHORS or {}
PROBE_LISTENER_ANCHORS[#PROBE_LISTENER_ANCHORS + 1] = PCSX.Events.createEventListener("GPU::Vsync", on_vsync)
