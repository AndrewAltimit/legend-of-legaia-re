-- autorun_arts_exit_frames.lua
--
-- From a state parked in the battle arts entry (flow ctx[+0x06] == 0x50, the
-- arts_bar_* scenarios), optionally press LEGAIA_PRE (a direction: one
-- command), then press LEGAIA_BTN (default CIRCLE) and save a screenshot every
-- vsync for LEGAIA_SHOTS frames from the press (f<k>.raw + .raw.meta, decode
-- with scripts/pcsx-redux/decode_pcsx_screen.py). Pad only, nothing poked:
-- what the entry's exit slides away (step 0xC on a confirm, 0x2F / 0xA on a
-- cancel) frame by frame.
--
--   bash scripts/pcsx-redux/run_probe.sh --headless \
--     --lua scripts/pcsx-redux/autorun_arts_exit_frames.lua \
--     --scenario arts_bar_astral_sword_vahn --out-dir <dir> --iso <scratch copy>
package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local probe = require("probe")
local CTX_PTR = 0x8007BD24
local BTN = probe.BTN[probe.getenv("LEGAIA_BTN", "CIRCLE")]
local SHOTS = probe.getenv_num("LEGAIA_SHOTS", 28)
local function flow_byte()
    local c = probe.read_u32(CTX_PTR)
    if c == nil or c < 0x80000000 or c >= 0x80200000 then return nil end
    return probe.read_u8(c + 6)
end
local function screenshot(stem)
    local ok, ss = pcall(PCSX.GPU.takeScreenShot)
    if not ok or ss == nil then return end
    local fh = io.open(probe.out_path(stem .. ".raw"), "wb")
    if fh == nil then return end
    fh:write(tostring(ss.data))
    fh:close()
    local mh = io.open(probe.out_path(stem .. ".raw.meta"), "w")
    if mh then
        mh:write(string.format("width=%d\nheight=%d\nbpp=%d\n",
            ss.width or 320, ss.height or 228, (ss.bpp == "BPP_24") and 24 or 16))
        mh:close()
    end
end
local press_at = nil
local PRE = probe.getenv("LEGAIA_PRE", "")
local pre_at = nil
probe.run({
    sstate = probe.getenv("LEGAIA_SSTATE", ""),
    capture_frames = probe.getenv_num("LEGAIA_FRAMES", 200),
    on_arm = function() return {} end,
    on_capture = function(ctx, el)
        local f = flow_byte()
        if PRE ~= "" and pre_at == nil and f == 0x50 and el >= 30 then
            probe.pad_force(probe.BTN[PRE])
            pre_at = el
            PCSX.log(string.format("[artsexit] f=%d pre %s", el, PRE))
            return
        end
        if pre_at ~= nil and el == pre_at + 4 then probe.pad_release(probe.BTN[PRE]) end
        if press_at == nil and f == 0x50 and el >= 30 and (PRE == "" or (pre_at ~= nil and el >= pre_at + 40)) then
            PCSX.log(string.format("[artsexit] f=%d masks confirm=0x%X cancel=0x%X", el,
                probe.read_u32(0x800846D0) or 0, probe.read_u32(0x800846D4) or 0))
            probe.pad_force(BTN)
            press_at = el
        end
        if press_at ~= nil then
            local k = el - press_at
            if k == 4 then probe.pad_release(BTN) end
            if k >= -2 and k < SHOTS then
                screenshot(string.format("f%02d", k))
                PCSX.log(string.format("[artsexit] k=%d flow=%s", k, tostring(f)))
            end
            if k >= SHOTS then ctx.request_quit = true end
        end
    end,
    on_done = function() PCSX.log("[artsexit] done") end,
})
