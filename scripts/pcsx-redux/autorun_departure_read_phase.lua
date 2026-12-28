-- autorun_departure_read_phase.lua
--
-- Where in a frame a departure's chunk read is issued, ends and is polled.
-- For every tick of the scene-change actor FUN_80021934 the probe stamps the
-- CPU cycle and the cycles since the last vsync event, so the
-- issue (state 2) and each poll (states 1 / 3, FUN_8003DE7C(1)) can be laid
-- against the read's own time. The read's commands (CdlReadN 0x06, CdlPause
-- 0x09) and the pause's completion are stamped beside them.
--
-- Breakpoint probe: run it on the default interpreter + debugger core.
--
--   timeout 590 bash scripts/pcsx-redux/run_probe.sh --headless \
--       --lua scripts/pcsx-redux/autorun_departure_read_phase.lua \
--       --scenario s1_newgame_field --frames 8700
--
-- Env: LEGAIA_SSTATE, LEGAIA_FRAMES (default 8700), LEGAIA_PRESS (a button
--      name held from vsync 10 for LEGAIA_PRESS_FOR vsyncs, for a state that
--      stands in front of a door; default none),
--      LEGAIA_PAGE_AFTER (page every box with Cross once it has waited that
--      many vsyncs, as a story film does; default 0, off),
--      LEGAIA_SAVE_AT (write <out>/before.rawsstate at that vsync, to rerun
--      a late door from close by).
-- Output: <out>/departure_phase.csv: vsync,kind,cycle,since_vsync,a,b
--   tick     a = actor state, b = frame step 0x1F800393
--   poll     a = the poll's answer (0 = done), b = actor state
--   cmd      a = CD command, b = 0
--   irq      a CD response, a = the driver's sectors left, b = of
--   idle     the drive goes idle inside the poll (0x8003E03C)
--   frame    the main loop's VSync return (a frame opens)
--   mode     a vsync that reads a new game mode, a = the mode

package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local probe = require("probe")
local mem = probe.mem

local FRAMES = probe.getenv_num("LEGAIA_FRAMES", 8700)
local PRESS = probe.getenv("LEGAIA_PRESS", "")
local PRESS_FOR = probe.getenv_num("LEGAIA_PRESS_FOR", 60)

local PAGE_AFTER = probe.getenv_num("LEGAIA_PAGE_AFTER", 0)
local PAGE_WAITS = { [0x12] = true, [0x14] = true, [0x16] = true, [0x18] = true, [0x19] = true }
local page_state, page_stood, paging = 1, 0, false
local SAVE_AT = probe.getenv_num("LEGAIA_SAVE_AT", -1)

local csv = probe.csv_open(probe.out_path("departure_phase.csv"),
    "vsync,kind,cycle,since_vsync,a,b")
local vsync, vb, state, live_until, mode = 0, 0, 0, -1, nil
local function u32(x) return (tonumber(x) or 0) % 0x100000000 end
local function row(kind, a, b)
    local now = tonumber(PCSX.getCPUCycles())
    csv:row("%d,%s,%.0f,%.0f,%d,%d", vsync, kind, now, now - vb, a, b)
end

probe.run({
    sstate = probe.getenv("LEGAIA_SSTATE", ""),
    capture_frames = FRAMES,
    on_arm = function()
        local descs = {}
        local function arm(addr, name, fn)
            local d = { addr = addr, name = name, hits_ref = { n = 0 } }
            probe.arm_breakpoint(addr, "Exec", 4, name, function()
                d.hits_ref.n = d.hits_ref.n + 1
                fn(PCSX.getRegisters())
            end)
            descs[#descs + 1] = d
        end
        arm(0x80021934, "tick", function(R)
            state = mem.read_u16(u32(R.GPR.n.a0) + 0x1A) or 0
            live_until = vsync + 12
            row("tick", state, mem.read_u8(0x1F800393) or 0)
        end)
        arm(0x80021A04, "poll", function(R) row("poll", u32(R.GPR.n.v0), state) end)
        arm(0x8003E03C, "idle", function()
            if vsync <= live_until then row("idle", 0, 0) end
        end)
        arm(0x800171C8, "frame", function()
            if vsync <= live_until then row("frame", 0, 0) end
        end)
        -- The CD response dispatcher: the driver's sectors left gp+0x968 of
        -- the count gp+0x97C it was asked for, ahead of this interrupt.
        arm(0x8005DAB0, "irq", function(R)
            if vsync <= live_until then
                local gp = u32(R.GPR.n.gp)
                row("irq", mem.read_u32(gp + 0x968) or 0, mem.read_u32(gp + 0x97C) or 0)
            end
        end)
        for _, f in ipairs({ 0x8005CF80, 0x8005D0B8, 0x8005CCB4 }) do
            arm(f, string.format("cmd_%08X", f), function(R)
                if vsync <= live_until then row("cmd", u32(R.GPR.n.a0) % 256, 0) end
            end)
        end
        return descs
    end,
    on_capture = function(_, el)
        vsync = el
        vb = tonumber(PCSX.getCPUCycles())
        local m = mem.read_u8(0x8007B83C) or 0
        if m ~= mode then
            mode = m
            row("mode", m, 0)
        end
        if el == SAVE_AT then
            pcall(function()
                local fh = Support.File.open(probe.out_path("before.rawsstate"), "TRUNCATE")
                fh:writeMoveSlice(PCSX.createSaveState())
                fh:close()
            end)
        end
        if PAGE_AFTER > 0 then
            local st = m == 3 and (mem.read_u32(0x801F2734) or 1) % 256 or 1
            if st ~= page_state then page_state, page_stood = st, 0 end
            local down = false
            if PAGE_WAITS[st] then
                page_stood = page_stood + 1
                down = page_stood > PAGE_AFTER
                if page_stood == PAGE_AFTER + 4 then page_stood = 0 end
            end
            if down and not paging then probe.pad_force(probe.BTN.CROSS) end
            if paging and not down then probe.pad_release(probe.BTN.CROSS) end
            paging = down
        end
        if PRESS ~= "" then
            if el == 10 then probe.pad_force(probe.BTN[PRESS])
            elseif el == 10 + PRESS_FOR then probe.pad_release(probe.BTN[PRESS]) end
        end
    end,
    on_done = function() csv:close() end,
})
