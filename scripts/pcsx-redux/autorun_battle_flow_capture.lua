-- autorun_battle_flow_capture.lua
--
-- Run a battle state on with no input and save the whole emulator state once
-- the command flow ctx[+0x06] (ctx = *0x8007BD24) has sat LEGAIA_HOLD vsyncs
-- on LEGAIA_FLOW: a first-menu or prompt frame replayed from the state its
-- recipe names, with its displayed-frame sidecar (LEGAIA_DISPLAYED_SIDECAR=1,
-- lib/probe/displayed.lua, whose breakpoints need the interpreter).
--
--   LEGAIA_DISPLAYED_SIDECAR=1 LEGAIA_FLOW=0x1E LEGAIA_HOLD=10 \
--   bash scripts/pcsx-redux/run_probe.sh --headless \
--     --lua scripts/pcsx-redux/autorun_battle_flow_capture.lua \
--     --scenario gaza2_card_battle_init --frames 600 --out-dir <dir>
--
-- Env: LEGAIA_SSTATE, LEGAIA_FRAMES, LEGAIA_OUT_DIR, LEGAIA_FLOW (default
-- 0x1E, the round prompt), LEGAIA_HOLD (default 10), LEGAIA_PREFIX (default
-- "flow"). Output: <prefix>_f<flow>_v<vsync>.rawsstate, its sidecar and
-- flow.log (one line per change of the flow byte). Pure retail play: no RAM
-- writes, no pad.

package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local probe = require("probe")

local SSTATE = probe.getenv("LEGAIA_SSTATE", "")
local FRAMES = probe.getenv_num("LEGAIA_FRAMES", 600)
local FLOW = probe.getenv_num("LEGAIA_FLOW", 0x1E)
local HOLD = probe.getenv_num("LEGAIA_HOLD", 10)
local PREFIX = probe.getenv("LEGAIA_PREFIX", "flow")
local BATTLE_CTX = 0x8007BD24

local log = assert(io.open(probe.out_path("flow.log"), "w"))
local function logf(fmt, ...)
    log:write(string.format(fmt, ...) .. "\n")
    log:flush()
end

local last, since, done = nil, 0, false

probe.run({
    sstate = SSTATE,
    capture_frames = FRAMES,
    on_arm = function()
        logf("sstate=%s frames=%d flow=0x%02x hold=%d", SSTATE, FRAMES, FLOW, HOLD)
        return {}
    end,
    on_capture = function(ctx, vsync)
        if done then return end
        local c = probe.read_u32(BATTLE_CTX)
        if c == nil or c < 0x80000000 or c >= 0x80200000 then return end
        local flow = probe.read_u8(c + 0x06)
        if flow ~= last then
            logf("vsync=%d flow=0x%02x", vsync, flow or 0)
            last, since = flow, vsync
        end
        if flow == FLOW and vsync - since >= HOLD then
            local name = string.format("%s_f%02x_v%d", PREFIX, FLOW, vsync)
            local ok, err = pcall(function()
                local w = PCSX.createSaveState()
                local fh = Support.File.open(probe.out_path(name .. ".rawsstate"), "TRUNCATE")
                fh:writeMoveSlice(w)
                fh:close()
            end)
            probe.displayed.write(probe.out_path(name .. ".rawsstate"))
            logf("CKPT %s vsync=%d ok=%s %s", name, vsync, tostring(ok), tostring(err or ""))
            done = true
            ctx.request_quit = true
        end
    end,
})
