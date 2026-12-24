-- autorun_field_walk_film.lua
--
-- The retail side of the field walk film: load a state, hold a pad schedule,
-- and write the player, the follow camera, the staging descriptor and every
-- field-ticked placement once per vsync. Its engine side is
-- LEGAIA_RC_WALK_FILM on `legaia-engine retail-compare`; scripts/ci/walk-film.py
-- pairs the two. Poll-only, safe under --fast.
--
-- Env: LEGAIA_SSTATE, LEGAIA_FRAMES, LEGAIA_OUT_DIR,
--      LEGAIA_PAD_SCRIPT  `A-B:BTN` spans in vsyncs from the load.
--      LEGAIA_PAD_FILE    a timeline instead of the spans: one `vsync,0xMASK`
--                         row per change of the held word, where bit N of the
--                         mask is probe.BTN index N - the engine pad word, so
--                         a `LEGAIA_DIAG_TICK_DIGEST` run's pad replays as is.
--      LEGAIA_POKE        `V:X:Z[:H]` entries (H the heading `+0x26`, retail's
--                         space; with one the camera's focus moves along and the
--                         map window at `0x1F800384` opens, or a placement far
--                         from the state's seat never probes): write the player's `+0x14` / `+0x18`
--                         on vsync V (world units), so a beat's walk-on tile
--                         is reached without the walk. The engine side's is
--                         LEGAIA_RC_WALK_POKE.
--      LEGAIA_RAM_POKE    `V:ADDR:WIDTH:VALUE` entries (hex address, width 1/2/4,
--                         value decimal or 0x): write a word of RAM on vsync V, to
--                         put an item in the bag or a counter near its limit.
--      LEGAIA_PAGE_AFTER  page every box: Cross for four vsyncs once the pager
--                         state `_DAT_801F2734` has stood for this many on a
--                         state that waits for the pad. The engine side's is LEGAIA_RC_WALK_PAGE.
--      LEGAIA_PAGE_TO     the last vsync that paging presses on, for a screen
--                         behind the talk that reads Cross itself.
--      LEGAIA_RUN_AWAY    1 = run from a fight the film walks into (RIGHT at
--                         the round prompt, LEFT at its confirm, a tap every 40
--                         vsyncs) and leave the pad alone once the field is
--                         back, so the film shows how a return seats the
--                         placements. The last four vsyncs of the walk and the
--                         first field rows behind the fight are in the actors'
--                         csv like any other.
--      LEGAIA_SAVE_AT     comma list of vsyncs to keep the whole emulator
--                         state at, as <out dir>/film_<v>.rawsstate: a film
--                         that crosses a scene load can seat a new state past it.
--      LEGAIA_SHOT_EVERY  vsyncs between screenshots (`shot_<v>.raw` + `.meta`,
--                         scripts/pcsx-redux/raw2png.py); 0 (the default) takes none.
--      LEGAIA_SHOT_FROM / LEGAIA_SHOT_TO  the vsync window the shots cover.
--      LEGAIA_FILM_FRAMES 1: keep every displayed frame beside the rows, each
--                         with the pass that drew it (lib/probe/film_frames.lua:
--                         passes.csv, frames.csv, frames.raw). Breakpoints:
--                         run without --fast.
--      LEGAIA_WATCH       comma list of RAM or scratchpad words (hex) to log
--                         once a vsync as u32, into walk_film_watch.csv.
--      LEGAIA_WRITES      `A-B`: from vsync A to B, log every store to the
--                         player's `+0x14` / `+0x16` / `+0x18`, the eye and
--                         focus words and the pitch, and every entry of the
--                         player tick `0x801D1344`, its settle `0x801D1BA0`
--                         and its follow ease `0x801D1834`, in order, into
--                         walk_film_writes.csv (`vsync` is the last row logged
--                         before the store; `value` the stored register;
--                         `cycle` the CPU cycle).
--      LEGAIA_EXECS       comma list of hex addresses: in the LEGAIA_WRITES
--                         window, also log every entry of each, with its
--                         `a0` / `a1` / `a2` (`value` is `a0`; the row ends
--                         on `a1;a2`).
--      LEGAIA_CLONES      1: log every live after-image (op `4C 14`, the
--                         nodes of list 0x8007C34C ticked by 0x801D820C)
--                         into walk_film_clones.csv, one row per clone per
--                         vsync, in list order.
--      LEGAIA_STORES      comma list of `ADDR:WIDTH` (hex address, 1/2/4):
--                         in the same window, log every store to each.
--
-- Outputs: walk_film.csv (one row a vsync), walk_film_actors.csv (one row per
-- placement per vsync; its last four columns are the draw walk's inputs: the
-- view depth `+0x34` the walk `FUN_8001ADA4` wrote on the frame before, the
-- near-reject exemption word `+0x52`, the draw kind `+0x56` and the cull
-- radius `+0x58`). The last three walk_film.csv columns are the frame
-- pacer's: its ring cursor (`0x8007B758`, the slot the next frame stores to),
-- the newest frame time in hblanks there (`0x80084098`, clamped to `0x2BC`)
-- and the frame step `0x1F800393` - the retail side of the field frame-cost
-- model (`legaia_engine_core::world::field_frame_cost`). After them come the
-- dialogue byte, the encounter counter and `cues`: the cue ring's four ids
-- (`0x8007B6D8`, `;`-joined, `-1` empty), whose new ids are the cues pushed.
-- The row ends on the music's state: the scene name (`0x8007050C`), the
-- track word (`0x8007BAC8`), the swap poller's requested and loaded index
-- (`0x8007BAB8` / `0x8007BA9C`), the sound flag word (`0x8007B750`), the
-- poller's stage (`gp+0x744`), the field-BGM source's open word and its
-- sequence's play flags and read offset (`0x8007052C` `+0x8`, the libsnd
-- record's `+0x98` and `+0x00 - +0x04`), the sounding voice records as two
-- 24-bit masks (`0x801CDB50 + i * 0x36`, `+0x6` non-zero; `mv` the score's,
-- `cv` the cue slot's, owner `+0x10 == 0x21`), and the side-band slot's
-- request, acknowledge and stage (`0x8007BABC` / `0x8007BAA0` / `gp+0x748`),
-- then the sequence's volume (`+0x58`), which a decrescendo walks down, and
-- the field pager's state word (`_DAT_801F2734`) and `av`, the staged volume
-- registers of the sounding cue voices 16..21, where a placed emitter's loop
-- sits: `voice:left:right`, `;`-joined (libsnd's shadow of the SPU's voice
-- registers, `0x801CE080 + voice * 16`). Last, a fight's command flow
-- `ctx[+0x6]`, action state `ctx[+0x7]` and side-band stage `ctx[+0x276]`
-- (the context `0x8007BD24` points at), `-1` outside a fight.

package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local probe = require("probe")
local film_frames = require("probe.film_frames")

local SSTATE = probe.getenv("LEGAIA_SSTATE", "")
local FRAMES = probe.getenv_num("LEGAIA_FRAMES", 600)
local SCRIPT = probe.getenv("LEGAIA_PAD_SCRIPT", "")
local RUN_AWAY, left_field = probe.getenv_num("LEGAIA_RUN_AWAY", 0) ~= 0, false
local SAVE_AT = {}
for v in string.gmatch(probe.getenv("LEGAIA_SAVE_AT", ""), "%d+") do SAVE_AT[tonumber(v)] = true end
local SHOT_EVERY = probe.getenv_num("LEGAIA_SHOT_EVERY", 0)
local SHOT_FROM = probe.getenv_num("LEGAIA_SHOT_FROM", 0)
local SHOT_TO = probe.getenv_num("LEGAIA_SHOT_TO", FRAMES)

local PLAYER_PTR  = 0x8007C364
local PITCH, YAW  = 0x8007B790, 0x8007B792
local H           = 0x8007B6F4
local EYE         = 0x800840B8
local FOCUS_X     = 0x80089118
local FOCUS_Z     = 0x80089120
local STAGING     = 0x801F3580
local OFFSET_EASE = 0x8007BCAC
local GAME_MODE   = 0x8007B83C
local RAND_SEED   = 0x80009010
local RING        = 0x80084098
local RING_CURSOR = 0x8007B758
local FIELD_CTL   = 0x801C6EA4 -- field-control block; +0x62 the dialogue byte
local ENC_COUNTER = 0x8007B5FC -- the region roll's step counter (FUN_801D9E1C)
local CUE_RING    = 0x8007B6D8 -- DAT_8007B6D8[4], the cue ring's ids (i16, -1 empty)

local function s16(a)
    local v = probe.read_u16(a)
    if v >= 0x8000 then v = v - 0x10000 end
    return v
end
local function s32(a)
    local v = probe.read_u32(a)
    if v >= 0x80000000 then v = v - 0x100000000 end
    return v
end

local spans = {}
for item in string.gmatch(SCRIPT, "[^,]+") do
    local a, b, name = string.match(item, "^%s*(%d+)-(%d+):(%w+)%s*$")
    local btn = name and probe.BTN[string.upper(name)]
    if a and btn then
        spans[#spans + 1] = { from = tonumber(a), to = tonumber(b), btn = btn }
    else
        PCSX.log("[walk-film] ignoring pad item '" .. item .. "'")
    end
end

-- The timeline of LEGAIA_PAD_FILE, in vsync order, and the row in force.
local PAD_FILE = probe.getenv("LEGAIA_PAD_FILE", "")
local timeline, timeline_i, timeline_mask = {}, 1, 0
if PAD_FILE ~= "" then
    for line in io.lines(PAD_FILE) do
        local v, m = string.match(line, "^(%d+),0[xX](%x+)")
        if v then timeline[#timeline + 1] = { tonumber(v), tonumber(m, 16) } end
    end
    PCSX.log(string.format("[walk-film] %d pad rows from %s", #timeline, PAD_FILE))
end

local PAGE_AFTER = probe.getenv_num("LEGAIA_PAGE_AFTER", 0)
local PAGE_HOLD = 4
local PAGE_WAITS = { [0x12] = true, [0x14] = true, [0x16] = true, [0x18] = true, [0x19] = true, [0x100] = true }
local page_state, page_stood = 1, 0
local function page_press(state)
    if state ~= page_state then page_state, page_stood = state, 0 end
    -- 0x19 waits on a page, 0x12 / 0x14 / 0x16 / 0x18 on a picker.
    if not PAGE_WAITS[state] then return false end
    page_stood = page_stood + 1
    local down = page_stood > PAGE_AFTER
    if page_stood == PAGE_AFTER + PAGE_HOLD then page_stood = 0 end
    return down
end

local ram_pokes = {}
for v, a, w, val in string.gmatch(probe.getenv("LEGAIA_RAM_POKE", ""), "(%d+):(%x+):(%d):(%w+)") do
    v = tonumber(v)
    ram_pokes[v] = ram_pokes[v] or {}
    table.insert(ram_pokes[v], { tonumber(a, 16), tonumber(w), tonumber(val) })
end
local pokes = {}
for entry in string.gmatch(probe.getenv("LEGAIA_POKE", ""), "[^,]+") do
    local v, x, z, h = string.match(entry, "^(%d+):(%-?%d+):(%-?%d+):?(%d*)$")
    if v == nil then error("LEGAIA_POKE: " .. entry) end
    pokes[tonumber(v)] = { tonumber(x), tonumber(z), tonumber(h) }
end
local PAGE_TO = probe.getenv_num("LEGAIA_PAGE_TO", 1e9)

local WRITES_FROM, WRITES_TO = string.match(probe.getenv("LEGAIA_WRITES", ""), "^(%d+)-(%d+)$")
WRITES_FROM, WRITES_TO = tonumber(WRITES_FROM), tonumber(WRITES_TO)
local writes_fh, writes_el = nil, 0
local function arm_writes(pl)
    writes_fh = assert(io.open(probe.out_path("walk_film_writes.csv"), "w"))
    writes_fh:write("vsync,label,addr,pc,ra,value,args,cycle\n")
    local function log(label, addr, store)
        return function()
            local r = PCSX.getRegisters()
            local pc = bit.band(tonumber(r.pc), 0xFFFFFFFF)
            local value, args = 0, ""
            if store == "args" then
                local g = function(i) return bit.band(tonumber(r.GPR.r[i]), 0xFFFFFFFF) end
                value = g(4)
                args = string.format("%d;%d", g(5), g(6))
            elseif store then
                local ins = probe.read_u32(pc) or 0
                value = bit.band(tonumber(r.GPR.r[bit.band(bit.rshift(ins, 16), 31)]), 0xFFFFFFFF)
            end
            writes_fh:write(string.format("%d,%s,0x%08X,0x%08X,0x%08X,%d,%s,%.0f\n", writes_el, label, addr, pc,
                bit.band(tonumber(r.GPR.n.ra), 0xFFFFFFFF), value, args, tonumber(PCSX.getCPUCycles())))
        end
    end
    for _, w in ipairs({ { pl + 0x14, 2, "x" }, { pl + 0x16, 2, "y" }, { pl + 0x18, 2, "z" },
        { EYE, 4, "eye_x" }, { EYE + 4, 4, "eye_y" }, { EYE + 8, 4, "eye_z" },
        { FOCUS_X, 4, "focus_x" }, { FOCUS_Z, 4, "focus_z" }, { PITCH, 2, "pitch" } }) do
        probe.arm_breakpoint(w[1], "Write", w[2], "writes_" .. w[3], log(w[3], w[1], true))
    end
    for _, e in ipairs({ { 0x801D1344, "player_tick" }, { 0x801D1BA0, "settle" }, { 0x801D1834, "follow_ease" } }) do
        probe.arm_breakpoint(e[1], "Exec", 4, "writes_" .. e[2], log(e[2], e[1], false))
    end
    for a, w in string.gmatch(probe.getenv("LEGAIA_STORES", ""), "(%x+):(%d)") do
        local addr = tonumber(a, 16)
        local label = string.format("store_%08X", addr)
        probe.arm_breakpoint(addr, "Write", tonumber(w), "writes_" .. label, log(label, addr, true))
    end
    for a in string.gmatch(probe.getenv("LEGAIA_EXECS", ""), "[^,]+") do
        local addr = tonumber(a, 16)
        if addr then
            local label = string.format("exec_%08X", addr)
            probe.arm_breakpoint(addr, "Exec", 4, "writes_" .. label, log(label, addr, "args"))
        end
    end
end

local held = {}
local fh = assert(io.open(probe.out_path("walk_film.csv"), "w"))
fh:write("vsync,x,y,z,prev_x,prev_z,heading,clip,pitch,yaw,h,eye_x,eye_y,eye_z,focus_x,focus_z," ..
    "st_pitch,st_yaw,st_h,st_eye_x,st_eye_y,st_eye_z,offset_ease,cursor,rate,record,mode,rng," ..
    "ring_cur,frame_cost,step,talk,enc,cues," ..
    "scene,word,req,loaded,sflags,stage,f_open,f_flags,f_off,mv,cv,side_req,side_ack,side_stage,f_vol,pager,av,b_flow,b_state,b_side\n")

local function scene_name()
    local out = {}
    for i = 0, 7 do
        local b = probe.read_u8(0x8007050C + i)
        if b == nil or b < 0x20 or b >= 0x7f or b == 0x2c then break end
        out[#out + 1] = string.char(b)
    end
    return table.concat(out)
end

-- The music half of a row (see the header).
local function music_cols()
    local seq = probe.read_u16(0x8007052C + 0xA) or 0
    local rec = probe.read_u32(0x801CD2C0 + (seq % 32) * 4) or 0
    local flags, off, vol = -1, -1, -1
    if rec >= 0x80000000 and rec < 0x80200000 then
        flags = probe.read_u32(rec + 0x98) or -1
        off = (probe.read_u32(rec) or 0) - (probe.read_u32(rec + 4) or 0)
        vol = probe.read_u16(rec + 0x58) or -1
    end
    local mv, cv, av = 0, 0, {}
    for i = 0, 23 do
        local r = 0x801CDB50 + i * 0x36
        if (probe.read_u16(r + 6) or 0) ~= 0 then
            if (probe.read_u16(r + 0x10) or 0) == 0x21 then
                cv = cv + 2 ^ i
                if i >= 16 and i < 22 then
                    local s = 0x801CE080 + i * 16
                    av[#av + 1] = string.format("%d:%d:%d", i, probe.read_u16(s) or 0, probe.read_u16(s + 2) or 0)
                end
            else mv = mv + 2 ^ i end
        end
    end
    local flow, state, side = -1, -1, -1
    local ctx = probe.read_u32(0x8007BD24) or 0
    if (probe.read_u16(0x8007B83C) or 0) == 0x15 and ctx >= 0x80000000 and ctx < 0x80200000 then
        flow = probe.read_u8(ctx + 6) or -1
        state = probe.read_u8(ctx + 7) or -1
        side = probe.read_u8(ctx + 0x276) or -1
    end
    return string.format("%s,%d,%d,%d,%d,%d,%d,%d,%d,0x%06x,0x%06x,%d,%d,%d,%d,%d,%s,%d,%d,%d",
        scene_name(), s32(0x8007BAC8), s32(0x8007BAB8), s32(0x8007BA9C),
        probe.read_u32(0x8007B750) or 0, probe.read_u32(0x8007BA5C) or 0,
        probe.read_u16(0x8007052C + 8) or 0, flags, off, mv, cv,
        s32(0x8007BABC), s32(0x8007BAA0), probe.read_u32(0x8007BA60) or 0, vol,
        -- the field pager's state word (`_DAT_801F2734`, `FUN_801D84D0`)
        probe.read_u32(0x801F2734) or 0,
        #av > 0 and table.concat(av, ";") or "-", flow, state, side)
end

local WATCH = {}
for tok in string.gmatch(probe.getenv("LEGAIA_WATCH", ""), "[^,]+") do
    WATCH[#WATCH + 1] = tonumber(tok, 16)
end
local wfh = nil
if #WATCH > 0 then
    wfh = assert(io.open(probe.out_path("walk_film_watch.csv"), "w"))
    local names = {}
    for i, a in ipairs(WATCH) do names[i] = string.format("%08X", a) end
    wfh:write("vsync," .. table.concat(names, ",") .. "\n")
end
local afh = assert(io.open(probe.out_path("walk_film_actors.csv"), "w"))
afh:write("vsync,flat,x,y,z,heading,flags,model,saved,record,clip,clip_cursor,rate,depth,k52,kind,radius," ..
    "morph_env,morph_done,morph_w0,morph_w1,morph_w2,morph_w3,morph_w4\n")

local cfh = nil
if probe.getenv_num("LEGAIA_CLONES", 0) ~= 0 then
    cfh = assert(io.open(probe.out_path("walk_film_clones.csv"), "w"))
    cfh:write("vsync,n,x,y,z,pitch,yaw,roll,cursor,fraction,colour,flags\n")
end
local function log_clones(el)
    local n, count, at = probe.read_u32(0x8007C34C), 0, 0
    while probe.in_ram(n) and count < 512 do
        count = count + 1
        local flags = probe.read_u32(n + 0x10)
        if probe.read_u32(n + 0x0C) == 0x801D820C and flags % 16 < 8 then
            cfh:write(string.format("%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%06X,%08X\n", el, at,
                s16(n + 0x14), s16(n + 0x16), s16(n + 0x18),
                s16(n + 0x24), s16(n + 0x26), s16(n + 0x28),
                probe.read_u16(n + 0x68), probe.read_u16(n + 0x78),
                probe.read_u32(n + 0x74), flags))
            at = at + 1
        end
        n = probe.read_u32(n)
    end
    cfh:flush()
end

-- Every placement the field actor tick runs (retail_actor_facings' walk).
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

local function log_actors(el, player)
    local seen, seen_flat = {}, {}
    for k = 0, 8 do
        local n, count = probe.read_u32(0x8007C34C + 4 * k), 0
        while probe.in_ram(n) and count < 512 and not seen[n] do
            seen[n] = true
            count = count + 1
            if n ~= player and probe.read_u32(n + 0x0C) == 0x8003BC08 then
                local flat = probe.read_u16(n + 0x50)
                if not seen_flat[flat] then
                    seen_flat[flat] = true
                    afh:write(string.format("%d,%d,%d,%d,%d,%d,%08X,%d,%d,%d,%d,%d,%d,%d,%04X,%d,%d," ..
                        "%04X,%08X,%d,%d,%d,%d,%d\n", el, flat,
                        s16(n + 0x14), s16(n + 0x16), s16(n + 0x18), s16(n + 0x26),
                        probe.read_u32(n + 0x10), s16(n + 0x64),
                        -- the talk save +0x5A, the record cursor +0x9E, and
                        -- the clip: id +0x5C, cursor +0x68, rate +0x6A
                        s16(n + 0x5A), probe.read_u16(n + 0x9E),
                        s16(n + 0x5C), s16(n + 0x68), s16(n + 0x6A),
                        s32(n + 0x34), probe.read_u16(n + 0x52), probe.read_u16(n + 0x56),
                        s16(n + 0x58),
                        -- the op-0x4B morph envelope: +0x62 control word,
                        -- +0x7C lane-done mask, +0xA0.. lane weights
                        probe.read_u16(n + 0x62), probe.read_u32(n + 0x7C),
                        probe.read_u16(n + 0xA0), probe.read_u16(n + 0xA2),
                        probe.read_u16(n + 0xA4), probe.read_u16(n + 0xA6),
                        probe.read_u16(n + 0xA8)))
                end
            end
            n = probe.read_u32(n)
        end
    end
    afh:flush()
end

probe.run({
    sstate = SSTATE,
    capture_frames = FRAMES,
    on_arm = function()
        probe.env.write_manifest("autorun_field_walk_film.lua",
            { sstate = SSTATE, frames = FRAMES, pad = SCRIPT })
        if film_frames.wanted() then film_frames.arm() end
        return {}
    end,
    on_capture = function(_, el)
        writes_el = el
        film_frames.vsync(el)
        if WRITES_FROM and el == WRITES_FROM then
            local pl = probe.read_u32(PLAYER_PTR)
            if probe.in_ram(pl) then arm_writes(pl) end
        end
        if writes_fh and el == WRITES_TO then
            probe.bp.disarm(); writes_fh:close(); writes_fh = nil
        end
        local want = {}
        for _, s in ipairs(spans) do
            if el >= s.from and el < s.to then want[s.btn] = true end
        end
        while timeline_i <= #timeline and timeline[timeline_i][1] <= el do
            timeline_mask = timeline[timeline_i][2]
            timeline_i = timeline_i + 1
        end
        for b = 0, 15 do
            if math.floor(timeline_mask / 2 ^ b) % 2 == 1 then want[b] = true end
        end
        if PAGE_AFTER > 0 and probe.read_u32(GAME_MODE) % 256 == 3 then
            -- A panel an op-0x49 park holds up (`_DAT_8007B450`) is confirmed
            -- like a box.
            local state = (probe.read_u32(0x801F2734) or 1) % 256
            if (probe.read_u32(0x8007B450) or 0) > 1 then state = 0x100 end
            if page_press(state) and el <= PAGE_TO then want[probe.BTN.CROSS] = true end
        end
        if RUN_AWAY then
            local mode = probe.read_u32(GAME_MODE) % 256
            if mode ~= 3 then left_field = true end
            if left_field then want = {} end
            local cx = probe.read_u32(0x8007BD24)
            if mode == 0x15 and probe.in_ram(cx) and el % 40 < 4 then
                local flow = probe.read_u8(cx + 6)
                if flow == 0x1E then want[probe.BTN.RIGHT] = true end
                if flow == 0x32 then want[probe.BTN.LEFT] = true end
            end
        end
        for btn, _ in pairs(held) do
            if not want[btn] then probe.pad_release(btn); held[btn] = nil end
        end
        for btn, _ in pairs(want) do
            if not held[btn] then probe.pad_force(btn); held[btn] = true end
        end
        if pokes[el] then
            local pl = probe.read_u32(PLAYER_PTR)
            if probe.in_ram(pl) then
                probe.write_u16(pl + 0x14, pokes[el][1] % 0x10000)
                probe.write_u16(pl + 0x18, pokes[el][2] % 0x10000)
                if pokes[el][3] then
                    probe.write_u16(pl + 0x26, pokes[el][3])
                    probe.write_u32(FOCUS_X, -pokes[el][1] % 0x100000000)
                    probe.write_u32(FOCUS_Z, -pokes[el][2] % 0x100000000)
                    local pad = PCSX.getScratchPtr()
                    for i, b in ipairs({ 0, 0, 0x7F, 0x7F }) do pad[0x384 + i - 1] = b end
                end
            end
        end
        for _, p in ipairs(ram_pokes[el] or {}) do
            local write = p[2] == 1 and probe.write_u8 or p[2] == 2 and probe.write_u16 or probe.write_u32
            write(p[1], p[3])
        end
        if SAVE_AT[el] then
            local path = probe.out_path(string.format("film_%d.rawsstate", el))
            local ok, err = pcall(function()
                local w = PCSX.createSaveState()
                local f = Support.File.open(path, "TRUNCATE")
                f:writeMoveSlice(w); f:close()
            end)
            -- The displayed-frame sidecar beside it (LEGAIA_DISPLAYED_SIDECAR=1).
            probe.displayed.write(path)
            PCSX.log(string.format("[walk_film] state %s ok=%s %s", path, tostring(ok), tostring(err or "")))
        end
        if SHOT_EVERY > 0 and el >= SHOT_FROM and el <= SHOT_TO and (el - SHOT_FROM) % SHOT_EVERY == 0 then
            screenshot(string.format("shot_%05d", el))
        end
        if wfh then
            local vals = {}
            for i, a in ipairs(WATCH) do vals[i] = string.format("%d", (a >= 0x1F800000 and a < 0x1F800400 and probe.read_scratch_u32 or probe.read_u32)(a) or 0) end
            wfh:write(el .. "," .. table.concat(vals, ",") .. "\n")
        end
        local p = probe.read_u32(PLAYER_PTR)
        if p == nil or not probe.in_ram(p) then return end
        fh:write(string.format(
            "%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%08x,%d,%d,%d,%d,%d,%d;%d;%d;%d,%s\n",
            el, s16(p + 0x14), s16(p + 0x16), s16(p + 0x18),
            s16(p + 0x1C), s16(p + 0x20), s16(p + 0x26), s16(p + 0x5C),
            s16(PITCH), s16(YAW), s16(H),
            s32(EYE), s32(EYE + 4), s32(EYE + 8),
            s32(FOCUS_X), s32(FOCUS_Z),
            s16(STAGING + 0x02), s16(STAGING + 0x06), s16(STAGING + 0x26),
            s16(STAGING + 0x0E), s16(STAGING + 0x12), s16(STAGING + 0x16),
            s16(OFFSET_EASE), s16(p + 0x68), s16(p + 0x6A), s16(p + 0x5E),
            probe.read_u32(GAME_MODE) % 256, probe.read_u32(RAND_SEED),
            (probe.read_u32(RING_CURSOR) or 0) % 16,
            probe.read_u16(RING + (((probe.read_u32(RING_CURSOR) or 1) - 1) % 16) * 2) or 0,
            probe.read_scratch_u8(0x1F800393) or 0,
            probe.read_u8((probe.read_u32(FIELD_CTL) or 0) + 0x62) or 0,
            s32(ENC_COUNTER),
            s16(CUE_RING), s16(CUE_RING + 2), s16(CUE_RING + 4), s16(CUE_RING + 6),
            music_cols()))
        fh:flush()
        if wfh then wfh:flush() end
        log_actors(el, p)
        if cfh then log_clones(el) end
    end,
})
