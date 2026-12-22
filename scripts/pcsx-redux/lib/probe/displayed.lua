-- probe/displayed.lua  -- the displayed-frame sidecar written beside a state.
--
-- A state's RAM is newer than the frame on its screen: the pacer FUN_80016B6C
-- puts the display on the page the previous pass's DrawOTag drew
-- (PutDispEnv at 0x80017230) and then draws this pass's table into the other
-- (DrawOTag at 0x80017288). Words the frame was drawn with that a later pass
-- overwrote - the shake's jitter pair, the follow ease's camera words, the
-- fog walk's eased offset, the pad controller's stored heading - are not in
-- the state. This module records them as the passes run and writes them
-- beside the state, so the retail-compare seat reads them instead of
-- rewinding from RAM (docs/tooling/retail-compare/seeding.md, "The displayed
-- frame's sidecar").
--
-- Seven exec breakpoints, all in SCUS_942.54:
--   0x800172C0  FUN_800172C0 entry, the view build: the camera words it reads
--               (pitch / yaw / roll 0x8007B790, H 0x8007B6F4, TR 0x800840B8,
--               focus 0x80089118) and its caller's ra (the site: 0x801D0F98
--               build A, 0x801D185C build B, 0x80016678 build C)
--   0x80026F50  FUN_80026F50 entry, the battle's view build (mode 0x15,
--               called from FUN_80026CE4 with ra 0x80026DE8): the same words
--   0x800583C8  LoadImage, called from FUN_80019D50 (ra 0x8001A038): a
--               cycled CLUT cell's upload, its rect and texels (`cell` rows)
--   0x8003F3FC  FUN_8003F3FC entry, the fog walk: the eased offset
--               _DAT_8007BCAC it subtracts (lw v0,0x994(gp) at 0x8003F448)
--   0x80017254  the pacer's PutDrawEnv call, straight after its PutDispEnv
--               (0x80017230) flipped the display onto the page the
--               previous pass drew
--   0x80017288  the pacer's DrawOTag call: this pass's table is complete
--   0x8003F348  FUN_8003F348 entry, the pool walk: the live fog records
-- (`fogrec` rows), and at the frame driver's view build the draw-kind-4
-- parts (`part` rows, with the ring-shape words +0xB4/+0xB6/+0xB8/+0xBA/+0xC8
-- and the mode word +0x9E; a `ppose` row with a mode-6 part's packed pose)
-- and the draw-kind-5 mesh parts (`mpart` rows);
-- see fog_records() and parts() below; and the field actors (`actor` rows,
-- each placement's and placed object's position, angles and clip words; see
-- actors()).
-- At the pacer's DrawOTag of a battle pass, the seats' tint words and poses
-- (`tint` and `body` rows; see tints()).
-- Every row also carries the shake (amplitude _DAT_8007B630, the pair at the
-- scene control block *(0x801C6EA4) +0x18 / +0x1C, FUN_801D9D30) and the
-- player node *(0x8007C364)'s +0x14 / +0x16 / +0x18 and heading +0x26 (the
-- word FUN_801D01B0 stores at 0x801D04C4..0x801D0548), and its clip words:
-- the flag word +0x10 (party bank bit), the clip +0x5C, the clip flags +0x62,
-- the cursor +0x68 and the rate +0x6A (the anim tick FUN_800204F8's).
--
-- A pass is the rows from one DrawOTag up to and including the next; `pass`
-- counts DrawOTag calls since arming.
--
-- The frame driver FUN_80016444 runs the update sweeps (FUN_8002519C), then
-- build C (0x80016670), then the actor draw passes (FUN_8001D140) and the
-- pacer, so the words a pass draws with are the ones its `draw` row holds;
-- the `build` rows show where inside the pass they moved. The `save` row
-- closes the file: the displayed pass is the one before the pass holding the
-- last `flip` row.
--
-- Breakpoints need the interpreter with the debugger (run_probe.sh without
-- --fast / --timing); under --fast no row is recorded and no file is written.
--
-- Usage (a capture script):
--   local displayed = require("probe.displayed")
--   on_arm:      displayed.arm()          -- before the state loads
--   after save:  displayed.write(path)    -- writes <path>.displayed.csv
-- Armed for every probe when LEGAIA_DISPLAYED_SIDECAR=1 (sm.run arms it, and
-- the capture scripts' checkpoints write it).

local bp  = require("probe.bp")
local mem = require("probe.mem")

local M = {}

M.SUFFIX = ".displayed.csv"
M.HEADER = "event,pass,site,pitch,yaw,roll,h,eye_x,eye_y,eye_z,focus_x,focus_y,focus_z,"
    .. "amp,pair_x,pair_y,offset_ease,player_x,player_y,player_z,heading,node_flags,clip,clip_flags,cursor,rate"

-- Passes kept: the displayed one is one or two behind the newest, and a state
-- saved mid-pass holds a partial pass of its own.
local KEEP_PASSES = 6

local rows = {}
local pass = 0
local fog_seen = -1
local armed = false

local function s16(v) if v == nil then return 0 end; v = v % 0x10000; if v >= 0x8000 then v = v - 0x10000 end; return v end
local function s32(v) if v == nil then return 0 end; v = v % 0x100000000; if v >= 0x80000000 then v = v - 0x100000000 end; return v end
local function ok_ptr(p) return p ~= nil and p >= 0x80000000 and p < 0x80200000 end

local function row(event, site)
    local amp = s32(mem.read_u32(0x8007B630))
    local blk = mem.read_u32(0x801C6EA4)
    local px, py = 0, 0
    if ok_ptr(blk) then
        px = s32(mem.read_u32(blk + 0x18))
        py = s32(mem.read_u32(blk + 0x1C))
    end
    local pl = mem.read_u32(0x8007C364)
    local x, y, z, h = 0, 0, 0, 0
    local nf, clip, cf, cur, rate = 0, 0, 0, 0, 0
    if ok_ptr(pl) then
        nf = mem.read_u32(pl + 0x10) or 0
        clip = mem.read_u16(pl + 0x5C) or 0
        cf = mem.read_u16(pl + 0x62) or 0
        cur = s16(mem.read_u16(pl + 0x68))
        rate = s16(mem.read_u16(pl + 0x6A))
        x = s16(mem.read_u16(pl + 0x14))
        y = s16(mem.read_u16(pl + 0x16))
        z = s16(mem.read_u16(pl + 0x18))
        h = s16(mem.read_u16(pl + 0x26))
    end
    rows[#rows + 1] = string.format(
        "%s,%d,0x%08X,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d",
        event, pass, site or 0,
        s16(mem.read_u16(0x8007B790)), s16(mem.read_u16(0x8007B792)), s16(mem.read_u16(0x8007B794)),
        s32(mem.read_u32(0x8007B6F4)),
        s32(mem.read_u32(0x800840B8)), s32(mem.read_u32(0x800840BC)), s32(mem.read_u32(0x800840C0)),
        s32(mem.read_u32(0x80089118)), s32(mem.read_u32(0x8008911C)), s32(mem.read_u32(0x80089120)),
        amp, px, py, s32(mem.read_u32(0x8007BCAC)), x, y, z, h, nf, clip, cf, cur, rate)
end

-- The fog pool as the pool walk FUN_8003F348 finds it on entry: the pool
-- *(0x8007B7E0), its slot count +2, records from +0xA4 at a stride of 0x18,
-- a record walked (FUN_8003F3FC) when its alive byte +5 is up
-- (0x8003F348..0x8003F3D4). One `fogrec` row per live record: the slot index
-- and age +0, rate +2, slot byte +4, alive +5, drift +6 / +7, x +8, z +0xC,
-- y +0x10, grey +0x14.
local function fog_records()
    local pool = mem.read_u32(0x8007B7E0)
    if not ok_ptr(pool) then return end
    local n = mem.read_u16(pool + 2) or 0
    if n > 0x50 then n = 0x50 end
    for i = 0, n - 1 do
        local r = pool + 0xA4 + i * 0x18
        local alive = mem.read_u8(r + 5) or 0
        if alive ~= 0 then
            local vx = mem.read_u8(r + 6) or 0; if vx >= 0x80 then vx = vx - 0x100 end
            local vz = mem.read_u8(r + 7) or 0; if vz >= 0x80 then vz = vz - 0x100 end
            rows[#rows + 1] = string.format("fogrec,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d",
                pass, i, mem.read_u16(r) or 0, mem.read_u16(r + 2) or 0, mem.read_u8(r + 4) or 0,
                alive, vx, vz, s32(mem.read_u32(r + 8)), s32(mem.read_u32(r + 0xC)),
                s16(mem.read_u16(r + 0x10)), mem.read_u8(r + 0x14) or 0)
        end
    end
end

-- The draw-kind-4 parts (tick FUN_80021DF4, +0x56 == 4, not halted +0x10 & 8)
-- on the actor lists (heads 0x8007C34C, nine lists, linked through +0), as
-- the frame driver's view build finds them: after the update sweeps, ahead
-- of the draw passes. One `part` row each: node, record +0x48, position
-- +0x14 / +0x16 / +0x18, banks +0x24..+0x28, scale +0x72, colour +0x74,
-- level +0x78.
local function parts()
    local seen = {}
    for k = 0, 8 do
        local p = mem.read_u32(0x8007C34C + 4 * k)
        local n = 0
        while ok_ptr(p) and n < 512 and not seen[p] do
            seen[p] = true
            if mem.read_u32(p + 0x0C) == 0x80021DF4 and mem.read_u16(p + 0x56) == 4
                and bit.band(mem.read_u32(p + 0x10) or 0, 8) == 0 then
                rows[#rows + 1] = string.format(
                    "part,%d,0x%08X,0x%08X,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d",
                    pass, p, mem.read_u32(p + 0x48) or 0,
                    s16(mem.read_u16(p + 0x14)), s16(mem.read_u16(p + 0x16)), s16(mem.read_u16(p + 0x18)),
                    s16(mem.read_u16(p + 0x24)), s16(mem.read_u16(p + 0x26)), s16(mem.read_u16(p + 0x28)),
                    mem.read_u16(p + 0x72) or 0, mem.read_u32(p + 0x74) or 0, mem.read_u16(p + 0x78) or 0,
                    s16(mem.read_u16(p + 0xB4)), s16(mem.read_u16(p + 0xB6)), s16(mem.read_u16(p + 0xB8)),
                    s16(mem.read_u16(p + 0xBA)), s16(mem.read_u16(p + 0xC8)), mem.read_u16(p + 0x9E) or 0)
                -- A mode-6 part's packed pose (+0x5A == 6): the block +0x4C,
                -- its part count byte at +0, 8-byte entries from +8.
                local block = mem.read_u32(p + 0x4C)
                if s16(mem.read_u16(p + 0x5A)) == 6 and ok_ptr(block) then
                    local count = mem.read_u8(block) or 0
                    if count > 32 then count = 32 end
                    local hex = {}
                    for i = 0, count * 8 - 1 do
                        hex[#hex + 1] = string.format("%02X", mem.read_u8(block + 8 + i) or 0)
                    end
                    rows[#rows + 1] = string.format("ppose,%d,0x%08X,%d,%s",
                        pass, p, count, table.concat(hex))
                end
            end
            -- A mesh part (draw kind +0x56 == 5: a model the stager record
            -- names, drawn through the object path): one `mpart` row, the
            -- `part` row's first twelve columns. Its position, banks, scale,
            -- colour word and level are the part VM's, a pass at a time.
            if mem.read_u32(p + 0x0C) == 0x80021DF4 and mem.read_u16(p + 0x56) == 5
                and bit.band(mem.read_u32(p + 0x10) or 0, 8) == 0 then
                rows[#rows + 1] = string.format(
                    "mpart,%d,0x%08X,0x%08X,%d,%d,%d,%d,%d,%d,%d,%d,%d",
                    pass, p, mem.read_u32(p + 0x48) or 0,
                    s16(mem.read_u16(p + 0x14)), s16(mem.read_u16(p + 0x16)), s16(mem.read_u16(p + 0x18)),
                    s16(mem.read_u16(p + 0x24)), s16(mem.read_u16(p + 0x26)), s16(mem.read_u16(p + 0x28)),
                    mem.read_u16(p + 0x72) or 0, mem.read_u32(p + 0x74) or 0, mem.read_u16(p + 0x78) or 0)
            end
            p = mem.read_u32(p)
            n = n + 1
        end
    end
end

-- The field actors (tick FUN_8003BC08: placements and placed objects) on the
-- actor lists, at the same point as parts(): after the update sweeps ran
-- their walk kernel (FUN_8003774C's face-at and compass legs), motion stream
-- (FUN_80038158) and anim tick, ahead of the draw passes. One `actor` row
-- each: node, flat index +0x50, flag word +0x10, position +0x14 / +0x16 /
-- +0x18, angles +0x24 / +0x26 / +0x28, clip +0x5C, clip flags +0x62, cursor
-- +0x68, rate +0x6A.
local function actors()
    local seen = {}
    for k = 0, 8 do
        local p = mem.read_u32(0x8007C34C + 4 * k)
        local n = 0
        while ok_ptr(p) and n < 512 and not seen[p] do
            seen[p] = true
            if mem.read_u32(p + 0x0C) == 0x8003BC08 then
                rows[#rows + 1] = string.format(
                    "actor,%d,0x%08X,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d",
                    pass, p, mem.read_u16(p + 0x50) or 0, mem.read_u32(p + 0x10) or 0,
                    s16(mem.read_u16(p + 0x14)), s16(mem.read_u16(p + 0x16)), s16(mem.read_u16(p + 0x18)),
                    s16(mem.read_u16(p + 0x24)), mem.read_u16(p + 0x26) or 0, s16(mem.read_u16(p + 0x28)),
                    mem.read_u16(p + 0x5C) or 0, mem.read_u16(p + 0x62) or 0,
                    s16(mem.read_u16(p + 0x68)), s16(mem.read_u16(p + 0x6A)))
            end
            p = mem.read_u32(p)
            n = n + 1
        end
    end
end

-- The battle seats' tint words as a battle pass drew them (mode 0x14 / 0x15
-- at 0x8007B83C; seats off the actor table 0x801C9370): the tint pass
-- FUN_8004A908 packs each seat's lanes +0x04 into its render node's colour
-- word +0x74 and hands the blend +0x0C to the node's weight +0x78 while it
-- is non-zero (0x8004AA24..0x8004AA70), inside the per-actor draw, so at the
-- pacer's DrawOTag the words are the ones this pass drew with. The blend
-- drains 0x20 a vsync in the decay arm of FUN_80050120 and a later pass
-- holds it spent. One `tint` row a seated actor: seat, lanes +0x04, mode
-- word +0x08, blend +0x0C, arm +0x21C, node colour +0x74, node weight +0x78.
-- One `body` row beside it: seat, live pair +0x34 / +0x38, heading +0x46,
-- clip +0x1D9 and the node's cursor +0x68. The node tick has run by the
-- pacer, so these are the words the pass posed and placed the body with.
local function tints()
    local mode = mem.read_u8(0x8007B83C) or 0
    if mode ~= 0x14 and mode ~= 0x15 then return end
    for seat = 0, 7 do
        local a = mem.read_u32(0x801C9370 + 4 * seat)
        if ok_ptr(a) then
            local node = mem.read_u32(a + 0x22C)
            local colour, weight = 0, 0
            if ok_ptr(node) then
                colour = mem.read_u32(node + 0x74) or 0
                weight = mem.read_u16(node + 0x78) or 0
            end
            rows[#rows + 1] = string.format("tint,%d,%d,%d,%d,%d,%d,%d,%d",
                pass, seat, mem.read_u32(a + 0x04) or 0, mem.read_u32(a + 0x08) or 0,
                mem.read_u32(a + 0x0C) or 0, mem.read_u8(a + 0x21C) or 0, colour, weight)
            if ok_ptr(node) then
                local function s16(at)
                    local v = mem.read_u16(at) or 0
                    return v >= 0x8000 and v - 0x10000 or v
                end
                rows[#rows + 1] = string.format("body,%d,%d,%d,%d,%d,%d,%d",
                    pass, seat, s16(a + 0x34), s16(a + 0x38), mem.read_u16(a + 0x46) or 0,
                    mem.read_u8(a + 0x1D9) or 0, mem.read_u16(node + 0x68) or 0)
            end
        end
    end
end

-- Drop rows older than KEEP_PASSES passes.
local function trim()
    local oldest = pass - KEEP_PASSES
    local first = nil
    for i, r in ipairs(rows) do
        local p = tonumber(string.match(r, "^[%a]+,(%d+),"))
        if p ~= nil and p >= oldest then first = i; break end
    end
    if first ~= nil and first > 1 then
        local kept = {}
        for i = first, #rows do kept[#kept + 1] = rows[i] end
        rows = kept
    end
end

function M.arm()
    if armed then return end
    armed = true
    bp.arm(0x800172C0, "Exec", 4, "displayed_view_build", function()
        local r = PCSX.getRegisters()
        local ra = tonumber(r.GPR.n.ra) % 0x100000000
        row("build", ra)
        if ra == 0x80016678 then parts(); actors() end
    end)
    -- The battle's view build (mode 0x15): FUN_80026CE4's call at 0x80026DE0
    -- builds the view matrix off the same camera words (pitch / yaw / roll
    -- 0x8007B790, TR 0x800840B8, focus 0x80089118: 0x80026F60..0x8002707C).
    bp.arm(0x80026F50, "Exec", 4, "displayed_battle_view_build", function()
        local r = PCSX.getRegisters()
        row("build", tonumber(r.GPR.n.ra) % 0x100000000)
    end)
    -- The CLUT-cell uploads: FUN_80019D50 builds a cycled cell's row as a
    -- [x, y, w, h] rect and its texels at the packet cursor *(0x1F8003A0)
    -- and hands them to LoadImage FUN_800583C8 (jal at 0x8001A030, ra
    -- 0x8001A038). One `cell` row per upload: the rect and the texels.
    bp.arm(0x800583C8, "Exec", 4, "displayed_cell_upload", function()
        local r = PCSX.getRegisters()
        if tonumber(r.GPR.n.ra) % 0x100000000 ~= 0x8001A038 then return end
        local rect = tonumber(r.GPR.n.a0) % 0x100000000
        local data = tonumber(r.GPR.n.a1) % 0x100000000
        if not ok_ptr(rect) or not ok_ptr(data) then return end
        local x, y = mem.read_u16(rect) or 0, mem.read_u16(rect + 2) or 0
        local w, h = mem.read_u16(rect + 4) or 0, mem.read_u16(rect + 6) or 0
        if w == 0 or h == 0 or w * h > 4096 then return end
        local hex = {}
        for i = 0, w * h - 1 do
            hex[#hex + 1] = string.format("%04X", mem.read_u16(data + 2 * i) or 0)
        end
        rows[#rows + 1] = string.format("cell,%d,%d,%d,%d,%d,%s", pass, x, y, w, h, table.concat(hex))
    end)
    bp.arm(0x8003F348, "Exec", 4, "displayed_fog_pool", function()
        row("pool", 0)
        fog_records()
    end)
    bp.arm(0x8003F3FC, "Exec", 4, "displayed_fog_walk", function()
        if fog_seen ~= pass then
            fog_seen = pass
            row("fog", 0)
        end
    end)
    bp.arm(0x80017254, "Exec", 4, "displayed_flip", function()
        row("flip", 0)
    end)
    bp.arm(0x80017288, "Exec", 4, "displayed_draw", function()
        row("draw", 0)
        tints()
        pass = pass + 1
        trim()
    end)
end

function M.armed() return armed end

-- Write the ring beside the state at `state_path`; true when written.
function M.write(state_path)
    if not armed or #rows == 0 then return false end
    row("save", 0)
    local out = state_path .. M.SUFFIX
    local fh = io.open(out, "w")
    if fh == nil then
        PCSX.log("[probe] displayed sidecar: cannot open " .. out)
        rows[#rows] = nil
        return false
    end
    fh:write("# legaia displayed-frame sidecar v1\n", M.HEADER, "\n", table.concat(rows, "\n"), "\n")
    fh:close()
    rows[#rows] = nil
    return true
end

return M
