-- autorun_arena_read_watch.lua
--
-- Read AND write watch over every spare region the code mods write into
-- (`legaia_code_hooks::arenas`, `legaia_disc_patch::space_ledger`), plus Exec
-- watches on the unreferenced retail routines the enemy-HP-bar fragments and
-- the Conkram quiet-malloc overwrite, on a RETAIL disc. A region is dead only
-- if retail never touches it; this probe is the runtime half of that claim
-- (the static half is the five-form + gp/base-displacement reference scan).
--
-- Two controls prove the method sees what it should:
--   * `ctl_spu_vars` (0x8007AF38..0x8007AF40): libspu runtime words read on
--     every SPU call - every run with sound must hit them.
--   * `ctl_rev_mode4` (0x8007B108..0x8007B14C): reverb preset 4 of the
--     SpuSetReverbModeParam table (base 0x8007AFF8, 0x44 per mode). The sound
--     init FUN_800266A8 sets reverb type 4 once, so a cold boot reads it.
-- and two Exec watches name the only retail paths that read ARENA2 and the
-- 0x8007AB38 zero buffer: SpuSetReverbModeParam (0x8006ACBC; logs the attr
-- mask and mode it is handed) and SpuClearReverbWorkArea (0x8006B6A8; DMAs
-- the zero buffer at 0x8007AB38 into SPU RAM - a DMA read no CPU watch sees).
--
-- Slot-A overlay VAs are shared by the field / battle / menu images, so every
-- hit records the two words at the slot-A base 0x801CE818 (match them against
-- the PROT images offline to name the resident overlay).
--
-- Env:
--   LEGAIA_SSTATE  save state, or "none" for a cold boot
--   LEGAIA_ARM_AT  cold boot: vsync to arm at (default 130, past the EXE copy)
--   LEGAIA_FRAMES  vsyncs to run after the load (default 1800)
--   LEGAIA_PAD     pad schedule "vsync:BUTTON:hold,..." (e.g. "40:CROSS:4")
--   LEGAIA_WATCH_RANGES  "label:0xLO:0xHI;..." replaces the watched regions
--   LEGAIA_WATCH_EXECS   "label:0xLO:0xHI;..." Exec watches in place of the built-in ones
--   LEGAIA_OUT_DIR output directory (arena_watch.csv, arena_watch.summary.txt)

package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local probe = require("probe")
local pad   = require("probe.pad")
local bp    = require("probe.bp")

local SSTATE = probe.getenv("LEGAIA_SSTATE", "none")
local FRAMES = probe.getenv_num("LEGAIA_FRAMES", 1800)
local PAD    = probe.getenv("LEGAIA_PAD", "")

-- (label, lo, hi-exclusive) watched Read+Write per word.
local RANGES = {
    { "scus_gap",       0x80077728, 0x80077828 },
    { "slot6",          0x80078A88, 0x80078ACC },
    { "rodata_gap",     0x8007AB38, 0x8007AF38 }, -- bonus-drop, flee-EXP, arena1, seru-trade blob + cells
    { "ctl_spu_vars",   0x8007AF38, 0x8007AF40 },
    { "arena2",         0x8007AFF8, 0x8007B040 },
    { "ctl_rev_mode4",  0x8007B108, 0x8007B14C },
    { "standin_node",   0x801FAA00, 0x801FAA9C },
    { "menu_run_c",     0x801EA440, 0x801EB340 },
    { "menu_moves",     0x801EB400, 0x801EB950 },
}
-- LEGAIA_WATCH_RANGES="label:lo:hi;..." (hex, hi exclusive) replaces the
-- table above and drops the Exec watches below: any other window watched the
-- same way (a battle record's word, read off the state before the run).
local WATCH_RANGES = probe.getenv("LEGAIA_WATCH_RANGES", "")
if WATCH_RANGES ~= "" then
    RANGES = {}
    for item in string.gmatch(WATCH_RANGES, "[^;]+") do
        local label, lo, hi = string.match(item, "([^:]+):0[xX](%x+):0[xX](%x+)")
        if label then RANGES[#RANGES + 1] = { label, tonumber(lo, 16), tonumber(hi, 16) } end
    end
end
-- (label, entry, end) watched Exec on every instruction.
local EXECS = (WATCH_RANGES ~= "" or probe.getenv("LEGAIA_WATCH_EXECS", "") ~= "") and {} or {
    { "x_rev_mode_param", 0x8006ACBC, 0x8006ACC0 },
    { "x_rev_clear_wa",   0x8006B6A8, 0x8006B6AC },
    { "x_frag_s_8005126c", 0x8005126C, 0x8005133C },
    { "x_quiet_malloc_80025b10", 0x80025B10, 0x80025B18 },
    { "x_frag_a_801f2d54", 0x801F2D54, 0x801F2E10 },
    { "x_frag_b_801f463c", 0x801F463C, 0x801F46C8 },
    { "x_frag_c_801dbb2c", 0x801DBB2C, 0x801DBB8C },
}
-- LEGAIA_WATCH_EXECS="label:0xLO:0xHI;..." adds Exec watches; with
-- LEGAIA_WATCH_RANGES set the built-in ones above are already dropped.
local WATCH_EXECS = probe.getenv("LEGAIA_WATCH_EXECS", "")
if WATCH_EXECS ~= "" then
    if WATCH_RANGES == "" then RANGES = {} end
    for item in string.gmatch(WATCH_EXECS, "[^;]+") do
        local label, lo, hi = string.match(item, "([^:]+):0[xX](%x+):0[xX](%x+)")
        if label then EXECS[#EXECS + 1] = { label, tonumber(lo, 16), tonumber(hi, 16) } end
    end
end

local vsync = 0
local hits = {}   -- key -> record
local order = {}
local total = 0

local function u32(a) return probe.read_u32(a) or 0 end

local function record(kind, label, addr)
    local r  = PCSX.getRegisters()
    local pc = tonumber(r.pc) % 0x100000000
    local ra = tonumber(r.GPR.n.ra) % 0x100000000
    local key = string.format("%s|%08X|%08X", kind, addr, pc)
    local h = hits[key]
    if h == nil then
        local extra = ""
        if label == "x_rev_mode_param" then
            local a0 = tonumber(r.GPR.n.a0) % 0x100000000
            extra = string.format("mask=0x%X mode=0x%X", u32(a0), u32(a0 + 4))
        end
        h = { kind = kind, label = label, addr = addr, pc = pc, ra = ra,
              first = vsync, n = 0, sig0 = u32(0x801CE818), sig1 = u32(0x801CE81C),
              extra = extra }
        hits[key] = h
        order[#order + 1] = key
        PCSX.log(string.format("[arena] NEW %s %s addr=0x%08X pc=0x%08X ra=0x%08X vsync=%d %s",
            kind, label, addr, pc, ra, vsync, extra))
    end
    h.n = h.n + 1
    total = total + 1
end

-- One breakpoint per range and kind: PCSX-Redux keeps breakpoints in an
-- interval tree (`Debug::checkBP` finds every one overlapping the access), so
-- a range-wide width catches any access inside it, and the invoker is handed
-- the accessed address. (LuaJIT caps FFI callbacks, so a breakpoint per word
-- over these ranges does not load.)
local function arm_all()
    local n = 0
    for _, rg in ipairs(RANGES) do
        local label, lo, hi = rg[1], rg[2], rg[3]
        for _, kind in ipairs({ "Read", "Write" }) do
            bp.arm(lo, kind, hi - lo, label, function(address)
                record(kind, label, tonumber(address) % 0x20000000 + 0x80000000)
            end)
            n = n + 1
        end
    end
    for _, ex in ipairs(EXECS) do
        local label, lo, hi = ex[1], ex[2], ex[3]
        bp.arm(lo, "Exec", hi - lo, label, function(address)
            record("Exec", label, tonumber(address) % 0x20000000 + 0x80000000)
        end)
        n = n + 1
    end
    PCSX.log(string.format("[arena] armed %d breakpoints", n))
end

-- Pad schedule.
local schedule = {}
for item in string.gmatch(PAD, "[^,]+") do
    local f, b, d = string.match(item, "(%d+):(%u+):(%d+)")
    if f then schedule[#schedule + 1] = { at = tonumber(f), btn = pad.BTN[b], hold = tonumber(d), name = b } end
end

-- The path the run took: the game mode (0x8007B83C) and, in battle, the
-- command flow ctx[+0x06] and the action state ctx[+0x07]
-- (ctx = *0x8007BD24), logged on each change, so a
-- run's coverage (an item used, a cast, a victory, a scene change) is on file.
local path = {}
local last_mode, last_state = -1, -2
local function track()
    local mode = probe.read_u16(0x8007B83C) or 0
    local ctx = u32(0x8007BD24)
    local st = -1
    if ctx >= 0x80000000 and ctx < 0x80200000 then
        st = (probe.read_u8(ctx + 6) or 0) * 256 + (probe.read_u8(ctx + 7) or 0)
    end
    if mode ~= last_mode or st ~= last_state then
        path[#path + 1] = string.format("%d:m%02X/%s", vsync, mode, st >= 0 and string.format("f%02X.s%02X", math.floor(st / 256), st % 256) or "-")
        last_mode, last_state = mode, st
    end
end

local function write_out()
    local csv = io.open(probe.out_path("arena_watch.csv"), "w")
    csv:write("kind,label,addr,pc,ra,first_vsync,count,slotA_w0,slotA_w1,extra\n")
    for _, k in ipairs(order) do
        local h = hits[k]
        csv:write(string.format("%s,%s,0x%08X,0x%08X,0x%08X,%d,%d,0x%08X,0x%08X,%s\n",
            h.kind, h.label, h.addr, h.pc, h.ra, h.first, h.n, h.sig0, h.sig1, h.extra))
    end
    csv:close()
    local by = {}
    for _, k in ipairs(order) do
        local h = hits[k]
        by[h.label] = (by[h.label] or 0) + h.n
    end
    local s = io.open(probe.out_path("arena_watch.summary.txt"), "w")
    s:write(string.format("sstate=%s frames=%d pad=%s vsyncs_run=%d total_hits=%d\n",
        SSTATE, FRAMES, PAD, vsync, total))
    for _, rg in ipairs(RANGES) do s:write(string.format("%-28s %d\n", rg[1], by[rg[1]] or 0)) end
    for _, ex in ipairs(EXECS) do s:write(string.format("%-28s %d\n", ex[1], by[ex[1]] or 0)) end
    s:write("path " .. table.concat(path, " ") .. "\n")
    s:close()
    PCSX.log("=== probe hits ===")
    for _, rg in ipairs(RANGES) do PCSX.log(string.format("  %-28s %d", rg[1], by[rg[1]] or 0)) end
    for _, ex in ipairs(EXECS) do PCSX.log(string.format("  %-28s %d", ex[1], by[ex[1]] or 0)) end
    PCSX.log("=== end ===")
end

local started = nil
local done = false
local function on_vsync()
    vsync = vsync + 1
    if started == nil then
        if SSTATE == "none" then
            -- A cold boot arms once the BIOS has copied the executable in
            -- (LEGAIA_ARM_AT, default 130 vsyncs): its loader's byte stores
            -- over every region are the image itself, not the game.
            if vsync < probe.getenv_num("LEGAIA_ARM_AT", 130) then return end
            arm_all()
            started = vsync
        elseif vsync >= 60 then
            if not probe.load_save_state(SSTATE) then PCSX.quit(2) return end
            arm_all()
            started = vsync
        end
        return
    end
    local t = vsync - started
    track()
    for _, s in ipairs(schedule) do
        if t == s.at then pad.force(s.btn) end
        if t == s.at + s.hold then pad.release(s.btn) end
    end
    if not done and t >= FRAMES then
        done = true
        bp.disarm()
        write_out()
        PCSX.quit(0)
    end
end

PROBE_LISTENER_ANCHORS = PROBE_LISTENER_ANCHORS or {}
PROBE_LISTENER_ANCHORS[#PROBE_LISTENER_ANCHORS + 1] =
    PCSX.Events.createEventListener("GPU::Vsync", on_vsync)
PCSX.log("[arena] listener installed")
