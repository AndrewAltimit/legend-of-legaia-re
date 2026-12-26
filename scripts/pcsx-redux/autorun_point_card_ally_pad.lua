-- autorun_point_card_ally_pad.lua
--
-- Use the Point Card on a party member from an unmodified battle, on pad
-- input alone, and log whether the action ends. Nothing is written to guest
-- memory: the card, the points and every HP value are the state's own. The
-- poked sibling is autorun_enemy_item_ally_target.lua.
--
-- The walk: Begin -> Item -> a one-ally item -> (LEGAIA_ALLY_STEPS steps on
-- the ally cursor) -> cancel -> Point Card -> LEFT onto the ring's stale head
-- -> confirm; Spirit for the members after it; begin the round. The cancelled
-- ally cursor is what leaves the party seat in the actor's target byte.
--
-- Read, never written: the window's selected row 0x8007BB98, the
-- command flow ctx[+0x06], the action state ctx[+0x07].
--
-- Env:
--   LEGAIA_SSTATE      a battle state at the command prompt (flow 0x1E) whose
--                      bag holds the card and whose bank is not empty, e.g.
--                      scenario battle_menu_rugi_barra_retail
--   LEGAIA_ALLY_ITEM   the one-ally item opened and cancelled, default 0x77
--   LEGAIA_ALLY_STEPS  LEFT presses on its cursor, default 0 (the user)
--   LEGAIA_CONTROL     1 = skip LEFT, so the card goes to the monster
--   LEGAIA_FRAMES      default 6000
--
-- Poll-only. Output: <OUT_DIR>/point_card_ally.csv (one row a vsync while the
-- round runs), [pcally] log lines on change, screenshots every 200 vsyncs.

package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local probe = require("probe")
local mem   = require("probe.mem")
local pad   = require("probe.pad")

local TBL, CTXP = 0x801C9370, 0x8007BD24
local INV, BANK, ROW = 0x80085958, 0x800845B4, 0x8007BB98
local CARD = 0xFE
local ALLY_ITEM  = probe.getenv_num("LEGAIA_ALLY_ITEM", 0x77)
local ALLY_STEPS = probe.getenv_num("LEGAIA_ALLY_STEPS", 0)
local CONTROL    = probe.getenv_num("LEGAIA_CONTROL", 0) == 1
local FRAMES     = probe.getenv_num("LEGAIA_FRAMES", 6000)
local B = pad.BTN

local function actor(i) return mem.read_u32(TBL + i * 4) or 0 end
local function shot(stem)
    local ok, ss = pcall(function() return PCSX.GPU.takeScreenShot() end)
    if not ok or ss == nil then return end
    local bpp = (tonumber(ss.bpp) or 0) > 16 and 24 or 16
    local h = io.open(probe.out_path(stem .. ".raw"), "wb")
    if h then h:write(tostring(ss.data)); h:close() end
    local m = io.open(probe.out_path(stem .. ".raw.meta"), "w")
    if m then
        m:write(string.format("width=%d\nheight=%d\nbpp=%d\n",
            tonumber(ss.width), tonumber(ss.height), bpp))
        m:close()
    end
end

local last = {}
local function log_change(key, s, el)
    if last[key] ~= s then
        PCSX.log(string.format("[pcally] %s f=%d %s", key, el, s))
        last[key] = s
    end
end

local csv = io.open(probe.out_path("point_card_ally.csv"), "w")
csv:write("vsync,flow,state,acting,countdown,stage,bank,"
    .. "hp0,shown0,acc0,hp1,shown1,acc1,hp2,shown2,acc2,target,step\n")

local held, held_until, idle_until = nil, 0, 120
local function tap(b, el, idle)
    pad.force(b)
    held, held_until, idle_until = b, el + 5, el + 5 + (idle or 40)
end

-- A consumable (record byte +0 = 2) whose effect flags (byte +2 of the
-- descriptor its record's +1 names) carry the battle bit 4.
local function battle_use(id)
    if mem.read_u8(0x80074368 + id * 12) ~= 2 then return false end
    local sub = mem.read_u8(0x80074368 + id * 12 + 1) or 0
    return math.floor((mem.read_u8(0x800752C0 + sub * 4 + 2) or 0) / 4) % 2 == 1
end

-- Step the window's cursor to `id`; true when on it. The list holds the
-- battle-usable rows first, in bag order. LEFT / RIGHT turn the page (eight
-- rows), UP / DOWN wrap inside it.
local function on_row(id, el)
    local row, want, n = mem.read_u32(ROW) or 0, nil, 0
    for i = 0, 255 do
        local v = mem.read_u8(INV + i * 2) or 0
        if v == id then want = n break end
        if v ~= 0 and battle_use(v) then n = n + 1 end
    end
    log_change("row", string.format("%d want %s", row, tostring(want)), el)
    if want == nil then return false end
    if row == want then return true end
    if math.floor(want / 8) ~= math.floor(row / 8) then
        tap(want > row and B.RIGHT or B.LEFT, el, 12)
    else
        tap(want > row and B.DOWN or B.UP, el, 12)
    end
    return false
end

local stage, steps = "ally", 0
probe.run({
    sstate = probe.getenv("LEGAIA_SSTATE", ""),
    capture_frames = FRAMES,
    on_arm = function() return {} end,
    on_capture = function(ctx, el)
        if held and el >= held_until then pad.release(held); held = nil end
        local c = mem.read_u32(CTXP) or 0
        if c < 0x80000000 or c >= 0x80200000 then return end
        local flow, st = mem.read_u8(c + 6) or 0, mem.read_u8(c + 7) or 0
        local act = mem.read_u8(c + 0x13) or 0
        local cols = {}
        for i = 0, 2 do
            local p = actor(i)
            local hp, shown, acc = 0, 0, 0
            if p ~= 0 then
                hp, shown = mem.read_u16(p + 0x14c), mem.read_u16(p + 0x172)
                acc = mem.read_u32(p + 0x10)
                if acc >= 0x80000000 then acc = acc - 0x100000000 end
            end
            cols[#cols + 1] = string.format("%d,%d,%d", hp, shown, acc)
            log_change("seat" .. i, string.format("hp=%d shown=%d acc=%d clip=%d tgt=%d",
                hp, shown, acc, mem.read_u8(p + 0x1d9) or 0, mem.read_u8(p + 0x1dd) or 0), el)
        end
        log_change("sm", string.format("flow=%02x st=%02x acting=%d bank=%d stage=%s",
            flow, st, act, mem.read_u32(BANK) or 0, stage), el)
        if flow >= 0xFE then
            csv:write(string.format("%d,%d,%d,%d,%d,%d,%d,%s,%d,%d\n", el, flow, st, act,
                mem.read_u16(c + 0x6D8), mem.read_u8(c + 0x276), mem.read_u32(BANK),
                table.concat(cols, ","), act < 8 and mem.read_u8(actor(act) + 0x1dd) or 255,
                mem.read_u8(0x1F800393) or 0))
        end
        if el % 200 == 0 then shot(string.format("frame_%05d", el)) end
        if el >= FRAMES - 2 then csv:close(); ctx.request_quit = true return end
        if held or el < idle_until then return end

        if flow == 0x1E and stage ~= "done" then tap(B.LEFT, el)
        elseif flow == 0x28 then
            if stage == "spirit" then tap(B.DOWN, el, 60) else tap(B.UP, el, 60) end
        elseif flow == 0x3C then
            if stage == "ally" and on_row(ALLY_ITEM, el) then tap(B.CROSS, el)
            elseif stage == "card" and on_row(CARD, el) then tap(B.CROSS, el) end
        elseif flow == 0x64 then
            if stage == "ally" and steps < ALLY_STEPS then
                steps = steps + 1; tap(B.LEFT, el)
            else
                stage = "card"; tap(B.CIRCLE, el)
            end
        elseif flow == 0x5B then
            if (mem.read_u8(actor(act) + 0x1df) or 0) ~= CARD then
                PCSX.log("[pcally] the window took another item"); csv:close()
                ctx.request_quit = true
            elseif stage == "card" then
                PCSX.log(string.format("[pcally] ring count=%d seats=%d,%d,%d,%d target=%d",
                    mem.read_u8(c + 0x244), mem.read_u8(c + 0x245), mem.read_u8(c + 0x246),
                    mem.read_u8(c + 0x247), mem.read_u8(c + 0x248),
                    mem.read_u8(actor(act) + 0x1dd)))
                stage = "aim"
                if not CONTROL then tap(B.LEFT, el) end
            else
                PCSX.log(string.format("[pcally] confirm on target=%d",
                    mem.read_u8(actor(act) + 0x1dd)))
                shot("picker"); stage = "spirit"; tap(B.CROSS, el, 60)
            end
        elseif flow == 0x6E then tap(B.CROSS, el); stage = "done" end
    end,
})
