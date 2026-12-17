-- autorun_free_run.lua
--
-- The retail side of the free-running comparison (scripts/ci/free-run.py):
-- cold-boot the disc, reach the start point once (New Game, or Continue and a
-- memory-card load), then play one pad stream vsync by vsync with no state
-- restore and no resynchronisation, logging the game's state every vsync.
-- Poll-only (vsync listener, no breakpoints): run it on the recompiler with
-- -fastboot (run_probe.sh --fast --headless, LEGAIA_NO_SSTATE=1,
-- LEGAIA_FASTBOOT=1), where vsync events deliver through the title's XA.
--
-- Env:
--   LEGAIA_FREE_START      newgame (default) or continue.
--   LEGAIA_FREE_SCENE      the anchor scene (default opdeene).
--   LEGAIA_FREE_ANCHOR     move (default): the anchor is the first vsync, after
--                          the boot phase and with the game mode at field run (3)
--                          in the anchor scene, on which the player stands
--                          somewhere other than on that mode's first vsync (the
--                          entry script's first placement). run: the first
--                          field-run vsync itself.
--   LEGAIA_FREE_PAD        the pad stream: `vsync,0xMASK` rows, one per change of
--                          the held word, vsyncs counted from the anchor (0).
--                          Bit N of the mask is probe.BTN index N.
--   LEGAIA_FREE_FRAMES     vsyncs to log after the anchor (default 6000).
--   LEGAIA_FREE_BOOT_MAX   vsyncs the boot phase may take (default 9000).
--   LEGAIA_SHOT_AT         anchor-relative vsyncs to screenshot (`shot_<v>.raw`).
--   LEGAIA_SHOT_EVERY      and/or one every N vsyncs.
--   Continue only (the autorun_boot_continue.lua calibration, vsync clock):
--   LEGAIA_MASH_UNTIL      vsync to stop the START+DOWN mash (default 1500).
--   LEGAIA_SEQ             "vsync:BTN,..." single presses after the mash.
--
-- New Game input: START+CROSS, 6 vsyncs held in every 30, until the title hands
-- off (the mode goes from the title's CARD pair to the field's INIT). Nothing is
-- pressed between that and the anchor.
--
-- Outputs (LEGAIA_OUT_DIR): free_run.csv (one row a vsync from the anchor),
-- boot.log (the boot phase's mode timeline and the anchor's vsync).

package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local probe = require("probe")

local START = probe.getenv("LEGAIA_FREE_START", "newgame")
local ANCHOR_RULE = probe.getenv("LEGAIA_FREE_ANCHOR", "move")
local ANCHOR_SCENE = probe.getenv("LEGAIA_FREE_SCENE", "opdeene")
local PAD_FILE = probe.getenv("LEGAIA_FREE_PAD", "")
local FRAMES = probe.getenv_num("LEGAIA_FREE_FRAMES", 6000)
local BOOT_MAX = probe.getenv_num("LEGAIA_FREE_BOOT_MAX", 9000)
local SHOT_EVERY = probe.getenv_num("LEGAIA_SHOT_EVERY", 0)
local MASH_UNTIL = probe.getenv_num("LEGAIA_MASH_UNTIL", 1500)
local SHOT_AT = {}
for v in string.gmatch(probe.getenv("LEGAIA_SHOT_AT", ""), "%d+") do SHOT_AT[tonumber(v)] = true end
local SEQ = {}
for tok in string.gmatch(probe.getenv("LEGAIA_SEQ", ""), "[^,%s]+") do
    local t, b = string.match(tok, "(%d+):(%a+)")
    if t and probe.BTN[b] then SEQ[#SEQ + 1] = { at = tonumber(t), btn = probe.BTN[b] } end
end

local PLAYER_PTR  = 0x8007C364
local GAME_MODE   = 0x8007B83C
local BATTLE_CTX  = 0x8007BD24
local RAND_SEED   = 0x80009010
local SCENE_NAME  = 0x8007050C
local PAGER_STATE = 0x801F2734
local PITCH, YAW  = 0x8007B790, 0x8007B792
local H           = 0x8007B6F4
local FOCUS_X     = 0x80089118
local FOCUS_Z     = 0x80089120
local RING_CURSOR = 0x8007B758
local ENC_COUNTER = 0x8007B5FC
-- The music: the track word 0x8007BAC8, the swap poller's requested and loaded
-- index 0x8007BAB8 / 0x8007BA9C and the side-band request and acknowledge
-- 0x8007BABC / 0x8007BAA0, the pairs the field init's poll waits on
-- (0x801D72D4..0x801D731C).
local ACTOR_TABLE = 0x801C9370
local FLAG_BANK   = 0x80085758 -- system flags, bit 0x20 of the first byte is flag 2
local FLAG_BYTES  = 0x200 -- to the item bag (save block +0x1818)
local FIELD_RUN   = 3
local BATTLE_MODE = 0x15
local ENGAGED_BIT = 0x80000

local function s16(a)
    local v = probe.read_u16(a) or 0
    if v >= 0x8000 then v = v - 0x10000 end
    return v
end
local function s32(a)
    local v = probe.read_u32(a) or 0
    if v >= 0x80000000 then v = v - 0x100000000 end
    return v
end
local function read_scene()
    local s = {}
    for i = 0, 7 do
        local b = probe.read_u8(SCENE_NAME + i) or 0
        if b < 0x20 or b >= 0x7f then break end
        s[#s + 1] = string.char(b)
    end
    return table.concat(s)
end

-- The pad stream.
local timeline = {}
if PAD_FILE ~= "" then
    for line in io.lines(PAD_FILE) do
        local v, m = string.match(line, "^%s*(%d+)%s*,%s*0[xX](%x+)")
        if v then timeline[#timeline + 1] = { tonumber(v), tonumber(m, 16) } end
    end
end

local blog = assert(io.open(probe.out_path("boot.log"), "w"))
local function log(s)
    PCSX.log("[free-run] " .. s)
    blog:write(s .. "\n"); blog:flush()
end
log(string.format("start=%s anchor=%s pad=%s rows=%d frames=%d", START, ANCHOR_SCENE,
    PAD_FILE, #timeline, FRAMES))

local frow = assert(io.open(probe.out_path("free_run.csv"), "w"))
frow:write("vsync,mode,scene,x,y,z,heading,engaged,pager,battle,act,flow,rng,pad," ..
    "pitch,yaw,h,focus_x,focus_z,ring,enc,flags,hp,track,swap_req,swap_loaded,side_req,side_ack\n")

local held = {}
local function apply(mask)
    for bit = 0, 15 do
        local on = math.floor(mask / 2 ^ bit) % 2 == 1
        if on and not held[bit] then probe.pad_force(bit); held[bit] = true
        elseif not on and held[bit] then probe.pad_release(bit); held[bit] = nil end
    end
end

local function screenshot(stem)
    local ok, ss = pcall(PCSX.GPU.takeScreenShot)
    if not ok or ss == nil then return end
    local f = io.open(probe.out_path(stem .. ".raw"), "wb")
    if f == nil then return end
    f:write(tostring(ss.data)); f:close()
    local m = io.open(probe.out_path(stem .. ".raw.meta"), "w")
    if m then
        m:write(string.format("width=%d\nheight=%d\nbpp=%d\n",
            ss.width or 320, ss.height or 240, (ss.bpp == "BPP_24") and 24 or 16))
        m:close()
    end
end

-- The number of system flags set: a flag change moves it.
local function flag_count()
    local n = 0
    for i = 0, FLAG_BYTES - 1, 4 do
        local w = probe.read_u32(FLAG_BANK + i) or 0
        while w > 0 do
            n = n + w % 2
            w = math.floor(w / 2)
        end
    end
    return n
end

-- The flag bank's bytes as last seen, and the file each flip goes to (flag n is
-- bit 0x80 >> (n % 8) of byte n / 8).
local flag_prev = nil
local fflags = assert(io.open(probe.out_path("free_run_flags.csv"), "w"))
fflags:write("vsync,flag,value\n")
local function flag_events(el)
    local cur = {}
    for i = 0, FLAG_BYTES - 1, 4 do cur[i] = probe.read_u32(FLAG_BANK + i) or 0 end
    if flag_prev ~= nil then
        for i = 0, FLAG_BYTES - 1, 4 do
            if cur[i] ~= flag_prev[i] then
                for k = 0, 3 do
                    local a = math.floor(flag_prev[i] / 2 ^ (8 * k)) % 256
                    local c = math.floor(cur[i] / 2 ^ (8 * k)) % 256
                    for b = 0, 7 do
                        local m = 2 ^ (7 - b)
                        local was, now = math.floor(a / m) % 2, math.floor(c / m) % 2
                        if was ~= now then
                            fflags:write(string.format("%d,%d,%d\n", el, (i + k) * 8 + b, now))
                        end
                    end
                end
            end
        end
    end
    flag_prev = cur
end

local function row(el, mask)
    flag_events(el)
    local mode = (probe.read_u32(GAME_MODE) or 0) % 256
    local p = probe.read_u32(PLAYER_PTR)
    local x, y, z, hd, eng = "-", "-", "-", "-", "-"
    if p ~= nil and probe.in_ram(p) and mode ~= BATTLE_MODE then
        x, y, z = s16(p + 0x14), s16(p + 0x16), s16(p + 0x18)
        hd = s16(p + 0x26)
        eng = math.floor((probe.read_u32(p + 0x10) or 0) / ENGAGED_BIT) % 2
    end
    local ctx = probe.read_u32(BATTLE_CTX)
    local battle = mode == BATTLE_MODE and 1 or 0
    local in_ctx = battle == 1 and probe.in_ram(ctx)
    local hp = {}
    for slot = 0, 7 do
        local a = in_ctx and probe.read_u32(ACTOR_TABLE + slot * 4) or 0
        hp[#hp + 1] = (a ~= nil and probe.in_ram(a)) and tostring(probe.read_u16(a + 0x14C)) or "-"
    end
    frow:write(string.format("%d,%d,%s,%s,%s,%s,%s,%s,%x,%d,%d,%d,%08x,%04x,%d,%d,%d,%d,%d,%d,%d,%s,%s,%d,%d,%d,%d,%d\n",
        el, mode, read_scene(), x, y, z, hd, eng, probe.read_u32(PAGER_STATE) or 0, battle,
        in_ctx and probe.read_u8(ctx + 7) or -1, in_ctx and probe.read_u8(ctx + 6) or -1,
        probe.read_u32(RAND_SEED) or 0, mask, s16(PITCH), s16(YAW), s32(H), s32(FOCUS_X),
        s32(FOCUS_Z), probe.read_u32(RING_CURSOR) or 0, s32(ENC_COUNTER), flag_count(),
        table.concat(hp, "/"), s32(0x8007BAC8), s32(0x8007BAB8), s32(0x8007BA9C), s32(0x8007BABC),
        s32(0x8007BAA0)))
end

local vsync, anchor, last_mode, last_scene = 0, nil, -1, ""
local handed_off, saw_title = false, false
local run_pos = nil
local tl_i, tl_mask = 1, 0
local done = false

local function boot_input(v)
    if START == "continue" then
        if v < MASH_UNTIL then
            local ph = v % 30
            if ph == 0 then apply(2 ^ probe.BTN.START + 2 ^ probe.BTN.DOWN)
            elseif ph == 8 then apply(0) end
        elseif v == MASH_UNTIL then
            apply(0)
        else
            local mask = 0
            for _, e in ipairs(SEQ) do
                if v >= e.at and v < e.at + 8 then mask = mask + 2 ^ e.btn end
            end
            apply(mask)
        end
    else
        if handed_off then apply(0); return end
        local ph = v % 30
        if ph < 6 then apply(2 ^ probe.BTN.START + 2 ^ probe.BTN.CROSS) else apply(0) end
    end
end

local function on_vsync()
    if done then return end
    vsync = vsync + 1
    local mode = probe.in_ram(GAME_MODE) and (probe.read_u8(GAME_MODE) or 255) or 255
    local scene = read_scene()
    if anchor == nil then
        if mode ~= last_mode or scene ~= last_scene then
            log(string.format("vsync %d: mode 0x%02X scene=%s rng=%08x", vsync, mode, scene,
                probe.read_u32(RAND_SEED) or 0))
            last_mode, last_scene = mode, scene
        end
        -- The title runs in the CARD pair (0x16 / 0x17); New Game hands off to
        -- the field's INIT (0x02).
        if mode == 0x17 then saw_title = true end
        if START == "newgame" and saw_title and (mode == 2 or mode == FIELD_RUN) then handed_off = true end
        local past_boot = (START == "newgame" and handed_off) or (START == "continue" and vsync > MASH_UNTIL)
        local here = nil
        if past_boot and mode == FIELD_RUN and scene == ANCHOR_SCENE then
            local p = probe.read_u32(PLAYER_PTR)
            here = (p ~= nil and probe.in_ram(p)) and string.format("%d,%d", s16(p + 0x14), s16(p + 0x18)) or "-"
            if run_pos == nil then run_pos = here end
        end
        if here ~= nil and (ANCHOR_RULE == "run" or here ~= run_pos) then
            anchor = vsync
            log(string.format("anchor at vsync %d (scene %s, rng %08x)", vsync, scene,
                probe.read_u32(RAND_SEED) or 0))
        else
            boot_input(vsync)
            if vsync >= BOOT_MAX then
                log("boot phase timed out")
                done = true
                PCSX.quit(3)
            end
            return
        end
    end
    local el = vsync - anchor
    while tl_i <= #timeline and timeline[tl_i][1] <= el do
        tl_mask = timeline[tl_i][2]
        tl_i = tl_i + 1
    end
    apply(tl_mask)
    row(el, tl_mask)
    if SHOT_AT[el] or (SHOT_EVERY > 0 and el % SHOT_EVERY == 0) then
        screenshot(string.format("shot_%05d", el))
    end
    if el >= FRAMES then
        frow:flush(); fflags:flush()
        log(string.format("done at vsync %d (%d after the anchor)", vsync, el))
        apply(0)
        done = true
        PCSX.quit(0)
    elseif el % 300 == 0 then
        frow:flush()
    end
end

PROBE_LISTENER_ANCHORS = PROBE_LISTENER_ANCHORS or {}
PROBE_LISTENER_ANCHORS[#PROBE_LISTENER_ANCHORS + 1] =
    PCSX.Events.createEventListener("GPU::Vsync", on_vsync)
log("vsync driver armed")
