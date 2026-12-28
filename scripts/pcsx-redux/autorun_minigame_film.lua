-- autorun_minigame_film.lua
--
-- The retail side of the minigame film: load a minigame state, hold a pad
-- schedule, and write a named set of the minigame's RAM words once per vsync.
-- Its engine side is LEGAIA_RC_MINIGAME_FILM on `legaia-engine retail-compare`;
-- scripts/ci/minigame-film.py names the words per minigame and pairs the two
-- sides game frame by game frame. Poll-only, safe under --fast.
--
-- Env: LEGAIA_SSTATE, LEGAIA_FRAMES, LEGAIA_OUT_DIR,
--      LEGAIA_PAD_SCRIPT   `A-B:BTN` spans in vsyncs from the load.
--      LEGAIA_FILM_WORDS   comma-separated `name=ADDR:KIND`, ADDR hex, KIND one
--                          of u8 / s8 / u16 / s16 / u32 / s32; an ADDR in
--                          0x1F800000..0x1F8003FF reads the scratchpad (u8 /
--                          u32 only). `name=*PTR+OFF:KIND` reads through the
--                          word at PTR (both hex), e.g. a sequencer slot's
--                          record off its pointer table.
--      LEGAIA_FILM_POLICY  `fishing_catch`: drive Cross closed-loop on the
--                          fishing globals instead of the spans, as
--                          autorun_fishing_catch_film.lua does (tap it on the
--                          shore, lock the meter at power 0xF00, pump the
--                          cadence 25 held / 40 idle until a fish is on, then
--                          hold it under tension 0xB00 and release it to
--                          0x700); nothing once the catch state 0x1E is up.
--                          `fishing_snap`: the same to the hook, then Cross
--                          held for good, so the tension runs the line out
--                          (the break, state 0x28).
--                          `flee`: run from a fight until it lets go. RIGHT
--                          at the round prompt (battle flow 0x1E) and LEFT at
--                          its confirm (0x32), a tap every 40 vsyncs; a
--                          refused roll plays the round out and asks again.
--
--      LEGAIA_FILM_VOICES  `1`: log the voices an overlay keys or releases
--                          directly (FUN_80065034 / FUN_800653C8 called from
--                          `0x801C0000` up: the reel motor, the dance's
--                          good-step sting, the reel's whirr) in a `voices`
--                          column. Breakpoints: run WITHOUT --fast.
--
--      LEGAIA_FILM_SHOTS   comma-separated vsyncs to keep the displayed frame
--                          on: `shot_<vsync>.raw` (16-bit, the display's own
--                          width) and a `.raw.meta` beside it.
--
--      LEGAIA_SAVE_AT      comma list of vsyncs to keep the whole emulator state
--                          on: `film_<vsync>.rawsstate`.
--
--      LEGAIA_FILM_FRAMES  1: keep every displayed frame beside the rows, each
--                          with the pass that drew it
--                          (lib/probe/film_frames.lua). Breakpoints: run
--                          WITHOUT --fast.
--
-- Output: minigame_film.csv, one row a vsync: `vsync,<name>...,cues,voices,clips`.
-- `cues` is the cue ring's four ids (`0x8007B6D8`, `;`-joined, `-1` empty),
-- whose new ids are the cues stored that vsync. `voices` is the direct voice
-- calls since the last row, `;`-joined (`-` none):
-- `k<voice>:<vab>:<program>:<tone>:<note>` a key, `s<voice>` a release.
-- `clips` (with the voices) is the CD-XA clip starts since the last row, every
-- call of FUN_8003D53C: `<slot>:<channel>:<dur>`. The row ends on the music:
-- the track word, whether the field source plays, its sequence's volume and
-- the score's sounding voices (`word,play,vol,mv`).

package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local probe = require("probe")
local film_frames = require("probe.film_frames")

local SSTATE = probe.getenv("LEGAIA_SSTATE", "")
local FRAMES = probe.getenv_num("LEGAIA_FRAMES", 600)
local SCRIPT = probe.getenv("LEGAIA_PAD_SCRIPT", "")
local WORDS = probe.getenv("LEGAIA_FILM_WORDS", "")
local POLICY = probe.getenv("LEGAIA_FILM_POLICY", "")
local tap, pump, cross, caught = 0, 0, false, false

-- The fishing_catch policy's Cross for this vsync.
local function fishing_cross()
    local st = probe.read_u32(0x801D926C) or 0
    local hooked = probe.read_u32(0x801D91B4) or 0
    local tension = probe.read_u32(0x801D9168) or 0
    local power = probe.read_u32(0x801D9274) or 0
    if st == 0x1E then caught = true end
    if caught then
        cross = false
    elseif st == 0xC then
        tap = (tap + 1) % 40
        cross = tap < 4
    elseif st == 0x14 then
        cross = power >= 0xF00 and not cross
    elseif st ~= 0x19 then
        cross = false
    elseif hooked ~= 0 then
        if POLICY == "fishing_snap" then cross = true
        elseif cross and tension >= 0xB00 then cross = false
        elseif not cross and tension < 0x700 then cross = true end
    else
        pump = (pump + 1) % 65
        cross = pump < 25
    end
    return cross
end

-- The flee policy's button for this vsync.
local function flee_button(el)
    local ctx = probe.read_u32(0x8007BD24)
    if el % 40 >= 4 or ctx == nil or not probe.in_ram(ctx) then return nil end
    local flow = probe.read_u8(ctx + 6)
    if flow == 0x1E then return probe.BTN.RIGHT end
    if flow == 0x32 then return probe.BTN.LEFT end
    return nil
end

local words = {}
for item in string.gmatch(WORDS, "[^,]+") do
    local name, addr, kind = string.match(item, "^%s*([%w_]+)=0[xX](%x+):(%a%d+)%s*$")
    local pname, ptr, off, pkind = string.match(item, "^%s*([%w_]+)=%*0[xX](%x+)%+0[xX](%x+):(%a%d+)%s*$")
    if name then
        words[#words + 1] = { name = name, addr = tonumber(addr, 16), kind = kind }
    elseif pname then
        words[#words + 1] = { name = pname, ptr = tonumber(ptr, 16), off = tonumber(off, 16), kind = pkind }
    else
        PCSX.log("[minigame-film] ignoring word '" .. item .. "'")
    end
end

local spans = {}
for item in string.gmatch(SCRIPT, "[^,]+") do
    local a, b, name = string.match(item, "^%s*(%d+)-(%d+):(%a+)%s*$")
    local btn = name and probe.BTN[string.upper(name)]
    if a and btn then
        spans[#spans + 1] = { from = tonumber(a), to = tonumber(b), btn = btn }
    else
        PCSX.log("[minigame-film] ignoring pad item '" .. item .. "'")
    end
end

local function signed(v, bits)
    if v == nil then return 0 end
    local top = 2 ^ (bits - 1)
    if v >= top then v = v - 2 * top end
    return v
end

local function read(w)
    if w.ptr then
        local base = probe.read_u32(w.ptr)
        if base == nil or not probe.in_ram(base) then return -1 end
        return read({ addr = base + w.off, kind = w.kind })
    end
    local scratch = w.addr >= 0x1F800000 and w.addr < 0x1F800400
    if w.kind == "u8" or w.kind == "s8" then
        local v = scratch and probe.read_scratch_u8(w.addr) or probe.read_u8(w.addr)
        return w.kind == "s8" and signed(v, 8) or (v or 0)
    elseif w.kind == "u16" or w.kind == "s16" then
        local v = probe.read_u16(w.addr)
        return w.kind == "s16" and signed(v, 16) or (v or 0)
    else
        local v = scratch and probe.read_scratch_u32(w.addr) or probe.read_u32(w.addr)
        return w.kind == "s32" and signed(v, 32) or (v or 0)
    end
end

local SHOTS = {}
for v in string.gmatch(probe.getenv("LEGAIA_FILM_SHOTS", ""), "%d+") do SHOTS[tonumber(v)] = true end
local SAVE_AT = {}
for v in string.gmatch(probe.getenv("LEGAIA_SAVE_AT", ""), "%d+") do SAVE_AT[tonumber(v)] = true end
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

local held = {}
local fh = assert(io.open(probe.out_path("minigame_film.csv"), "w"))
local header = { "vsync" }
for _, w in ipairs(words) do header[#header + 1] = w.name end
header[#header + 1] = "cues"
header[#header + 1] = "voices"
header[#header + 1] = "clips"
for _, n in ipairs({ "word", "play", "vol", "mv" }) do header[#header + 1] = n end
local VOICES = probe.getenv_num("LEGAIA_FILM_VOICES", 0) ~= 0
local voice_calls, clip_calls, voices_armed = {}, {}, false
local function u32(v) return (tonumber(v) or 0) % 0x100000000 end
local function arm_voices()
    if voices_armed or not VOICES then return end
    voices_armed = true
    -- The explicit voice key-on: (voice, vab, program, tone, note, ...), the
    -- fifth argument on the stack. The cue drainer in SCUS calls it for every
    -- ring cue; an overlay's own call is a direct voice.
    probe.arm_breakpoint(0x80065034, "Exec", 4, "voice_key", function()
        local r = PCSX.getRegisters()
        if u32(r.GPR.n.ra) < 0x801C0000 then return end
        local note = probe.read_u32(u32(r.GPR.n.sp) + 0x10) or 0
        voice_calls[#voice_calls + 1] = string.format("k%d:%d:%d:%d:%d", u32(r.GPR.n.a0),
            u32(r.GPR.n.a1), u32(r.GPR.n.a2), u32(r.GPR.n.a3), note)
    end)
    probe.arm_breakpoint(0x800653C8, "Exec", 4, "voice_stop", function()
        local r = PCSX.getRegisters()
        if u32(r.GPR.n.ra) < 0x801C0000 then return end
        voice_calls[#voice_calls + 1] = string.format("s%d", u32(r.GPR.n.a0))
    end)
    probe.arm_breakpoint(0x8003D53C, "Exec", 4, "clip_start", function()
        local r = PCSX.getRegisters()
        clip_calls[#clip_calls + 1] = string.format("%d:%d:%d", u32(r.GPR.n.a0),
            u32(r.GPR.n.a1), u32(r.GPR.n.a2))
    end)
end
-- The music: the track word `0x8007BAC8`, whether the field source
-- (`0x8007052C`) is open with its libsnd sequence playing, that sequence's
-- volume, and the score's sounding voice records as a 24-bit mask. The words
-- are autorun_field_walk_film.lua's.
local function music_cols()
    local rec = probe.read_u32(0x801CD2C0 + ((probe.read_u16(0x8007052C + 0xA) or 0) % 32) * 4) or 0
    local play, vol, mv = 0, -1, 0
    if probe.in_ram(rec) then
        local flags = probe.read_u32(rec + 0x98) or 0
        if (probe.read_u16(0x8007052C + 8) or 0) ~= 0 and flags % 2 == 1 then play = 1 end
        vol = probe.read_u16(rec + 0x58) or -1
    end
    for i = 0, 23 do
        local r = 0x801CDB50 + i * 0x36
        if (probe.read_u16(r + 6) or 0) ~= 0 and (probe.read_u16(r + 0x10) or 0) ~= 0x21 then mv = mv + 2 ^ i end
    end
    return string.format("%d,%d,%d,%d", probe.read_u16(0x8007BAC8) or 0, play, vol, mv)
end
local CUE_RING = 0x8007B6D8 -- DAT_8007B6D8[4], the cue ring's ids (i16, -1 empty)
fh:write(table.concat(header, ",") .. "\n")

probe.run({
    sstate = SSTATE,
    capture_frames = FRAMES,
    on_arm = function()
        probe.env.write_manifest("autorun_minigame_film.lua",
            { sstate = SSTATE, frames = FRAMES, pad = SCRIPT, words = WORDS })
        if film_frames.wanted() then film_frames.arm() end
        return {}
    end,
    on_capture = function(_, el)
        film_frames.vsync(el)
        local want = {}
        for _, s in ipairs(spans) do
            if el >= s.from and el < s.to then want[s.btn] = true end
        end
        if (POLICY == "fishing_catch" or POLICY == "fishing_snap") and fishing_cross() then
            want[probe.BTN.CROSS] = true
        end
        local run = POLICY == "flee" and flee_button(el)
        if run then want[run] = true end
        for btn, _ in pairs(held) do
            if not want[btn] then probe.pad_release(btn); held[btn] = nil end
        end
        for btn, _ in pairs(want) do
            if not held[btn] then probe.pad_force(btn); held[btn] = true end
        end
        local row = { tostring(el) }
        for _, w in ipairs(words) do row[#row + 1] = string.format("%d", read(w)) end
        local ring = {}
        for i = 0, 3 do ring[#ring + 1] = string.format("%d", signed(probe.read_u16(CUE_RING + i * 2), 16)) end
        row[#row + 1] = table.concat(ring, ";")
        arm_voices()
        row[#row + 1] = #voice_calls > 0 and table.concat(voice_calls, ";") or "-"
        voice_calls = {}
        row[#row + 1] = #clip_calls > 0 and table.concat(clip_calls, ";") or "-"
        clip_calls = {}
        row[#row + 1] = music_cols()
        fh:write(table.concat(row, ",") .. "\n")
        fh:flush()
        if SHOTS[el] then screenshot(string.format("shot_%05d", el)) end
        if SAVE_AT[el] then
            local path = probe.out_path(string.format("film_%d.rawsstate", el))
            local ok, err = pcall(function()
                local w = PCSX.createSaveState()
                local f = Support.File.open(path, "TRUNCATE")
                f:writeMoveSlice(w); f:close()
            end)
            PCSX.log(string.format("[minigame_film] state %s ok=%s %s", path, tostring(ok), tostring(err or "")))
        end
    end,
})
