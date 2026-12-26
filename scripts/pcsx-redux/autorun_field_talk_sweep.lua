-- autorun_field_talk_sweep.lua
--
-- The retail side of the NPC talk sweep (scripts/ci/npc-talks.py): from one
-- field state, talk to a list of placements, one after another, and log the
-- player, the dialogue words and every placement's heading, position and
-- clip through each talk. The state is reloaded before every attempt, so
-- the talks do not affect one another. Poll-only.
--
-- The player is stood by a poke (position `+0x14` / `+0x18`, heading `+0x26`):
-- beside the placement early, so the camera and the visibility cull settle
-- there, and again just before the press, because a wanderer may have walked
-- on. With it go the two inputs of the visibility cull (`FUN_801D79E8`),
-- because the interact probe skips a culled actor: the walk-region box
-- `0x1F800384..87`, which only a landing latches, opens to the whole map,
-- and the camera's focus pair `0x80089118` / `0x80089120` stands on the
-- player. Both pokes are written to the talk's `poke` file, which the
-- engine side replays. Everything after the press is the game's own.
--
-- A press lands a vsync past the opening of a game frame. One set on the
-- opening vsync races the pad's serial read against the frame's own read of
-- the buffer, and reaches that frame or the next as the frame's load falls.
-- 25 vsyncs behind a page's change of state keeps the same distance at frame
-- steps 2, 3 and 4.
--
-- Env: LEGAIA_SSTATE, LEGAIA_OUT_DIR,
--      LEGAIA_TALKS       `flat;flat;...`, the placements' `+0x50`.
--      LEGAIA_PAGE_AFTER  Cross once a page or picker has stood this many
--                         vsyncs (default 25), for four vsyncs.
--      LEGAIA_TALK_MAX    vsyncs a talk may run (default 900).
--      LEGAIA_TALK_TAIL   vsyncs logged past its end (default 90).
--      LEGAIA_TALK_BLOCK  `1`: no talk. The player is stood once in each
--                         placement's way, `BLOCK_AHEAD` units along its heading,
--                         left there, then held into it by the pad
--                         (scripts/ci/npc-blocks.py). The `poke` file's second
--                         line is that hold, `A-B:BTN`.
--
-- Outputs, per talk that opened: `<flat>.p.csv` (one row a vsync),
-- `<flat>.a.csv` (a placement's row whenever it changes), `<flat>.poke`
-- (`V:X:Z:H` entries, the press's vsync, the flat whose record ran), and one line in
-- `talks.log`.
package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local env    = require("probe.env")
local mem    = require("probe.mem")
local pad    = require("probe.pad")
local sstate = require("probe.sstate")
local ffi    = require("ffi")

local PLAYER_PTR, FIELD_CTL = 0x8007C364, 0x801C6EA4
local GAME_MODE, SCENE, PAGER = 0x8007B83C, 0x8007050C, 0x801F2734
local FIELD_TICK, FOCUS_X, FOCUS_Z = 0x8003BC08, 0x80089118, 0x80089120
local POKE_1, POKE_2, PRESS_FROM = 8, 48, 49
local RING_CURSOR = 0x8007B758 -- the frame pacer's: moves as a game frame opens
local RING = 0x80084098 -- its sixteen frame times, in hblanks
local BLOCK_AHEAD, HOLD_FROM, HOLD_TO, BLOCK_END = 112, 260, 380, 480
local OPEN_BY = 40 -- vsyncs past the press a talk has to open in

local OUT = env.getenv("LEGAIA_OUT_DIR", "captures/npc-talks")
local START = env.getenv("LEGAIA_SSTATE", "")
local PAGE_AFTER = tonumber(env.getenv("LEGAIA_PAGE_AFTER", "25"))
local TALK_MAX = tonumber(env.getenv("LEGAIA_TALK_MAX", "900"))
local TAIL = tonumber(env.getenv("LEGAIA_TALK_TAIL", "90"))
local SCRATCH = ffi.cast("uint8_t*", PCSX.getScratchPtr())
local BLOCK = env.getenv("LEGAIA_TALK_BLOCK", "") == "1"
local TALKS = {}
for f in string.gmatch(env.getenv("LEGAIA_TALKS", ""), "%d+") do TALKS[#TALKS + 1] = tonumber(f) end

local LOG = assert(io.open(OUT .. "/talks.log", "w"))
local function log(s) PCSX.log("[talks] " .. s); LOG:write(s .. "\n"); LOG:flush() end
local function s16(a) local v = mem.read_u16(a) or 0; return v >= 0x8000 and v - 0x10000 or v end
local function each_actor(fn)
    local seen = {}
    local player = mem.read_u32(PLAYER_PTR)
    for k = 0, 8 do
        local n, c = mem.read_u32(0x8007C34C + 4 * k), 0
        while mem.in_ram(n) and c < 512 and not seen[n] do
            seen[n] = true; c = c + 1
            if n ~= player and mem.read_u32(n + 0x0C) == FIELD_TICK then fn(n, mem.read_u16(n + 0x50)) end
            n = mem.read_u32(n)
        end
    end
end
local function actor(flat)
    local hit
    each_actor(function(n, f) if f == flat and not hit then hit = n end end)
    return hit
end
local function scene()
    local s = ""
    for i = 0, 7 do
        local b = mem.read_u8(SCENE + i)
        if not b or b < 0x21 or b > 0x7e then break end
        s = s .. string.char(b)
    end
    return s
end

-- The four sides a talk is tried from: the offset from the placement and the
-- heading back at it (retail's space: `0` is -Z, `0x400` is -X).
local SIDES = { { 0, -104, 0x800 }, { 104, 0, 0x400 }, { 0, 104, 0x000 }, { -104, 0, 0xC00 } }

local ti, side, v, pokes = 1, 0, nil, {}
local press, ring
-- The whole map, or `LEGAIA_TALK_REGION` tiles either side of the player: a
-- few scenes (`kor3`) hang once every cell of the map is drawn.
local REGION = tonumber(os.getenv("LEGAIA_TALK_REGION") or "")
local box = { 0, 0, 0x7F, 0x7F }
local box_due = false
local function open_box()
    for i, b in ipairs(box) do SCRATCH[0x384 + i - 1] = b end
    box_due = true
end
-- The ground pass keeps the box's low corner in registers while it draws and
-- writes it back at its tail (`FUN_801F76F4`), so a poke from a vsync inside
-- the pass is undone. The pad controller's entry is outside it.
-- A breakpoint takes the interpreter; on the recompiler (`--fast`) the box is
-- written again on each vsync until two game frames have opened on it.
local POLLED = env.getenv("LEGAIA_CORE", "") == "dynarec"
if not POLLED then
    PROBE_BP = PCSX.addBreakpoint(0x801D01B0, "Exec", 4, "talk box", function()
        if not box_due then return end
        for i, b in ipairs(box) do SCRATCH[0x384 + i - 1] = b end
        box_due = false
    end)
end
local box_frames = 0
local function hold_box(frame_opened)
    if not POLLED or not box_due then return end
    local undone = false
    for i, b in ipairs(box) do
        if SCRATCH[0x384 + i - 1] ~= b then
            undone = true
            SCRATCH[0x384 + i - 1] = b
        end
    end
    if undone then box_frames = 0 elseif frame_opened then box_frames = box_frames + 1 end
    if box_frames == 2 then box_due, box_frames = false, 0 end
end
local pf, af, last, opened, closed_at, page_state, stood, scene0
local held = false
local function cross(on)
    if on and not held then pad.force(pad.BTN.CROSS) end
    if not on and held then pad.release(pad.BTN.CROSS) end
    held = on
end
local function begin()
    cross(false)
    if pf then pf:close(); af:close(); pf = nil end
    if ti > #TALKS then log("done"); LOG:close(); PCSX.quit(0); return end
    if not sstate.load(START) then PCSX.quit(1); return end
    press, ring, box_due, box_frames = nil, nil, false, 0
    v, pokes, last, opened, closed_at, page_state, stood, scene0 = 0, {}, {}, nil, nil, 1, 0, nil
    pf = assert(io.open(string.format("%s/%d.p.csv", OUT, TALKS[ti]), "w"))
    pf:write("vsync,x,y,z,heading,clip,talk,pager,mode,scene,rng,step,ring_cur,frame_cost\n")
    af = assert(io.open(string.format("%s/%d.a.csv", OUT, TALKS[ti]), "w"))
    af:write("vsync,flat,x,y,z,heading,clip,rate,flags,saved,record\n")
end
local function fail(why)
    log(string.format("%d %s side %d", TALKS[ti], why, side + 1))
    side = side + 1
    if side >= #SIDES or why == "absent" then
        pf:close(); af:close(); pf = nil
        os.remove(string.format("%s/%d.p.csv", OUT, TALKS[ti]))
        os.remove(string.format("%s/%d.a.csv", OUT, TALKS[ti]))
        ti, side = ti + 1, 0
    end
    begin()
end
local function write_poke(pl, x, z, h)
    mem.write_u16(pl + 0x14, x % 0x10000); mem.write_u16(pl + 0x18, z % 0x10000)
    mem.write_u16(pl + 0x26, h)
    mem.write_u32(FOCUS_X, -x % 0x100000000); mem.write_u32(FOCUS_Z, -z % 0x100000000)
    local at = string.format("%d:%d:%d:%d", v, x, z, h)
    if REGION then
        local tile = function(w, by) return math.max(0, math.min(0x7F, math.floor(w / 128) + by)) end
        box = { tile(x, -REGION), tile(z, -REGION), tile(x, REGION), tile(z, REGION) }
        at = at .. string.format(":%02x%02x%02x%02x", unpack(box))
    end
    pokes[#pokes + 1] = at
end
local function poke(pl, n)
    -- The side turns with the placement's index, so the set talks from all.
    local s = SIDES[(TALKS[ti] + side) % #SIDES + 1]
    write_poke(pl, s16(n + 0x14) + s[1], s16(n + 0x18) + s[2], s[3])
end

-- Stand the player ahead of the placement, on the axis nearest its heading,
-- facing it; the button that walks back into it under a camera facing +Z.
local hold
local function stand_in_the_way(pl, n)
    local q = math.floor(((s16(n + 0x26) + 0x200) % 0x1000) / 0x400) % 4
    local way = ({ [0] = { 0, -1, 0x800, "UP" }, { -1, 0, 0xC00, "RIGHT" }, { 0, 1, 0x000, "DOWN" }, { 1, 0, 0x400, "LEFT" } })[q]
    hold = way[4]
    write_poke(pl, s16(n + 0x14) + way[1] * BLOCK_AHEAD, s16(n + 0x18) + way[2] * BLOCK_AHEAD, way[3])
end

local boot = 0
local function on_vsync()
    if not v then
        boot = boot + 1
        if boot == 3 then begin() end
        return
    end
    v = v + 1
    local pl = mem.read_u32(PLAYER_PTR)
    local ctl = mem.read_u32(FIELD_CTL)
    local mode = (mem.read_u32(GAME_MODE) or 0) % 256
    if not mem.in_ram(pl) then return fail("no player") end
    scene0 = scene0 or scene()
    local pager = mode == 3 and mem.read_u32(PAGER) or 0
    local talk = mode == 3 and mem.in_ram(ctl) and mem.read_u8(ctl + 0x62) or 0
    local engaged = math.floor((mem.read_u32(pl + 0x10) or 0) / 0x80000) % 2 == 1
    if BLOCK then
        if v == POKE_1 then
            local n = actor(TALKS[ti])
            if not n then return fail("absent") end
            stand_in_the_way(pl, n)
            open_box()
        end
        if v == HOLD_FROM then pad.force(pad.BTN[hold]) end
        if v == HOLD_TO then pad.release(pad.BTN[hold]) end
    elseif v == POKE_1 or v == POKE_2 then
        local n = actor(TALKS[ti])
        if not n then return fail("absent") end
        poke(pl, n)
        if v == POKE_1 then
            open_box()
        end
    end
    local cur = (mem.read_u32(RING_CURSOR) or 0) % 16
    if not BLOCK and not press and v >= PRESS_FROM and ring and cur ~= ring then press = v + 1 end
    hold_box(ring and cur ~= ring)
    ring = cur
    local want = press ~= nil and v >= press and v < press + 4
    if pager ~= page_state then page_state, stood = pager, 0 end
    if opened and (pager == 0x19 or pager == 0x12 or pager == 0x14 or pager == 0x16 or pager == 0x18) then
        stood = stood + 1
        if stood > PAGE_AFTER then want = true end
        if stood == PAGE_AFTER + 4 then stood = 0 end
    end
    cross(want)
    pf:write(string.format("%d,%d,%d,%d,%d,%d,%d,%d,%d,%s,%08x,%d,%d,%d\n", v, s16(pl + 0x14), s16(pl + 0x16), s16(pl + 0x18),
        s16(pl + 0x26), s16(pl + 0x5C), talk, pager, mode, scene(), mem.read_u32(0x80009010) or 0,
        mem.read_scratch_u8 and mem.read_scratch_u8(0x1F800393) or 0,
        cur, mem.read_u16(RING + 2 * ((cur + 15) % 16)) or 0))
    local seen = {}
    each_actor(function(n, f)
        if seen[f] then return end
        seen[f] = true
        local key = string.format("%d,%d,%d,%d,%d,%d,%08X,%d,%d", s16(n + 0x14), s16(n + 0x16), s16(n + 0x18),
            s16(n + 0x26), s16(n + 0x5C), s16(n + 0x6A), mem.read_u32(n + 0x10) or 0, s16(n + 0x5A), mem.read_u16(n + 0x9E) or 0)
        if last[f] ~= key then last[f] = key; af:write(string.format("%d,%d,%s\n", v, f, key)) end
    end)
    if BLOCK then
        if v < BLOCK_END and mode == 3 and scene() == scene0 then return end
        if v >= HOLD_FROM and v < HOLD_TO then pad.release(pad.BTN[hold]) end
        local f = assert(io.open(string.format("%s/%d.poke", OUT, TALKS[ti]), "w"))
        f:write(string.format("%s\n%d-%d:%s\n%d\n", table.concat(pokes, ","), HOLD_FROM, HOLD_TO, hold, TALKS[ti])); f:close()
        log(string.format("%d ok block end %d", TALKS[ti], v))
        ti = ti + 1
        return begin()
    end
    if engaged and v > POKE_1 and (not press or v < press) then return fail("engaged before the press") end
    if press and v > press and not opened and engaged then
        -- The actor whose record runs (`+0x10 & 0x100`): the one asked for,
        -- or another the probe boxed, or the speaker a proxy hands over to.
        local who = {}
        each_actor(function(n, f)
            if math.floor((mem.read_u32(n + 0x10) or 0) / 0x100) % 2 == 1 then who[#who + 1] = f end
        end)
        opened = { v, table.concat(who, ";") }
    end
    if not opened and v > PRESS_FROM + OPEN_BY then
        local n = actor(TALKS[ti])
        local where = "gone"
        if n then
            -- What the interact probe tests: the actor's cull bits, and the
            -- focus, region box and tile window the cull was judged by.
            local w = {}
            for i = 0, 3 do w[#w + 1] = SCRATCH[0x384 + i] end
            for i = 0, 3 do w[#w + 1] = SCRATCH[0x3E8 + i] end
            where = string.format("%08X at %d,%d,%d player %08X %d,%d,%d focus %d,%d box %s", mem.read_u32(n + 0x10) or 0,
                s16(n + 0x14), s16(n + 0x16), s16(n + 0x18), mem.read_u32(pl + 0x10) or 0, s16(pl + 0x14), s16(pl + 0x16),
                s16(pl + 0x18), s16(FOCUS_X), s16(FOCUS_Z), table.concat(w, "/"))
        end
        return fail("no talk (" .. where .. ")")
    end
    local over
    if opened then
        if mode ~= 3 or scene() ~= scene0 then over = "left the field" end
        if engaged or pager > 1 then closed_at = nil else closed_at = closed_at or v end
        if closed_at and v - closed_at >= TAIL then over = "closed" end
        if v >= TALK_MAX then over = "cut" end
    end
    if over then
        local f = assert(io.open(string.format("%s/%d.poke", OUT, TALKS[ti]), "w"))
        f:write(table.concat(pokes, ",") .. "\n" .. press .. "\n" .. opened[2] .. "\n"); f:close()
        log(string.format("%d ok side %d talker %s open %d closed %d end %d %s", TALKS[ti], side + 1, opened[2],
            opened[1], closed_at or -1, v, over))
        ti, side = ti + 1, 0
        begin()
    end
end
PROBE_LISTENER_ANCHORS = PROBE_LISTENER_ANCHORS or {}
PROBE_LISTENER_ANCHORS[#PROBE_LISTENER_ANCHORS + 1] = PCSX.Events.createEventListener("GPU::Vsync", on_vsync)
