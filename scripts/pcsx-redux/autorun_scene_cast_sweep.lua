-- autorun_scene_cast_sweep.lua
--
-- The retail side of the scene-cast sweep (scripts/ci/npc-casts.py): enter a
-- list of field scenes, each on another save's story, through retail's own
-- scene change, and save a state of each once its cast stands.
--
-- The start state is one held press away from a scene change. The probe walks
-- it to the vsync the change is posted on (`FUN_8001FD44` has named the
-- destination and spawned the streaming actor `FUN_80021934`), keeps that
-- instant as its own checkpoint, and enters every cast from it: the
-- destination's name and raw index (the name table at `0x80088758`), the
-- entry operand and the live game state are written over the posted ones, so
-- the actor streams the named scene's bundle and hands over to MAIN INIT as
-- it does behind a door. Nothing after that is touched. Poll-only.
--
-- Env: LEGAIA_SSTATE, LEGAIA_OUT_DIR,
--      LEGAIA_CASTS       a file of `<name> <scene> <x> <z> <window>` lines;
--                         the window is a raw live-game-state block, the
--                         `0x80084140` bytes of another state.
--      LEGAIA_WALK        the pad direction that leaves (default UP).
--      LEGAIA_STAND       vsyncs of the entered scene ahead of the save
--                         (default 90).
--      LEGAIA_ENTER_MAX   vsyncs an entry may take (default 1500).
--
-- Outputs: `<name>.sstate` for each scene entered (raw), `casts.log`.
package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local env    = require("probe.env")
local mem    = require("probe.mem")
local pad    = require("probe.pad")
local sstate = require("probe.sstate")

local GAME_MODE, SCENE, PLAYER_PTR = 0x8007B83C, 0x8007050C, 0x8007C364
local ACTIVE, PREVIOUS, STAGED = 0x80084548, 0x80084558, 0x800915C8
local INDEX, DEST_INDEX, DEV_INDEX = 0x80084540, 0x8007B768, 0x8007B9A0
local NAME_TABLE, NAME_ROWS = 0x80088758, 0x96
local ENTRY_X, ENTRY_Z, ENTRY_DIR = 0x80073EF4, 0x80073EF8, 0x80073EFC
local WINDOW = 0x80084140
-- `gp[+0x2D2]` start, `+0x2D4` end, `+0x2D6` length (docs/subsystems/inventory.md).
local BAG_WINDOW = 0x8007B5EA
local KEEP_FROM, KEEP_TO = 0x400, 0x428 -- the scene index and name buffers

local OUT = env.getenv("LEGAIA_OUT_DIR", "captures/npc-casts")
local START = env.getenv("LEGAIA_SSTATE", "")
local WALK = env.getenv("LEGAIA_WALK", "UP")
local STAND = tonumber(env.getenv("LEGAIA_STAND", "90"))
local ENTER_MAX = tonumber(env.getenv("LEGAIA_ENTER_MAX", "1500"))
local CHECKPOINT = OUT .. "/_checkpoint.sstate"

local LOG = assert(io.open(OUT .. "/casts.log", "w"))
local function log(s) PCSX.log("[casts] " .. s); LOG:write(s .. "\n"); LOG:flush() end
local CASTS = {}
for line in io.lines(env.getenv("LEGAIA_CASTS", "")) do
    local n, s, x, z, w = line:match("^(%S+) (%S+) (%-?%d+) (%-?%d+) (%S+)$")
    if n then CASTS[#CASTS + 1] = { name = n, scene = s, x = tonumber(x), z = tonumber(z), window = w } end
end

local function read_name(a)
    local s = ""
    for i = 0, 11 do
        local b = mem.read_u8(a + i)
        if not b or b < 0x21 or b > 0x7e then break end
        s = s .. string.char(b)
    end
    return s
end
local function write_name(a, s)
    for i = 1, #s do mem.write_u8(a + i - 1, s:byte(i)) end
    mem.write_u8(a + #s, 0)
end
local function raw_index(name)
    for i = 0, NAME_ROWS - 1 do
        local a = NAME_TABLE + 16 * i
        if read_name(a) == name then return mem.read_u16(a + 12) end
    end
end

local phase, v, ci, cur, from, stood = "boot", 0, 0, nil, nil, 0
local function next_cast()
    ci = ci + 1
    cur = CASTS[ci]
    if not cur then log("done"); LOG:close(); PCSX.quit(0); return end
    local f = assert(io.open(cur.window, "rb"))
    cur.bytes = f:read("*a"); f:close()
    assert(sstate.load(CHECKPOINT))
    phase, v, stood = "post", 0, 0
end
local function finish(why)
    log(string.format("%s %s vsync %d", cur.name, why, v))
    cur.bytes = nil
    next_cast()
end
local function write_window()
    local b = cur.bytes
    for i = 0, #b - 1 do
        if i < KEEP_FROM or i >= KEEP_TO then mem.write_u8(WINDOW + i, b:byte(i + 1)) end
    end
    -- The bag's window goes with the party (`FUN_8004313C`'s pick), or an item
    -- test of the scene searches the half the starting state's party had.
    local members, solo = b:byte(0x455), b:byte(0x459)
    if members and members > 0 then
        local whole = members > 1 or math.floor(b:byte(0x161B) / 8) % 2 == 1
        local from = (not whole and solo ~= 0) and 128 or 0
        local len = whole and 256 or 128
        mem.write_u16(BAG_WINDOW, from)
        mem.write_u16(BAG_WINDOW + 2, from + len)
        mem.write_u16(BAG_WINDOW + 4, len)
    end
end
local function write_destination()
    local index = raw_index(cur.scene)
    if not index then return false end
    write_name(SCENE, cur.scene)
    write_name(STAGED, cur.scene)
    write_name(ACTIVE, cur.scene)
    mem.write_u32(DEST_INDEX, index)
    mem.write_u32(DEV_INDEX, index)
    mem.write_u32(INDEX, index)
    mem.write_u32(ENTRY_X, cur.x % 0x100000000)
    mem.write_u32(ENTRY_Z, cur.z % 0x100000000)
    mem.write_u32(ENTRY_DIR, 0)
    return true
end

local function on_vsync()
    v = v + 1
    local mode = (mem.read_u32(GAME_MODE) or 0) % 256
    if phase == "boot" then
        if v == 3 then
            if not sstate.load(START) then PCSX.quit(1); return end
            phase, v = "walk", 0
        end
    elseif phase == "walk" then
        from = from or read_name(SCENE)
        if v == 2 then pad.force(pad.BTN[WALK]) end
        if read_name(SCENE) ~= from then
            pad.release(pad.BTN[WALK])
            log(string.format("checkpoint at vsync %d, %s -> %s", v, from, read_name(SCENE)))
            assert(sstate.save(CHECKPOINT))
            phase, v = "written", 0
        elseif v > 900 then
            log("no scene change"); PCSX.quit(1)
        end
    elseif phase == "written" then
        -- The file lands behind the call: it is read back once it is whole.
        if v == 60 then next_cast() end
    elseif phase == "post" then
        -- The parked scene runs on until the hand-over, and its scripts still
        -- write flags: the state is written on every vsync up to MAIN INIT.
        if v == 1 and not write_destination() then return finish("no such scene") end
        if mode == 3 then write_window() else phase = "enter" end
        if v > ENTER_MAX then return finish("no hand-over") end
    elseif phase == "enter" then
        if mode == 3 and mem.in_ram(mem.read_u32(PLAYER_PTR)) then
            stood = stood + 1
            if stood >= STAND then
                if read_name(SCENE) ~= cur.scene then return finish("left for " .. read_name(SCENE)) end
                sstate.save(OUT .. "/" .. cur.name .. ".sstate")
                return finish("ok")
            end
        end
        if v > ENTER_MAX then return finish(string.format("stuck in mode %d", mode)) end
    end
end
PROBE_LISTENER_ANCHORS = PROBE_LISTENER_ANCHORS or {}
PROBE_LISTENER_ANCHORS[#PROBE_LISTENER_ANCHORS + 1] = PCSX.Events.createEventListener("GPU::Vsync", on_vsync)
