-- autorun_record_card_film.lua
--
-- Put a partition-2 record's dialogue on the screen of a retail state that
-- stands in its scene, without playing the story up to it: call retail's own
-- record spawner `FUN_8003BDE0(x, z, record, gate)` from the field tick and,
-- when asked, start the spawned context part way through its bytecode. The
-- record, the field VM, the pager and the renderer are the disc's. The route
-- is not a player's, so a shot shows how retail DRAWS the box or card, not
-- when the story reaches it. Needs the interpreter (breakpoints).
--
-- Env: LEGAIA_SSTATE, LEGAIA_FRAMES, LEGAIA_OUT_DIR,
--      LEGAIA_RECORD       partition-2 record index (the spawner's a2).
--      LEGAIA_PC           bytecode offset to start at (hex, the `(+0x..)`
--                          column of `legaia-engine man-scripts
--                          --disasm-partition 2`); empty = the record's start.
--      LEGAIA_CALL_V       vsync of the call (default 30).
--      LEGAIA_CLEAR_FLAGS  comma list of system flags (hex) cleared first, for
--                          a record whose C1 gate has latched.
--      LEGAIA_SET_FLAGS    the same list, raised: a record whose C2 gate is
--                          not met yet.
--      LEGAIA_RETIRE       1 = raise the retire bit (`+0x10 |= 8`) of every
--                          record context already running (`+0x5C == -1`).
--      LEGAIA_DOOR         `INDEX:NAME`: rewrite the op-`0x3F` door at LEGAIA_PC
--                          to raw TOC index INDEX and scene NAME (the length of
--                          the name it carries), for a scene no state stands in.
--      LEGAIA_THEN         `V:RECORD:PC`: a second call at vsync V, once the
--                          door has let the player into that scene.
--      LEGAIA_CROSS_EVERY  tap Cross every N vsyncs (0 = never; a title card
--                          turns itself).
--      LEGAIA_SHOT_EVERY   vsyncs between shots (default 10).
--
-- Outputs: card_film.csv (pager state, automatic press, box register) and
-- shot_<v>.raw + .meta (scripts/pcsx-redux/raw2png.py).

package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local probe = require("probe")
local pad = require("probe.pad")

local FIELD_TICK = 0x8001698C
local SPAWN = 0x8003BDE0
local SPAWN_PC = 0x8003C074 -- `sh v1,0x9e(v0)`: the new context's start pc
local CTX_LIST = 0x8007C34C
local FLAG_BANK = 0x80085758
local BOX = 0x801C6EA4

local RECORD = probe.getenv_num("LEGAIA_RECORD", 0)
local PC = tonumber(probe.getenv("LEGAIA_PC", ""), 16)
local DOOR_I, DOOR_NAME = string.match(probe.getenv("LEGAIA_DOOR", ""), "^(%d+):(%w+)$")
local THEN_V, THEN_REC, THEN_PC = string.match(probe.getenv("LEGAIA_THEN", ""), "^(%d+):(%d+):(%x+)$")
local CALL_V = probe.getenv_num("LEGAIA_CALL_V", 30)
local RETIRE = probe.getenv_num("LEGAIA_RETIRE", 0) == 1
local CROSS = probe.getenv_num("LEGAIA_CROSS_EVERY", 0)
local EVERY = math.max(1, probe.getenv_num("LEGAIA_SHOT_EVERY", 10))

local stage, ra, now = 0, 0, 0
local saved = {}
local fh = assert(io.open(probe.out_path("card_film.csv"), "w"))
fh:write("vsync,pager,press,frame,x,y\n")

local function prepare()
    for _, set in ipairs({ false, true }) do
        local list = probe.getenv(set and "LEGAIA_SET_FLAGS" or "LEGAIA_CLEAR_FLAGS", "")
        for f in string.gmatch(list, "%x+") do
            local n = tonumber(f, 16)
            local a = FLAG_BANK + math.floor(n / 8)
            local mask = bit.rshift(0x80, n % 8)
            local was = probe.read_u8(a) or 0
            probe.write_u8(a, set and bit.bor(was, mask) or bit.band(was, bit.bnot(mask)))
        end
    end
    if not RETIRE then return end
    local node, left = probe.read_u32(CTX_LIST) or 0, 128
    while node >= 0x80000000 and node < 0x80200000 and left > 0 do
        if probe.read_u16(node + 0x5C) == 0xFFFF then
            probe.write_u32(node + 0x10, bit.bor(probe.read_u32(node + 0x10) or 0, 8))
            PCSX.log(string.format("[card] retired context 0x%08X", node))
        end
        node, left = probe.read_u32(node) or 0, left - 1
    end
end

-- `3F [u16 index][u8 name_len][name]`, in the live MAN buffer.
local function rewrite_door(at)
    local len = probe.read_u8(at + 3) or 0
    if probe.read_u8(at) ~= 0x3F or len ~= #DOOR_NAME then
        PCSX.log(string.format("[card] no %d-letter door at 0x%08X; left alone", #DOOR_NAME, at))
        return
    end
    probe.write_u8(at + 1, tonumber(DOOR_I) % 256)
    probe.write_u8(at + 2, math.floor(tonumber(DOOR_I) / 256))
    for i = 1, len do probe.write_u8(at + 3 + i, string.byte(string.upper(DOOR_NAME), i)) end
end

local function shot(v)
    local ok, ss = pcall(function() return PCSX.GPU.takeScreenShot() end)
    if not (ok and ss) then return end
    local base = probe.out_path(string.format("shot_%05d.raw", v))
    local h = assert(io.open(base, "wb")); h:write(tostring(ss.data)); h:close()
    local m = assert(io.open(base .. ".meta", "w"))
    m:write(string.format("width=%d\nheight=%d\nbpp=%d\n", tonumber(ss.width), tonumber(ss.height), 16))
    m:close()
end

probe.run({
    sstate = probe.getenv("LEGAIA_SSTATE", ""),
    capture_frames = probe.getenv_num("LEGAIA_FRAMES", 600),
    on_arm = function()
        local d = { addr = FIELD_TICK, name = "spawn_call", hits_ref = { n = 0 } }
        probe.arm_breakpoint(FIELD_TICK, "Exec", 4, d.name, function()
            local r = PCSX.getRegisters()
            local g = r.GPR.n
            if stage == 0 and now >= CALL_V then
                prepare()
                ra = bit.band(tonumber(g.ra), 0xFFFFFFFF)
                saved = { tonumber(g.a0), tonumber(g.a1), tonumber(g.a2), tonumber(g.a3) }
                g.ra, g.a0, g.a1, g.a2, g.a3 = FIELD_TICK, 0, 0, RECORD, 1
                r.pc = SPAWN
                stage = 1
                d.hits_ref.n = d.hits_ref.n + 1
                PCSX.log(string.format("[card] v%d: spawn P2[%d]", now, RECORD))
            elseif stage == 1 then
                g.ra, g.a0, g.a1, g.a2, g.a3 = ra, saved[1], saved[2], saved[3], saved[4]
                stage = 2
            end
        end)
        probe.arm_breakpoint(SPAWN_PC, "Exec", 4, "spawn_pc", function()
            local g = PCSX.getRegisters().GPR.n
            PCSX.log(string.format("[card] v%d: context 0x%08X, record pc 0x%X", now,
                bit.band(tonumber(g.v0), 0xFFFFFFFF), tonumber(g.v1)))
            if stage == 1 and PC then
                g.v1 = PC
                if DOOR_I then
                    rewrite_door(bit.band(tonumber(g.s2), 0xFFFFFFFF) + PC)
                    DOOR_I = nil
                end
            end
        end)
        return { d }
    end,
    on_capture = function(_, v)
        now = v
        if THEN_V and v == tonumber(THEN_V) then
            RECORD, PC, CALL_V, stage = tonumber(THEN_REC), tonumber(THEN_PC, 16), v, 0
        end
        if CROSS > 0 then
            if v % CROSS == 0 then pad.force(pad.BTN.CROSS)
            elseif v % CROSS == 4 then pad.release(pad.BTN.CROSS) end
        end
        local b = probe.read_u32(BOX) or 0
        if b >= 0x80000000 and b < 0x80200000 then
            fh:write(string.format("%d,%d,%d,%d,%d,%d\n", v, probe.read_u32(0x801F2734) or 0,
                probe.read_u16(0x80073F00) or 0, probe.read_u16(b + 0x10) or 0,
                probe.read_u16(b + 0x12) or 0, probe.read_u16(b + 0x14) or 0))
        end
        if v >= CALL_V and v % EVERY == 0 then shot(v) end
    end,
    on_done = function()
        if CROSS > 0 then pad.release(pad.BTN.CROSS) end
        fh:close()
    end,
})
