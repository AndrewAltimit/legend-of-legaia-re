-- autorun_point_card_strike.lua
--
-- Retail check of the Point Card strike on a patched disc: does a Point Card
-- used in battle spend the bank as damage, or does it run something else?
--
-- Recipe: run on the PATCHED disc, resume a retail battle state where a party
-- seat is about to act (default `party_basic_attack_vs_gobu_gobu`), apply the
-- `legaia-patcher scus-pokes` list so the resident SCUS is the patched disc's
-- (a state carries the SCUS of the disc that captured it), set the bank, tap
-- CROSS until the acting seat reaches action state 0x0A, then rewrite its
-- queued action into an Item action with item 0xFE on a monster seat:
--     actor[+0x1DE] = 1 (Item), actor[+0x1DF] = 0xFE, actor[+0x1DD] = target
-- Retail's state 0x3E then forces selector 0x0E (0x801E40C0) and the applier
-- FUN_800402F4 runs whatever its jump-table entry 14 holds.
--
-- Logged: every applier call (selector a0, target a2), every sound cue through
-- the dispatcher FUN_8004FCC8 (a0) after the inject, the target's HP and the
-- bank 0x800845B4 before and after.
--
-- PASS: the applier runs selector 0x0E, the bank falls by min(bank, 9999) and
-- the target's HP by the same (or to 0), and no item chime (cue 0x20C) plays.
--
-- Env: LEGAIA_POKES (optional; omit on the retail disc), LEGAIA_SSTATE,
--      LEGAIA_OUT_DIR, LEGAIA_BANK (default 1200), LEGAIA_TARGET (default 3),
--      LEGAIA_CASTER (default 0), LEGAIA_FRAMES (default 2400).
-- Output: <OUT_DIR>/point_card_strike.txt

package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local probe = require("probe")
local mem   = require("probe.mem")
local bp    = require("probe.bp")
local step  = require("probe.step")

local APPLIER   = 0x800402F4
local SFX_CUE   = 0x8004FCC8
local BANK      = 0x800845B4
local CTX_PTR   = 0x8007BD24
local ACTORS    = 0x801C9370
local CHIME     = 0x20C

local POKES_PATH = probe.getenv("LEGAIA_POKES", "")
local BANK_SET   = probe.getenv_num("LEGAIA_BANK", 1200)
local TARGET     = probe.getenv_num("LEGAIA_TARGET", 3)
local CASTER     = probe.getenv_num("LEGAIA_CASTER", 0)

local report = {}
local function say(fmt, ...)
    local line = select("#", ...) > 0 and string.format(fmt, ...) or fmt
    report[#report + 1] = line
    PCSX.log("[pcard] " .. line)
end

local function read_pokes(path)
    local out = {}
    local f = io.open(path, "r")
    if not f then return nil end
    for line in f:lines() do
        local a, w = line:match("^%s*0x(%x+)%s*:%s*0x(%x+)")
        if a then out[#out + 1] = { addr = tonumber(a, 16), word = tonumber(w, 16) } end
    end
    f:close()
    return out
end

local function ptr_ok(p) return p ~= nil and p >= 0x80000000 and p < 0x80200000 end
local function actor(slot)
    local p = mem.read_u32(ACTORS + slot * 4)
    if not ptr_ok(p) then return nil end
    return p
end

local injected, inject_v = false, nil
local hp_before, bank_before = nil, nil
local applier_calls, cues = {}, {}
local last_v = 0

probe.run({
    sstate         = probe.getenv("LEGAIA_SSTATE", ""),
    capture_frames = probe.getenv_num("LEGAIA_FRAMES", 2400),
    boot_delay     = 90,
    quit_delay     = 10,

    on_arm = function(ctx)
        PCSX.Events.createEventListener("ExecutionFlow::Pause", function()
            PCSX.resumeEmulator()
        end)
        bp.arm(APPLIER, "Exec", 4, "applier", function()
            if not injected then return end
            local r = step.regs()
            applier_calls[#applier_calls + 1] = { v = last_v, sel = r.a0, tier = r.a1, tgt = r.a2 }
            say("v=%d applier selector=0x%02X tier=%d target=%d", last_v, r.a0, r.a1, r.a2)
        end)
        bp.arm(SFX_CUE, "Exec", 4, "sfx", function()
            if not injected then return end
            local r = step.regs()
            cues[#cues + 1] = { v = last_v, id = r.a0, ra = r.ra }
            say("v=%d sfx cue 0x%X (ra %s)", last_v, r.a0, bit.tohex(r.ra))
        end)
        return {}
    end,

    on_capture = function(ctx, v)
        last_v = v
        if v == 2 then
            if POKES_PATH ~= "" then
                local pokes = read_pokes(POKES_PATH)
                if not pokes or #pokes == 0 then
                    say("FAIL: no pokes read from %q", POKES_PATH)
                    ctx.request_quit = true
                    return
                end
                for _, p in ipairs(pokes) do mem.write_u32(p.addr, p.word) end
                say("applied %d SCUS pokes; arm 14 head word %08X", #pokes, mem.read_u32(0x8004209C))
            else
                say("no pokes: resident SCUS as captured; arm 14 head word %08X", mem.read_u32(0x8004209C))
            end
            mem.write_u32(BANK, BANK_SET)
        end
        probe.pad_release(probe.BTN.CROSS)
        local cx = mem.read_u32(CTX_PTR)
        if not ptr_ok(cx) then return end
        local st7, acting = mem.read_u8(cx + 7), mem.read_u8(cx + 0x13)
        if not injected then
            if v < 900 and v % 60 >= 30 and v % 60 < 34 then probe.pad_force(probe.BTN.CROSS) end
            if st7 == 0x0A and acting == CASTER then
                local a, t = actor(CASTER), actor(TARGET)
                if a == nil or t == nil then return end
                mem.write_u8(a + 0x1DE, 1)
                mem.write_u8(a + 0x1DF, 0xFE)
                mem.write_u8(a + 0x1DD, TARGET)
                hp_before = mem.read_u16(t + 0x14C)
                bank_before = mem.read_u32(BANK)
                injected, inject_v = true, v
                say("v=%d inject: seat %d uses item 0xFE on seat %d (hp %d, bank %d)",
                    v, CASTER, TARGET, hp_before, bank_before)
            end
            return
        end
        if v > inject_v + 600 then ctx.request_quit = true end
    end,

    on_done = function(ctx)
        if not injected then
            say("INCONCLUSIVE: the caster never reached action state 0x0A")
        else
            local t = actor(TARGET)
            local hp_after = t and mem.read_u16(t + 0x14C) or -1
            local bank_after = mem.read_u32(BANK)
            local spend = math.min(bank_before, 9999)
            local strike = false
            for _, c in ipairs(applier_calls) do if c.sel == 0x0E then strike = true end end
            local chime = false
            for _, c in ipairs(cues) do if c.id == CHIME then chime = true end end
            say("target hp %d -> %d; bank %d -> %d; selector 0x0E seen %s; chime 0x20C %s",
                hp_before, hp_after, bank_before, bank_after, tostring(strike), tostring(chime))
            local want_hp = math.max(hp_before - spend, 0)
            if strike and bank_after == bank_before - spend and hp_after == want_hp and not chime then
                say("PASS: the Point Card spent %d points as damage", spend)
            else
                say("FAIL: wanted bank %d and target hp %d with no chime", bank_before - spend, want_hp)
            end
        end
        local path = probe.out_path("point_card_strike.txt")
        local f = io.open(path, "w")
        if f then f:write(table.concat(report, "\n"), "\n"); f:close() end
    end,
})
