-- autorun_battle_entry_timeline.lua
--
-- One field-to-battle entry on retail, vsync by vsync, from the walked roll to
-- the fight's command menu: which game mode stands, how long the battle load
-- holds the frame, what the drive reads under it, and what the intro's last
-- frames cost (the pacer's ring), which is the step the fight opens on.
--
-- The intro style is the formation's first monster id's
-- (`FUN_801CE8CC`, `0x801CE97C..0x801CEB38`). LEGAIA_INTRO_SLOT0 hands the
-- init another id for its own run and puts the formation's back on its return,
-- so any fight films any style and loads its own monsters:
--   4C / 88 / B3 scatter (sub-style 0 / 1 / 2), 4F / A5 / AF curtain, B5 swirl.
-- LEGAIA_INTRO_FLAGS=80 raises the flags bit the spin-up reads the same way.
--
--   LEGAIA_PAD_SCRIPT=5-200:UP LEGAIA_INTRO_SLOT0=4F \
--   bash scripts/pcsx-redux/run_probe.sh --headless \
--     --lua scripts/pcsx-redux/autorun_battle_entry_timeline.lua \
--     --scenario karisto_sol_pre_encounter --frames 700 --out-dir <dir>
--
-- Env: LEGAIA_SSTATE, LEGAIA_FRAMES, LEGAIA_OUT_DIR, LEGAIA_PAD_SCRIPT (`A-B:BTN`),
--      LEGAIA_WALK_SEED (walk random legs until a fight rolls),
--      LEGAIA_TAIL (vsyncs to log past the store of mode 0x15; 0: all of them),
--      LEGAIA_SHOT_EVERY (0: none), LEGAIA_SHOT_FROM / LEGAIA_SHOT_TO counted from
--      the first vsync out of the field mode.
-- Output: entry.csv, one row a vsync: game mode, frame step 0x1F800393, the pacer's
-- cursor and newest entry, the intro's style, its clock (the transition entity's
-- +0x1A as its last tick FUN_801CF5BC found it, -1 before the first), the entry counter
-- gp+0x330 (0x8007B648), the driver's read (state gp+0x988, sectors left gp+0x968,
-- its LBA gp+0x8F0), the seed word and the round flow's state ctx[+0x06].
-- Interpreter mode required (exec breakpoints on the init).

package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local probe = require("probe")

local SSTATE = probe.getenv("LEGAIA_SSTATE", "")
local FRAMES = probe.getenv_num("LEGAIA_FRAMES", 700)
local SLOT0 = tonumber(probe.getenv("LEGAIA_INTRO_SLOT0", ""), 16)
local FLAGS = tonumber(probe.getenv("LEGAIA_INTRO_FLAGS", ""), 16)
local EVERY = probe.getenv_num("LEGAIA_SHOT_EVERY", 0)
local FROM = probe.getenv_num("LEGAIA_SHOT_FROM", 0)
local TO = probe.getenv_num("LEGAIA_SHOT_TO", 9999)

local GP = 0x8007B318
local GMODE, SEED = 0x8007B83C, 0x80009010
local INIT, INIT_RET, TICK = 0x801CE8CC, 0x801CF1A8, 0x801CF5BC
local clock = -1
local FORMATION, BATTLE_FLAGS = 0x8007BD0C, 0x8007BD60
local CURSOR, RING = 0x8007B758, 0x80084098

local spans = {}
for a, b, name in string.gmatch(probe.getenv("LEGAIA_PAD_SCRIPT", ""), "(%d+)-(%d+):(%a+)") do
    spans[#spans + 1] = { from = tonumber(a), to = tonumber(b), btn = probe.BTN[string.upper(name)] }
end

local lcg = probe.getenv_num("LEGAIA_WALK_SEED", 0)
local TAIL = probe.getenv_num("LEGAIA_TAIL", 0)
local DIRS = { "UP", "RIGHT", "DOWN", "LEFT" }
local held, turn_at, fight_at = nil, 0, nil
local function walk(vsync, mode)
    if held and (mode ~= 3 or vsync >= turn_at) then probe.pad_release(held); held = nil end
    if lcg == 0 or mode ~= 3 or held then return end
    lcg = (lcg * 1103515245 + 12345) % 2147483648
    held = probe.BTN[DIRS[math.floor(lcg / 65536) % 4 + 1]]
    probe.pad_force(held)
    turn_at = vsync + 30 + math.floor(lcg / 1024) % 90
end

local csv = probe.csv_open(probe.out_path("entry.csv"),
    "vsync,mode,step,cursor,cost,style,sub,clock,entry,cd,left,lba,seed,flow")
local kept, left_at = nil, nil

local function shot(vsync)
    local ok, ss = pcall(function() return PCSX.GPU.takeScreenShot() end)
    if not (ok and ss) then return end
    local base = probe.out_path(string.format("shot_%05d.raw", vsync))
    local h = io.open(base, "wb")
    if h then h:write(tostring(ss.data)); h:close() end
    local m = io.open(base .. ".meta", "w")
    if m then
        m:write(string.format("width=%d\nheight=%d\nbpp=%d\n", tonumber(ss.width), tonumber(ss.height),
            (tonumber(ss.bpp) or 0) > 16 and 24 or 16))
        m:close()
    end
end

probe.run({
    sstate = SSTATE,
    capture_frames = FRAMES,
    on_arm = function()
        probe.write_manifest("autorun_battle_entry_timeline.lua", { sstate = SSTATE, frames = FRAMES })
        probe.arm_breakpoint(TICK, "Exec", 4, "tick", function()
            if probe.read_u32(TICK) ~= 0x27BDFFD8 then return end
            clock = probe.read_u16(PCSX.getRegisters().GPR.n.a0 + 0x1A) or -1
        end)
        if SLOT0 or FLAGS then
            probe.arm_breakpoint(INIT, "Exec", 4, "init", function()
                if probe.read_u32(INIT) ~= 0x27BDFFB8 then return end
                kept = { probe.read_u8(FORMATION), probe.read_u8(BATTLE_FLAGS) }
                if SLOT0 then probe.write_u8(FORMATION, SLOT0) end
                if FLAGS then probe.write_u8(BATTLE_FLAGS, FLAGS) end
            end)
            probe.arm_breakpoint(INIT_RET, "Exec", 4, "init_ret", function()
                if not kept then return end
                probe.write_u8(FORMATION, kept[1])
                probe.write_u8(BATTLE_FLAGS, kept[2])
                kept = nil
            end)
        end
        return {}
    end,
    on_capture = function(c, vsync)
        for _, s in ipairs(spans) do
            if vsync == s.from then probe.pad_force(s.btn) end
            if vsync == s.to then probe.pad_release(s.btn) end
        end
        local mode = probe.read_u8(GMODE) or 0
        walk(vsync, mode)
        if mode == 0x15 and not fight_at then fight_at = vsync end
        if fight_at and TAIL > 0 and vsync > fight_at + TAIL then c.request_quit = true end
        if left_at == nil and mode ~= 3 then left_at = vsync end
        local cur = (probe.read_u32(CURSOR) or 0) % 16
        local ctx = probe.read_u32(0x8007BD24) or 0
        local intro = mode == 9
        csv:row("%d,0x%02X,%d,%d,%d,%d,%d,%d,0x%02X,%d,%d,%d,0x%08X,0x%02X", vsync, mode,
            probe.read_scratch_u8(0x1F800393) or 0, cur, probe.read_u16(RING + 2 * ((cur + 15) % 16)) or 0,
            intro and probe.read_u32(0x801D2460) or 0, intro and probe.read_u32(0x801D2464) or 0,
            clock, probe.read_u8(0x8007B648) or 0,
            probe.read_u32(GP + 0x988) or 0, probe.read_u32(GP + 0x968) or 0,
            probe.read_u32(GP + 0x8F0) or 0, probe.read_u32(SEED) or 0,
            (mode == 0x15 and ctx >= 0x80000000) and probe.read_u8(ctx + 6) or 0)
        if EVERY > 0 and left_at then
            local n = vsync - left_at
            if n >= FROM and n <= TO and n % EVERY == 0 then shot(vsync) end
        end
    end,
})
