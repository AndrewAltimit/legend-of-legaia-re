-- probe/film_frames.lua  -- a film's displayed frames, each with the pass that drew it.
--
-- A vsync's RAM holds the newest pass, not the one on screen: the pacer
-- FUN_80016B6C puts the display on the page the previous DrawOTag drew
-- (PutDispEnv at 0x80017230) and only then draws this pass's table
-- (DrawOTag at 0x80017288). This module counts both as they happen, so a
-- kept frame names its pass from what was recorded and not from a lag.
--
-- Two exec breakpoints in SCUS_942.54 (the addresses probe/displayed.lua reads):
--   0x80017254  straight after the PutDispEnv: the display shows the last
--               table drawn, so `shown` becomes the passes drawn so far
--   0x80017288  the DrawOTag call: pass `n` is complete, and the words it
--               was drawn with are in RAM (one passes.csv row)
-- Pass 0 is the last table drawn before the state was saved, and pass -1 the
-- one on screen in it.
--
-- Outputs beside the film: passes.csv (one row a pass), frames.csv (one row
-- a kept frame: the vsync, the pass shown, its place in frames.raw and its
-- size) and frames.raw (the 16-bit frames, one behind the other). A frame is
-- kept on the first vsync that shows a pass, and again on a later vsync of
-- the same pass only if the picture changed under it.
--
-- LEGAIA_FILM_FOG=1 adds fog.csv: the fog pool each pass was drawn with, its
-- live count and cap, the walk-region box, the emitter's tile span, the
-- smoothed camera offset and the first row of the overworld's curvature table.
--
-- Breakpoints need the interpreter with the debugger: run without --fast.
--
-- Usage (a capture script), under LEGAIA_FILM_FRAMES=1:
--   local film_frames = require("probe.film_frames")
--   on_arm:      film_frames.arm()
--   on_capture:  film_frames.vsync(el)     -- once a vsync, `el` the film's row

local bp   = require("probe.bp")
local mem  = require("probe.mem")
local env  = require("probe.env")

local M = {}

M.WORDS = {
    { "mode", 0x8007B83C, "u8" }, { "rng", 0x80009010, "u32" }, { "step", 0x1F800393, "pad" },
    { "pitch", 0x8007B790, "s16" }, { "yaw", 0x8007B792, "s16" }, { "h", 0x8007B6F4, "s16" },
    { "eye_x", 0x800840B8, "s32" }, { "eye_y", 0x800840BC, "s32" }, { "eye_z", 0x800840C0, "s32" },
    { "focus_x", 0x80089118, "s32" }, { "focus_z", 0x80089120, "s32" },
}

local passes, frames, pixels, fog = nil, nil, nil, nil
-- Before the first flip the display holds the table ahead of pass 0.
local drawn, shown, kept_pass, kept_data, offset, now = 0, -1, -2, nil, 0, 0

local function signed(v, bits)
    v = v or 0
    if v >= 2 ^ (bits - 1) then v = v - 2 ^ bits end
    return v
end

local function word(w)
    if w[3] == "u8" then return mem.read_u8(w[2]) or 0 end
    if w[3] == "pad" then return mem.read_scratch_u8(w[2]) or 0 end
    if w[3] == "s16" then return signed(mem.read_u16(w[2]), 16) end
    if w[3] == "s32" then return signed(mem.read_u32(w[2]), 32) end
    return mem.read_u32(w[2]) or 0
end

-- The live fog records, as `slot:age:rate:x:z:y`.
local function fog_records()
    local pool, out = mem.read_u32(0x8007B7E0) or 0, {}
    if not mem.in_ram(pool) then return "" end
    for i = 0, 0x4F do
        local r = pool + 0xA4 + i * 0x18
        if mem.read_u8(r + 5) ~= 0 then
            out[#out + 1] = string.format("%d:%d:%d:%d:%d:%d", mem.read_u8(r + 4), mem.read_u16(r),
                mem.read_u16(r + 2), signed(mem.read_u32(r + 8), 32), signed(mem.read_u32(r + 12), 32),
                mem.read_u16(r + 16))
        end
    end
    return table.concat(out, " ")
end

-- The first row of the overworld's curvature table, `-` with none built.
local function curve()
    local at = mem.read_u32(0x8007BB04) or 0
    return mem.in_ram(at) and string.format("%d", signed(mem.read_u16(at), 16)) or "-"
end

-- Four signed bytes of the scratchpad, as `a:b:c:d`.
local function tiles(at)
    local b = {}
    for i = 0, 3 do b[i + 1] = string.format("%d", signed(mem.read_scratch_u8(at + i), 8)) end
    return table.concat(b, ":")
end

function M.wanted() return env.getenv("LEGAIA_FILM_FRAMES", "") == "1" end

function M.arm()
    if passes then return end
    passes = assert(io.open(env.out_path("passes.csv"), "w"))
    frames = assert(io.open(env.out_path("frames.csv"), "w"))
    pixels = assert(io.open(env.out_path("frames.raw"), "wb"))
    if env.getenv("LEGAIA_FILM_FOG", "") == "1" then
        fog = assert(io.open(env.out_path("fog.csv"), "w"))
        fog:write("pass,live,cap,box,view,offset,curve,records\n")
    end
    local names = {}
    for i, w in ipairs(M.WORDS) do names[i] = w[1] end
    passes:write("pass,vsync,x,y,z,heading,clip,cursor," .. table.concat(names, ",") .. "\n")
    frames:write("vsync,pass,offset,width,height,bpp\n")
    bp.arm(0x80017254, "Exec", 4, "film_flip", function() shown = drawn end)
    bp.arm(0x80017288, "Exec", 4, "film_draw", function()
        drawn = drawn + 1
        local p = mem.read_u32(0x8007C364)
        local row = { drawn, now, 0, 0, 0, 0, 0, 0 }
        if mem.in_ram(p) then
            row[3], row[4], row[5] = signed(mem.read_u16(p + 0x14), 16), signed(mem.read_u16(p + 0x16), 16),
                signed(mem.read_u16(p + 0x18), 16)
            row[6], row[7], row[8] = signed(mem.read_u16(p + 0x26), 16), signed(mem.read_u16(p + 0x5C), 16),
                signed(mem.read_u16(p + 0x68), 16)
        end
        for _, w in ipairs(M.WORDS) do row[#row + 1] = word(w) end
        for i, v in ipairs(row) do row[i] = string.format("%d", v) end
        passes:write(table.concat(row, ",") .. "\n")
        if fog then
            fog:write(table.concat({ drawn, mem.read_u16(0x8007BCA8), mem.read_u16(0x8007BCB0),
                tiles(0x1F800384), tiles(0x1F8003E8), string.format("%d", signed(mem.read_u32(0x8007BCAC), 32)),
                curve(), fog_records() }, ",") .. "\n")
        end
    end)
end

-- Keep the frame on screen at vsync `el`, where it is a new one.
function M.vsync(el)
    now = el
    if not frames then return end
    local ok, ss = pcall(PCSX.GPU.takeScreenShot)
    if not ok or ss == nil then return end
    local data = tostring(ss.data)
    if shown == kept_pass and data == kept_data then return end
    kept_pass, kept_data = shown, data
    pixels:write(data)
    frames:write(string.format("%d,%d,%d,%d,%d,%d\n", el, shown, offset, ss.width or 320, ss.height or 240,
        (ss.bpp == "BPP_24") and 24 or 16))
    offset = offset + #data
    frames:flush()
end

return M
