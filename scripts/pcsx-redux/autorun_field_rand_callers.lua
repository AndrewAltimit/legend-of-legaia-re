-- autorun_field_rand_callers.lua
--
-- Who draws from the BIOS rand() stream on a field state, vsync by vsync:
-- load a state, leave the pad alone, and count the calls of the SCUS rand
-- thunk FUN_80056798 by return address. The walk film's `rng` column says a
-- film parts from retail on a pass; this says which caller drew more or
-- fewer times there, against the engine's own per-consumer counts.
--
--   bash scripts/pcsx-redux/run_probe.sh --headless \
--     --lua scripts/pcsx-redux/autorun_field_rand_callers.lua \
--     --scenario garmel_field_card_boot --frames 120 --out-dir <dir>
--
-- Env: LEGAIA_SSTATE, LEGAIA_FRAMES, LEGAIA_OUT_DIR, LEGAIA_POKE (the walk
-- film's player seat), LEGAIA_RAM_POKE (its words), LEGAIA_PAGE_AFTER (the cutscene films' pager, so a
-- cutscene film's state is read through its pages); LEGAIA_PAD_SCRIPT holds
-- `A-B:BTN` spans in vsyncs from the load (the walk film's spans), so a
-- state can be read under the same pad its film replays; LEGAIA_CTX_LOG=1
-- also writes contexts.csv (`vsync,node,tick,id,flags,base,pc,wait,cursor,cursor8b,mailbox`:
-- every actor-list node with its tick `+0x0C`, id `+0x50`, flags `+0x10`,
-- record base `+0x90`, PC `+0x9E`, wait `+0x54`, stream cursor `+0x84`,
-- stream wait cursor `+0x8B` and the touch mailbox `DAT_80073F1C`),
-- the record each context stands on a vsync at a time.
-- Output: rand_callers.csv (`vsync,ra,draws,seed`, one row per caller per
-- vsync that drew) and fog_pool.csv (`vsync,live,cap,recs`: the fog pool's
-- live count `_DAT_8007BCA8`, its cap `_DAT_8007BCB0` and every live record
-- as `slot:age:rate:x:z:y`, the rows `LEGAIA_RC_WALK_FOG=1` writes on the
-- engine side), plus `box` (the walk-region box `0x1F800384..87` as
-- `x0:z0:x1:z1`), and spawner_calls.csv (`vsync,tile_x,tile_z,box,view`: every
-- entry to the fog spawner FUN_801D629C with its tile, the box it tests and
-- the emitter's visible-tile span `0x1F8003E8..EB`).
-- Interpreter mode required (exec BP); not for --fast.

package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local probe = require("probe")

local SSTATE = probe.getenv("LEGAIA_SSTATE", "")
local FRAMES = probe.getenv_num("LEGAIA_FRAMES", 120)
local RAND = 0x80056798
local RAND_SEED = 0x80009010

local fh = assert(io.open(probe.out_path("rand_callers.csv"), "w"))
fh:write("vsync,ra,draws,seed\n")

local pool_fh = assert(io.open(probe.out_path("fog_pool.csv"), "w"))
pool_fh:write("vsync,live,cap,recs,box\n")
local spawn_fh = assert(io.open(probe.out_path("spawner_calls.csv"), "w"))
spawn_fh:write("vsync,tile_x,tile_z,box,view\n")
local SPAWNER = 0x801D629C
local vsync_now = 0
local FOG_POOL_PTR, FOG_LIVE, FOG_CAP = 0x8007B7E0, 0x8007BCA8, 0x8007BCB0

local function s16(v) if v >= 0x8000 then return v - 0x10000 end return v end
local function s32(v) if v >= 0x80000000 then return v - 0x100000000 end return v end

local function s8(v) if v >= 0x80 then return v - 0x100 end return v end
local function box()
    return string.format("%d:%d:%d:%d", probe.read_scratch_u8(0x384), probe.read_scratch_u8(0x385),
        probe.read_scratch_u8(0x386), probe.read_scratch_u8(0x387))
end
local function view_window()
    return string.format("%d:%d:%d:%d", s8(probe.read_scratch_u8(0x3E8)), s8(probe.read_scratch_u8(0x3E9)),
        s8(probe.read_scratch_u8(0x3EA)), s8(probe.read_scratch_u8(0x3EB)))
end

local function log_pool(el)
    local pool = probe.read_u32(FOG_POOL_PTR)
    local recs = {}
    if pool ~= nil and probe.in_ram(pool) then
        for i = 0, 0x4F do
            local r = pool + 0xA4 + i * 0x18
            if probe.read_u8(r + 5) ~= 0 then
                recs[#recs + 1] = string.format("%d:%d:%d:%d:%d:%d", probe.read_u8(r + 4),
                    probe.read_u16(r), probe.read_u16(r + 2), s32(probe.read_u32(r + 8)),
                    s32(probe.read_u32(r + 0xC)), s16(probe.read_u16(r + 0x10)))
            end
        end
    end
    pool_fh:write(string.format("%d,%d,%d,%s,%s\n", el, probe.read_u16(FOG_LIVE),
        probe.read_u16(FOG_CAP), table.concat(recs, " "), box()))
    pool_fh:flush()
end

local counts, order = {}, {}

local spans, held = {}, {}
for item in string.gmatch(probe.getenv("LEGAIA_PAD_SCRIPT", ""), "[^,]+") do
    local a, b, name = string.match(item, "^%s*(%d+)-(%d+):(%w+)%s*$")
    local btn = name and probe.BTN[string.upper(name)]
    if a and btn then
        spans[#spans + 1] = { from = tonumber(a), to = tonumber(b), btn = btn }
    end
end
-- LEGAIA_POKE `V:X:Z` entries: the walk film's player seat (its LEGAIA_POKE),
-- so the counts are read on the hand the film's stream deals.
local PLAYER_PTR = 0x8007C364
local pokes = {}
for v, x, z in string.gmatch(probe.getenv("LEGAIA_POKE", ""), "(%d+):(%-?%d+):(%-?%d+)") do
    pokes[tonumber(v)] = { tonumber(x), tonumber(z) }
end
-- LEGAIA_RAM_POKE `V:ADDR:WIDTH:VALUE` entries: the walk film's words.
local ram_pokes = {}
for v, a, w, val in string.gmatch(probe.getenv("LEGAIA_RAM_POKE", ""), "(%d+):(%x+):(%d):(%w+)") do
    v = tonumber(v)
    ram_pokes[v] = ram_pokes[v] or {}
    table.insert(ram_pokes[v], { tonumber(a, 16), tonumber(w), tonumber(val) })
end
-- LEGAIA_PAGE_AFTER: the walk film's pager (`autorun_field_walk_film.lua`),
-- Cross held PAGE_HOLD vsyncs after a page or picker wait has stood
-- PAGE_AFTER, so a cutscene film's state runs the record its film ran.
local GAME_MODE = 0x8007B83C
local PAGE_AFTER = probe.getenv_num("LEGAIA_PAGE_AFTER", 0)
local PAGE_HOLD = 4
local PAGE_WAITS = { [0x12] = true, [0x14] = true, [0x16] = true, [0x18] = true, [0x19] = true, [0x100] = true }
local page_state, page_stood = 1, 0
local function page_press(state)
    if state ~= page_state then page_state, page_stood = state, 0 end
    if not PAGE_WAITS[state] then return false end
    page_stood = page_stood + 1
    local down = page_stood > PAGE_AFTER
    if page_stood == PAGE_AFTER + PAGE_HOLD then page_stood = 0 end
    return down
end
local function drive_pad(el)
    for _, p in ipairs(ram_pokes[el] or {}) do
        local write = ({ [1] = probe.write_u8, [2] = probe.write_u16, [4] = probe.write_u32 })[p[2]]
        write(p[1], p[3])
    end
    if pokes[el] then
        local pl = probe.read_u32(PLAYER_PTR)
        if probe.in_ram(pl) then
            probe.write_u16(pl + 0x14, pokes[el][1] % 0x10000)
            probe.write_u16(pl + 0x18, pokes[el][2] % 0x10000)
        end
    end
    local want = {}
    for _, sp in ipairs(spans) do
        if el >= sp.from and el < sp.to then want[sp.btn] = true end
    end
    if PAGE_AFTER > 0 and probe.read_u32(GAME_MODE) % 256 == 3 then
        local state = (probe.read_u32(0x801F2734) or 1) % 256
        if (probe.read_u32(0x8007B450) or 0) > 1 then state = 0x100 end
        if page_press(state) then want[probe.BTN.CROSS] = true end
    end
    for btn, _ in pairs(held) do
        if not want[btn] then probe.pad_release(btn); held[btn] = nil end
    end
    for btn, _ in pairs(want) do
        if not held[btn] then probe.pad_force(btn); held[btn] = true end
    end
end

local ctx_fh = nil
if probe.getenv("LEGAIA_CTX_LOG", "") ~= "" then
    ctx_fh = assert(io.open(probe.out_path("contexts.csv"), "w"))
    ctx_fh:write("vsync,node,tick,id,flags,base,pc,wait,cursor,cursor8b,mailbox\n")
end
-- LEGAIA_CTX_PASS=1: passes.csv, the same rows taken as each game frame's
-- actor walk starts (FUN_8002519C entered on list 0, `a0` the head node
-- `*0x8007C34C`), keyed `vsync.pass`.
-- A vsync sample can land inside a pass that spans the interrupt; a pass row
-- is whole, so it dates a record's release against the mover's last step.
local pass_fh, pass_n = nil, 0
if probe.getenv("LEGAIA_CTX_PASS", "") ~= "" then
    pass_fh = assert(io.open(probe.out_path("passes.csv"), "w"))
    pass_fh:write("vsync_pass,node,tick,id,flags,base,pc,wait,cursor,cursor8b,mailbox,c9c,step\n")
end

local function log_contexts(el, fh_out)
    local out = fh_out or ctx_fh
    if out == nil then return end
    local seen = {}
    for k = 0, 8 do
        local p = probe.read_u32(0x8007C34C + 4 * k)
        local n = 0
        while p ~= nil and probe.in_ram(p) and n < 256 and not seen[p] do
            seen[p] = true
            local extra = ""
            if out == pass_fh then
                extra = string.format(",%d,%d", s16(probe.read_u16(p + 0x9C)), probe.read_scratch_u8(0x393))
            end
            out:write(string.format("%s,%08X,%08X,%d,%08X,%08X,%d,%d,%d,%d,%08X%s\n", el, p,
                probe.read_u32(p + 0x0C), probe.read_u16(p + 0x50), probe.read_u32(p + 0x10),
                probe.read_u32(p + 0x90), s16(probe.read_u16(p + 0x9E)), s16(probe.read_u16(p + 0x54)),
                probe.read_u16(p + 0x84), probe.read_u8(p + 0x8B), probe.read_u32(0x80073F1C), extra))
            p = probe.read_u32(p)
            n = n + 1
        end
    end
    out:flush()
end


probe.run({
    sstate = SSTATE,
    capture_frames = FRAMES,
    on_arm = function()
        probe.env.write_manifest("autorun_field_rand_callers.lua",
            { sstate = SSTATE, frames = FRAMES })
        probe.arm_breakpoint(RAND, "Exec", 4, "rand", function()
            local ra = PCSX.getRegisters().GPR.n.ra
            if ra < 0 then ra = ra + 0x100000000 end
            if counts[ra] == nil then
                counts[ra] = 0
                order[#order + 1] = ra
            end
            counts[ra] = counts[ra] + 1
        end)
        if pass_fh ~= nil then
            probe.arm_breakpoint(0x8002519C, "Exec", 4, "actor_walk", function()
                local a0 = PCSX.getRegisters().GPR.n.a0
                if a0 < 0 then a0 = a0 + 0x100000000 end
                if a0 == probe.read_u32(0x8007C34C) then
                    pass_n = pass_n + 1
                    log_contexts(string.format("%d.%d", vsync_now, pass_n), pass_fh)
                end
            end)
        end
        probe.arm_breakpoint(SPAWNER, "Exec", 4, "fog_spawner", function()
            local g = PCSX.getRegisters().GPR.n
            spawn_fh:write(string.format("%d,%d,%d,%s,%s\n", vsync_now, g.a0, g.a1, box(), view_window()))
        end)
        return {}
    end,
    on_capture = function(_, el)
        drive_pad(el)
        log_contexts(el)
        vsync_now = el + 1
        for _, ra in ipairs(order) do
            fh:write(string.format("%d,%08X,%d,%08x\n", el, ra, counts[ra],
                probe.read_u32(RAND_SEED)))
        end
        fh:flush()
        counts, order = {}, {}
        log_pool(el)
        spawn_fh:flush()
    end,
})
