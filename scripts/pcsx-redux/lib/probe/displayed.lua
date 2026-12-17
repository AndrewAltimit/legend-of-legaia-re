-- probe/displayed.lua  -- the displayed-frame sidecar written beside a state.
--
-- A state's RAM is newer than the frame on its screen: the pacer FUN_80016B6C
-- puts the display on the page the previous pass's DrawOTag drew
-- (PutDispEnv at 0x80017254) and then draws this pass's table into the other
-- (DrawOTag at 0x80017288). Words the frame was drawn with that a later pass
-- overwrote - the shake's jitter pair, the follow ease's camera words, the
-- fog walk's eased offset, the pad controller's stored heading - are not in
-- the state. This module records them as the passes run and writes them
-- beside the state, so the retail-compare seat reads them instead of
-- rewinding from RAM (docs/tooling/retail-compare/seeding.md, "The displayed
-- frame's sidecar").
--
-- Four exec breakpoints, all in SCUS_942.54:
--   0x800172C0  FUN_800172C0 entry, the view build: the camera words it reads
--               (pitch / yaw / roll 0x8007B790, H 0x8007B6F4, TR 0x800840B8,
--               focus 0x80089118) and its caller's ra (the site: 0x801D0F98
--               build A, 0x801D185C build B, 0x80016678 build C)
--   0x8003F3FC  FUN_8003F3FC entry, the fog walk: the eased offset
--               _DAT_8007BCAC it subtracts (lw v0,0x994(gp) at 0x8003F448)
--   0x80017254  the pacer's PutDispEnv call: the display flips onto the page
--               the previous pass drew
--   0x80017288  the pacer's DrawOTag call: this pass's table is complete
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
