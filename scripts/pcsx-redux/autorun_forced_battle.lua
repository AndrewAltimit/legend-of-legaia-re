-- autorun_forced_battle.lua
--
-- Forced-formation battle probe: from a retail battle (or battle-entry)
-- save state, optionally rewrite the formation row as the battle loads,
-- poke RAM once or every vsync, rewrite queued party / monster actions,
-- force a register at an instruction, drive the battle menus, and record
-- RAM watches and breakpoint hits through to the fight's outcome.
--
-- Driver: scripts/pcsx-redux/forced_battle.py (docs/tooling/
-- pcsx-redux-automation/probe-traps.md#the-forced-formation-battle-probe). The driver
-- turns its flags into the LEGAIA_* variables below; the probe needs the
-- breakpoint core (no --fast) for LEGAIA_FORCE_ROW / LEGAIA_EXEC /
-- LEGAIA_SETREG / LEGAIA_WRITE.
--
-- A location `spec` (pokes, holds, samples, write watches) is one of
--   0x801C8FE4      an absolute address
--   s3+0x14C        battle pool slot 3's actor (0x801C9370[3]) plus 0x14C
--   r0+0x20         monster record of enemy seat 3 + 0 (0x801C9348[0]) plus 0x20
--   ctx+0x287       the battle context (*0x8007BD24) plus 0x287
--   n3+0x74         slot 3's battle draw node (actor +0x22C) plus 0x74
-- with an optional width suffix `/1`, `/2` or `/4` (default 1).
--
-- Env:
--   LEGAIA_SSTATE       retail save state (the runner resolves --scenario)
--   LEGAIA_FRAMES       vsync cap (default 6000)
--   LEGAIA_FORCE_ROW    comma bytes written over the formation row at
--                       0x801DA600 (the scripted-fight read of row[0]; v0 is
--                       the row): header byte, two pad bytes, count, ids
--   LEGAIA_POKE         `;`-separated `spec=value`, written once at the first
--                       round prompt (menu flow ctx[+6] == 0x1E), when the
--                       monsters' stats are loaded
--   LEGAIA_HOLD         same, written every battle vsync from round counter
--                       ctx[+0x28A] == LEGAIA_HOLD_ROUND (0) on
--   LEGAIA_INJECT       `;`-separated `seat:cat:id:target[:times[:round]]`: on every
--                       action state LEGAIA_INJECT_STATE (0x0A), whichever
--                       seat it names, write the party seat's actor
--                       +0x1DE = cat, +0x1DF = id, +0x1DD = target (state
--                       0x0C re-picks the actor); one use is spent when
--                       the seat acts past 0x0C (times default 1; none
--                       before round counter ctx[+0x28A] == round). Seat 3..7 is
--                       written at the AI pick's return (0x801DAF50) instead,
--                       where the monster's own queue is final but unread
--   LEGAIA_INJECT_POKE  `spec=value` list written with each queue rewrite
--   LEGAIA_TOUGH        1 = at each round prompt write every living party seat's HP,
--                       maximum and readout to 9999 and its pending delta to 0
--                       (a held HP alone parks state 0x51 on the readout)
--   LEGAIA_ARM_ROUND    injects and LEGAIA_SETREG writes wait for the round
--                       counter ctx[+0x28A] to reach this (0 = from the start)
--   LEGAIA_POKE_AT      `;`-separated `vsync:spec=value`, written on that vsync
--                       from the load whatever the game mode
--   LEGAIA_WHEN         `spec=value`: the first battle vsync it holds, write
--   LEGAIA_WHEN_POKE    this `spec=value` list once (logged as `when`)
--   LEGAIA_INJECT_STATE action state the party inject waits for (0x0A)
--   LEGAIA_SAMPLE       `;`-separated `name=spec`: read every battle vsync;
--                       samples.csv gets a row whenever one of them, the
--                       menu flow ctx[+6], the action state ctx[+7], the
--                       acting seat ctx[+0x13] or the round ctx[+0x28A] moves
--   LEGAIA_EXEC         `;`-separated `addr[@label]`: exec breakpoints, each
--                       hit a hits.csv row (pc, ra, a0..a3, v0, v1, s0..s7)
--   LEGAIA_SETREG       `;`-separated `addr:reg=value[:times][@loader]`: at
--                       that instruction write the register (times default 1;
--                       0 = every hit), only while the cast-module loader byte
--                       0x8007BC4C holds `loader` when one is given (PROT
--                       entry - 895: a module-window address is shared),
--                       logged to hits.csv as `setreg`
--   LEGAIA_WRITE        `;`-separated specs: write breakpoints (width from the
--                       suffix), each store a hits.csv row; seat / node /
--                       record specs arm on the first vsync they resolve
--   LEGAIA_RING         command-ring answer: SPIRIT (Down, default), ATTACK
--                       (Left, then the seat's LEGAIA_ARTS tokens and Cross in
--                       the arts entry: the manual entry), NONE (no menu input)
--   LEGAIA_SEAT_RING    comma per-seat override of LEGAIA_RING (`SPIRIT,,ATTACK`)
--   LEGAIA_ARTS         comma per-seat direction tokens typed in the arts entry
--                       (1 Left, 2 Right, 3 Down, 4 Up), `,,33`
--   LEGAIA_PAD          `;`-separated `vsync:BUTTON:len` presses, from load
--   LEGAIA_TAIL         vsyncs to run after the battle mode is left (120)
--   LEGAIA_RAM_AT       comma vsyncs: ram_<v>.bin and state_<v>.rawsstate
--   LEGAIA_SHOT_AT      comma vsyncs: the displayed frame as shot_<v>.raw + .raw.meta
--   LEGAIA_STOP_ON_EXEC stop LEGAIA_TAIL vsyncs after this exec label first hits
--
-- Outputs (probe.out_path): flow.csv, samples.csv, hits.csv, inject.log,
-- summary.txt. These hold retail RAM values: never commit them.
package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local probe = require("probe")

local SSTATE  = probe.getenv("LEGAIA_SSTATE", "")
local FRAMES  = probe.getenv_num("LEGAIA_FRAMES", 6000)

local CTX_PTR   = 0x8007BD24
local ACTORS    = 0x801C9370
local RECORDS   = 0x801C9348
local GAME_MODE = 0x8007B83C
local MONSTER_IDS = 0x8007BD0C
-- The cast-module loader's resident id: a breakpoint inside the shared module
-- window 0x801F69D8.. fires for whichever module is paged in, so hits.csv
-- carries this byte to say which one.
local LOADER_ID = 0x8007BC4C

-- Every knob lives on one table: Lua caps a closure at 60 upvalues.
local F = {
    force_row = probe.getenv("LEGAIA_FORCE_ROW", ""),
    inject_state = probe.getenv_num("LEGAIA_INJECT_STATE", 0x0A),
    ring = string.upper(probe.getenv("LEGAIA_RING", "SPIRIT")),
    tail = probe.getenv_num("LEGAIA_TAIL", 120),
    tough = probe.getenv_num("LEGAIA_TOUGH", 0) ~= 0,
    arm_round = probe.getenv_num("LEGAIA_ARM_ROUND", 0),
    hold_round = probe.getenv_num("LEGAIA_HOLD_ROUND", 0),
    seat_ring = {}, arts = {}, art_i = 1,
    stop_on = probe.getenv("LEGAIA_STOP_ON_EXEC", ""),
    pokes = {}, holds = {}, inject_pokes = {}, injects = {}, samples = {},
    execs = {}, setregs = {}, writes = {}, pads = {}, ram_at = {},
    poked = false, battle_seen = false, left_at = nil, stop_at = nil,
    forced = false, last_key = nil, last_flow = nil, next_press = 0, held = nil,
    hits = 0, rows = 0,
}

local function u8(a) return probe.read_u8(a) or 0 end
local function u16(a) return probe.read_u16(a) or 0 end
local function u32(a) return probe.read_u32(a) or 0 end
local function ok_ptr(p) return p >= 0x80000000 and p < 0x80200000 end
local function tou32(v)
    v = tonumber(v) or 0
    if v < 0 then v = v + 0x100000000 end
    return v
end
local function ctxp()
    local c = u32(CTX_PTR)
    if ok_ptr(c) then return c end
    return nil
end
local function actor(s)
    local p = u32(ACTORS + 4 * s)
    if ok_ptr(p) then return p end
    return nil
end

-- A spec string -> { base = "abs"|"s"|"r"|"ctx"|"n", idx, off, w, text }.
local function parse_spec(text)
    local body, w = string.match(text, "^%s*(.-)/(%d)%s*$")
    if body == nil then body, w = string.match(text, "^%s*(.-)%s*$"), "1" end
    local sp = { w = tonumber(w), text = body }
    local kind, idx, off = string.match(body, "^([srn])(%d)%+(.+)$")
    if kind ~= nil then
        sp.base, sp.idx, sp.off = kind, tonumber(idx), tonumber(off)
    elseif string.match(body, "^ctx%+") then
        sp.base, sp.off = "ctx", tonumber(string.sub(body, 5))
    else
        sp.base, sp.off = "abs", tonumber(body)
    end
    assert(sp.off ~= nil, "bad spec: " .. text)
    return sp
end

-- The address a spec names now, or nil while its base does not exist.
local function resolve(sp)
    if sp.base == "abs" then return sp.off end
    if sp.base == "ctx" then
        local c = ctxp()
        return c and c + sp.off
    end
    if sp.base == "s" then
        local a = actor(sp.idx)
        return a and a + sp.off
    end
    if sp.base == "n" then
        local a = actor(sp.idx)
        if a == nil then return nil end
        local n = u32(a + 0x22C)
        return ok_ptr(n) and n + sp.off or nil
    end
    local r = u32(RECORDS + 4 * sp.idx)
    return ok_ptr(r) and r + sp.off or nil
end

local function read_spec(sp)
    local a = resolve(sp)
    if a == nil then return nil end
    if a >= 0x1F800000 and a < 0x1F800400 then
        if sp.w == 4 then return probe.read_scratch_u32(a) end
        return probe.read_scratch_u8(a)
    end
    if sp.w == 4 then return u32(a) elseif sp.w == 2 then return u16(a) end
    return u8(a)
end

local function write_spec(sp, v)
    local a = resolve(sp)
    if a == nil then return false end
    if sp.w == 4 then probe.write_u32(a, v)
    elseif sp.w == 2 then probe.write_u16(a, v)
    else probe.write_u8(a, v) end
    return true
end

local function parse_assign_list(s, into)
    for item in string.gmatch(s, "[^;]+") do
        local lhs, rhs = string.match(item, "^%s*(.-)%s*=%s*(.-)%s*$")
        if lhs ~= nil then into[#into + 1] = { sp = parse_spec(lhs), v = tonumber(rhs) } end
    end
end

parse_assign_list(probe.getenv("LEGAIA_POKE", ""), F.pokes)
parse_assign_list(probe.getenv("LEGAIA_HOLD", ""), F.holds)
parse_assign_list(probe.getenv("LEGAIA_INJECT_POKE", ""), F.inject_pokes)
-- LEGAIA_WHEN `spec=value` gates LEGAIA_WHEN_POKE: written once, on the first
-- battle vsync the spec reads that value (a cast module's phase, say).
-- LEGAIA_POKE_AT `vsync:spec=value;..`: written on that vsync from the load,
-- in any game mode (a pause-menu run has no battle to wait for).
F.poke_at = {}
for item in string.gmatch(probe.getenv("LEGAIA_POKE_AT", ""), "[^;]+") do
    local v, lhs, rhs = string.match(item, "^%s*(%d+):(.-)%s*=%s*(.-)%s*$")
    if v ~= nil then F.poke_at[#F.poke_at + 1] = { at = tonumber(v), sp = parse_spec(lhs), v = tonumber(rhs) } end
end
F.when_pokes = {}
parse_assign_list(probe.getenv("LEGAIA_WHEN_POKE", ""), F.when_pokes)
do
    local lhs, rhs = string.match(probe.getenv("LEGAIA_WHEN", ""), "^%s*(.-)%s*=%s*(.-)%s*$")
    if lhs ~= nil then F.when = { sp = parse_spec(lhs), v = tonumber(rhs) } end
end
for item in string.gmatch(probe.getenv("LEGAIA_INJECT", ""), "[^;]+") do
    local f = {}
    for v in string.gmatch(item, "[^:]+") do f[#f + 1] = tonumber(v) end
    F.injects[#F.injects + 1] = { seat = f[1], cat = f[2], id = f[3], target = f[4], left = f[5] or 1,
        from_round = f[6] or 0 }
end
for item in string.gmatch(probe.getenv("LEGAIA_SAMPLE", ""), "[^;]+") do
    local name, spec = string.match(item, "^%s*(.-)%s*=%s*(.-)%s*$")
    if name ~= nil then F.samples[#F.samples + 1] = { name = name, sp = parse_spec(spec) } end
end
for item in string.gmatch(probe.getenv("LEGAIA_EXEC", ""), "[^;]+") do
    local addr, label = string.match(item, "^%s*([^@]+)@?(.-)%s*$")
    F.execs[#F.execs + 1] = { addr = tonumber(addr), label = label ~= "" and label or addr }
end
for item in string.gmatch(probe.getenv("LEGAIA_SETREG", ""), "[^;]+") do
    local body, ldr = string.match(item, "^%s*([^@]+)@?(%d*)%s*$")
    local addr, reg, val, times = string.match(body, "^([^:]+):(%w+)=([^:]+):?(%d*)$")
    if addr ~= nil then
        F.setregs[#F.setregs + 1] = { addr = tonumber(addr), reg = reg, v = tonumber(val),
            left = times ~= "" and tonumber(times) or 1, loader = ldr ~= "" and tonumber(ldr) or nil }
    end
end
for item in string.gmatch(probe.getenv("LEGAIA_WRITE", ""), "[^;]+") do
    F.writes[#F.writes + 1] = { sp = parse_spec(item), armed = false }
end
for item in string.gmatch(probe.getenv("LEGAIA_PAD", ""), "[^;]+") do
    local v, b, len = string.match(item, "^%s*(%d+):(%w+):?(%d*)%s*$")
    if v ~= nil then
        F.pads[#F.pads + 1] = { at = tonumber(v), btn = probe.BTN[string.upper(b)],
            len = len ~= "" and tonumber(len) or 4 }
    end
end
for v in string.gmatch(probe.getenv("LEGAIA_RAM_AT", ""), "[^,]+") do F.ram_at[tonumber(v)] = true end
do
    local k = 0
    for v in string.gmatch(probe.getenv("LEGAIA_SEAT_RING", "") .. ",", "([^,]*),") do
        if v ~= "" then F.seat_ring[k] = string.upper(v) end
        k = k + 1
    end
    k = 0
    for v in string.gmatch(probe.getenv("LEGAIA_ARTS", "") .. ",", "([^,]*),") do
        F.arts[k] = v; k = k + 1
    end
end
F.shot_at = {}
for v in string.gmatch(probe.getenv("LEGAIA_SHOT_AT", ""), "[^,]+") do F.shot_at[tonumber(v)] = true end

local flow_csv, sample_csv, hit_csv, inject_log
F.vsync = 0

local REGS = { "a0", "a1", "a2", "a3", "v0", "v1", "s0", "s1", "s2", "s3", "s4", "s5", "s6", "s7" }
local function hit_row(kind, label, extra)
    local R = PCSX.getRegisters()
    local n = R.GPR.n
    local cols = {}
    for _, r in ipairs(REGS) do cols[#cols + 1] = string.format("%08X", tou32(n[r])) end
    local c = ctxp()
    F.hits = F.hits + 1
    hit_csv:row("%d,%s,%s,%d,%d,%d,0x%08X,0x%08X,%s,%s", F.vsync, kind, label,
        c and u8(c + 7) or -1, c and u8(c + 0x13) or -1, u8(LOADER_ID), tou32(R.pc), tou32(n.ra),
        table.concat(cols, ","), extra or "")
end

-- Injects and register writes wait for round ctx[+0x28A] >= LEGAIA_ARM_ROUND.
local function armed_round()
    if F.arm_round <= 0 then return true end
    local c = ctxp()
    return c ~= nil and u8(c + 0x28A) >= F.arm_round
end

local function battle_mode()
    local m = u8(GAME_MODE)
    return m == 0x14 or m == 0x15
end

-- The battle menus: the harvester's answers (autorun_battle_harvest.lua).
local function drive_menus(c)
    local flow = u8(c + 6)
    if flow ~= F.last_flow then
        F.last_flow = flow
        F.next_press = F.vsync + 10
    end
    if flow == 0xFF or F.vsync < F.next_press or F.ring == "NONE" then return end
    local seat = u8(c + 0x13)
    local ring = F.seat_ring[seat] or F.ring
    local btn, wait = probe.BTN.CROSS, 20
    if flow == 0x28 then
        btn = ring == "ATTACK" and probe.BTN.LEFT or probe.BTN.DOWN
        F.art_i = 1
    elseif flow == 0x78 and ring == "ATTACK" then
        btn = probe.BTN.RIGHT
    elseif flow == 0x50 and ring == "ATTACK" then
        -- The arts entry: the seat's direction tokens (1 Left, 2 Right,
        -- 3 Down, 4 Up), then Cross commits (autorun_battle_harvest.lua).
        local tok = string.sub(F.arts[seat] or "", F.art_i, F.art_i)
        if tok ~= "" then
            btn = ({ probe.BTN.LEFT, probe.BTN.RIGHT, probe.BTN.DOWN, probe.BTN.UP })[tonumber(tok)]
            F.art_i = F.art_i + 1
            wait = 14
        end
    end
    probe.pad_force(btn)
    F.held, F.held_until = btn, F.vsync + 4
    F.next_press = F.vsync + wait
end

-- samples.csv: a row whenever the flow key or a sampled value moves. Outside
-- the battle modes (field, pause menu) the four flow columns read -1.
local function sample_row(elapsed, c)
    local vals = {}
    for _, s in ipairs(F.samples) do
        local v = read_spec(s.sp)
        vals[#vals + 1] = v == nil and "-" or tostring(v)
    end
    local row = "-1,-1,-1,-1"
    if c ~= nil and battle_mode() then
        row = string.format("%d,%d,%d,%d", u8(c + 6), u8(c + 7), u8(c + 0x13), u8(c + 0x28A))
    end
    if #vals > 0 then row = row .. "," .. table.concat(vals, ",") end
    if row ~= F.last_row then
        F.last_row = row
        F.rows = F.rows + 1
        sample_csv:row("%d,%s", elapsed, row)
    end
end

local function arm_writes(abs_only)
    for _, w in ipairs(F.writes) do
        if not w.armed and (not abs_only or w.sp.base == "abs") then
            local a = resolve(w.sp)
            if a ~= nil then
                w.armed = true
                probe.arm_breakpoint(a, "Write", w.sp.w, "w_" .. w.sp.text, function()
                    hit_row("write", w.sp.text, string.format("addr=0x%08X", a))
                end)
            end
        end
    end
end

local function apply_list(list)
    local all = true
    for _, p in ipairs(list) do
        if not write_spec(p.sp, p.v) then all = false end
    end
    return all
end

local function do_inject(inj, a, how)
    if how == "pick" then
        probe.write_u8(a + 0x1DE, inj.cat)
        probe.write_u8(a + 0x1DF, inj.id)
        probe.write_u8(a + 0x1DD, inj.target)
        apply_list(F.inject_pokes)
    end
    inj.left = inj.left - 1
    inject_log:row("%d,%s,%d,%d,0x%02X,%d", F.vsync, how, inj.seat, inj.cat, inj.id, inj.target)
end

probe.run({
    sstate = SSTATE, capture_frames = FRAMES,
    on_arm = function()
        probe.env.write_manifest("autorun_forced_battle.lua", {
            sstate = SSTATE, force_row = F.force_row,
            poke = probe.getenv("LEGAIA_POKE", ""), hold = probe.getenv("LEGAIA_HOLD", ""),
            inject = probe.getenv("LEGAIA_INJECT", ""), sample = probe.getenv("LEGAIA_SAMPLE", ""),
            exec = probe.getenv("LEGAIA_EXEC", ""), setreg = probe.getenv("LEGAIA_SETREG", ""),
            write = probe.getenv("LEGAIA_WRITE", ""), ring = F.ring,
        })
        flow_csv = probe.csv_open(probe.out_path("flow.csv"),
            "vsync,mode,flow,st7,acting,round,cursor,ids,hp3,hp4,hp5,hp0,hp1,hp2")
        local names = {}
        for _, s in ipairs(F.samples) do names[#names + 1] = s.name end
        sample_csv = probe.csv_open(probe.out_path("samples.csv"),
            "vsync,flow,st7,acting,round" .. (#names > 0 and "," .. table.concat(names, ",") or ""))
        local rh = {}
        for _, r in ipairs(REGS) do rh[#rh + 1] = r end
        hit_csv = probe.csv_open(probe.out_path("hits.csv"),
            "vsync,kind,label,st7,acting,loader,pc,ra," .. table.concat(rh, ",") .. ",extra")
        inject_log = probe.csv_open(probe.out_path("inject.csv"), "vsync,how,seat,cat,id,target")
        F.resume = PCSX.Events.createEventListener("ExecutionFlow::Pause", function() PCSX.resumeEmulator() end)
        if F.force_row ~= "" then
            probe.arm_breakpoint(0x801DA600, "Exec", 4, "forcerow", function()
                local p = tou32(PCSX.getRegisters().GPR.n.v0)
                if not ok_ptr(p) then return end
                local i = 0
                for b in string.gmatch(F.force_row, "[^,]+") do
                    probe.write_u8(p + i, tonumber(b)); i = i + 1
                end
                F.forced = true
                hit_row("forcerow", F.force_row, string.format("row=0x%08X", p))
            end)
        end
        for _, e in ipairs(F.execs) do
            probe.arm_breakpoint(e.addr, "Exec", 4, "x_" .. e.label, function()
                hit_row("exec", e.label)
                if e.label == F.stop_on and F.stop_at == nil then F.stop_at = F.vsync + F.tail end
            end)
        end
        for _, s in ipairs(F.setregs) do
            probe.arm_breakpoint(s.addr, "Exec", 4, string.format("setreg_%08X", s.addr), function()
                if (s.left == 0 and s.once_done) or not armed_round() then return end
                if s.loader ~= nil and u8(LOADER_ID) ~= s.loader then return end
                local R = PCSX.getRegisters()
                local was = tou32(R.GPR.n[s.reg])
                R.GPR.n[s.reg] = s.v
                hit_row("setreg", string.format("%s=%d", s.reg, s.v), string.format("was=%d", was))
                if s.left > 0 then
                    s.left = s.left - 1
                    if s.left == 0 then s.once_done = true end
                end
            end)
        end
        local monster_injects = false
        for _, inj in ipairs(F.injects) do
            if inj.seat >= 3 then monster_injects = true end
        end
        if monster_injects then
            -- FUN_801DABA4's monster arm, the instruction after the AI pick
            -- `jal 0x801E9FD4` (0x801DAF48) and its delay slot: the queue
            -- the pick wrote is final, and FUN_801DB124 reads it next.
            probe.arm_breakpoint(0x801DAF50, "Exec", 4, "monsterpick", function()
                local c = ctxp()
                if c == nil then return end
                local seat = u8(c + 0x274)
                for _, inj in ipairs(F.injects) do
                    local a = actor(seat)
                    if inj.seat == seat and inj.left > 0 and a ~= nil and armed_round()
                        and u8(c + 0x28A) >= inj.from_round then
                        do_inject(inj, a, "pick")
                    end
                end
            end)
        end
        return {}
    end,

    on_capture = function(ctx, elapsed)
        F.vsync = elapsed
        if F.held ~= nil and elapsed >= F.held_until then
            probe.pad_release(F.held)
            F.held = nil
        end
        for _, p in ipairs(F.pads) do
            if p.at == elapsed then
                probe.pad_force(p.btn)
                F.held, F.held_until = p.btn, elapsed + p.len
            end
        end
        if F.ram_at[elapsed] then
            local buf = probe.read_bytes(0x80000000, probe.RAM_SIZE)
            if buf ~= nil then
                local fh = io.open(probe.out_path(string.format("ram_%05d.bin", elapsed)), "wb")
                if fh ~= nil then fh:write(tostring(buf)); fh:close() end
            end
            pcall(function()
                local w = PCSX.createSaveState()
                local sh = Support.File.open(probe.out_path(string.format("state_%05d.rawsstate", elapsed)), "TRUNCATE")
                sh:writeMoveSlice(w); sh:close()
            end)
        end
        for _, p in ipairs(F.poke_at) do
            if p.at == elapsed then write_spec(p.sp, p.v) end
        end
        if F.shot_at[elapsed] then
            -- The displayed frame (BGR555, or BGR888 when bpp says 24):
            -- scripts/pcsx-redux/raw2png.py turns it into a PNG.
            local ok, ss = pcall(PCSX.GPU.takeScreenShot)
            if ok and ss ~= nil then
                local fh = io.open(probe.out_path(string.format("shot_%05d.raw", elapsed)), "wb")
                if fh ~= nil then fh:write(tostring(ss.data)); fh:close() end
                local bpp = (ss.bpp == "BPP_24" or (tonumber(ss.bpp) or 16) > 16) and 24 or 16
                local mh = io.open(probe.out_path(string.format("shot_%05d.raw.meta", elapsed)), "w")
                if mh ~= nil then
                    mh:write(string.format("width=%d\nheight=%d\nbpp=%d\n", tonumber(ss.width) or 320,
                        tonumber(ss.height) or 240, bpp))
                    mh:close()
                end
            end
        end
        if F.stop_at ~= nil and elapsed >= F.stop_at then ctx.request_quit = true end
        local c = ctxp()
        if not battle_mode() then
            sample_row(elapsed, nil)
            arm_writes(true)
            if F.battle_seen then
                F.left_at = F.left_at or elapsed
                if elapsed >= F.left_at + F.tail then ctx.request_quit = true end
            end
            -- Results and dialogue boxes outside the battle proper.
            if F.ring ~= "NONE" and #F.pads == 0 and elapsed % 30 == 0 and F.held == nil then
                probe.pad_force(probe.BTN.CROSS)
                F.held, F.held_until = probe.BTN.CROSS, elapsed + 4
            end
            return
        end
        if c == nil or actor(0) == nil then return end
        if F.force_row ~= "" and not F.forced then return end
        F.battle_seen = true
        -- Once, at the first round prompt: the monsters' stats are loaded by
        -- then, so a monster HP written here is not overwritten.
        if not F.poked and u8(c + 6) == 0x1E then F.poked = apply_list(F.pokes) end
        if u8(c + 0x28A) >= F.hold_round then apply_list(F.holds) end
        if F.when ~= nil and not F.when_done and read_spec(F.when.sp) == F.when.v then
            F.when_done = apply_list(F.when_pokes)
            if F.when_done then hit_row("when", F.when.sp.text, "") end
        end
        arm_writes(false)
        local st7, acting = u8(c + 7), u8(c + 0x13)
        -- State 0x0C re-picks the actor, so the seat 0x0A names is not always
        -- the one that acts: rewrite every pending party seat's queue on each
        -- 0x0A, and count an inject used once its seat acts past 0x0C.
        for _, inj in ipairs(F.injects) do
            local a = actor(inj.seat)
            if inj.seat < 3 and inj.left > 0 and a ~= nil and armed_round()
                and u8(c + 0x28A) >= inj.from_round then
                if st7 == F.inject_state and F.inject_v ~= elapsed then
                    probe.write_u8(a + 0x1DE, inj.cat)
                    probe.write_u8(a + 0x1DF, inj.id)
                    probe.write_u8(a + 0x1DD, inj.target)
                    apply_list(F.inject_pokes)
                    inj.pending = true
                elseif inj.pending and acting == inj.seat and u8(c + 6) == 0xFF
                    and st7 > 0x0C and st7 ~= 0xFF then
                    inj.pending = false
                    do_inject(inj, a, "queue")
                end
            end
        end
        if st7 == F.inject_state then F.inject_v = elapsed end
        if F.tough and u8(c + 6) == 0x1E and F.tough_flow ~= 0x1E then
            -- State 0x51 parks on a readout +0x172 that disagrees with the
            -- live HP and the pending delta +0x10: write all three.
            for s = 0, 2 do
                local a = actor(s)
                if a ~= nil and u16(a + 0x14E) > 0 and u16(a + 0x14C) > 0 then
                    probe.write_u16(a + 0x14E, 9999)
                    probe.write_u16(a + 0x14C, 9999)
                    probe.write_u16(a + 0x172, 9999)
                    probe.write_u32(a + 0x10, 0)
                end
            end
        end
        F.tough_flow = u8(c + 6)
        if #F.pads == 0 then drive_menus(c) end
        local ids = string.format("%02X%02X%02X%02X%02X", u8(MONSTER_IDS), u8(MONSTER_IDS + 1),
            u8(MONSTER_IDS + 2), u8(MONSTER_IDS + 3), u8(MONSTER_IDS + 4))
        local function hp(s)
            local a = actor(s)
            return a and u16(a + 0x14C) or -1
        end
        local key = string.format("%d,%d,%d,%d,%d", u8(c + 6), st7, acting, u8(c + 0x28A), u8(c + 0x1A))
        if key ~= F.last_key then
            F.last_key = key
            flow_csv:row("%d,%d,%s,%s,%d,%d,%d,%d,%d,%d", elapsed, u8(GAME_MODE), key, ids,
                hp(3), hp(4), hp(5), hp(0), hp(1), hp(2))
        end
        sample_row(elapsed, c)
    end,

    on_done = function()
        if F.held ~= nil then probe.pad_release(F.held) end
        local fh = io.open(probe.out_path("summary.txt"), "w")
        if fh then
            fh:write(string.format("battle_seen=%d\nforced=%d\nleft_at=%d\nhits=%d\nsample_rows=%d\nvsyncs=%d\n",
                F.battle_seen and 1 or 0, F.forced and 1 or 0, F.left_at or -1, F.hits, F.rows, F.vsync))
            for _, inj in ipairs(F.injects) do
                fh:write(string.format("inject seat=%d id=0x%02X left=%d\n", inj.seat, inj.id, inj.left))
            end
            fh:close()
        end
        PCSX.quit(0)
    end,
})
