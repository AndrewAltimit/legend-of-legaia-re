-- autorun_bgm_swap_voices.lua
--
-- The voice records across a BGM swap: whether an old score's release tails
-- outlive the close and come back at the next attach. A copy of
-- autorun_bgm_swap_latency.lua's poke (one store into the track word
-- 0x8007BAC8, the real poller FUN_800243F0 runs on retail's own CD timing),
-- with an optional second poke and a per-voice log.
--
--   swap.csv    as autorun_bgm_swap_latency.lua (poller stage 2 closes the
--               old sequence, stage 6 re-attaches the slot)
--   voices.csv  v, voice, then the libsnd driver record (0x801CDB50, stride
--               0x36): owner +0x10, VAB +0x18, program +0x14, tone +0x16,
--               key +0x0E, velocity +0x08, envelope +0x06 (ENVX as the
--               flush last read it), held mark +0x1D; then the shadow
--               volume registers left / right (0x801CE080 + voice * 16)
--
-- A tail resurfaces when, after the second swap's stage 6, a record keyed
-- by the old score still reads an envelope above zero and its shadow
-- volume rises from 0 (docs/subsystems/audio/bgm-scene-entry.md, "A tail still releasing
-- at the next attach sounds again").
--
--   LEGAIA_TRIGGER_V=60 LEGAIA_BGM_ID=2020 LEGAIA_TRIGGER_V2=700 LEGAIA_BGM_ID2=2001 \
--     bash scripts/pcsx-redux/run_probe.sh --headless --fast \
--       --scenario retock_field_card_boot --frames 900 \
--       --lua scripts/pcsx-redux/autorun_bgm_swap_voices.lua --out-dir <dir>
--
-- Env:
--   LEGAIA_SSTATE      state (run_probe.sh --scenario sets it)
--   LEGAIA_TRIGGER_V   vsync of the first store (default 120)
--   LEGAIA_BGM_ID      first track word (default 2001)
--   LEGAIA_TRIGGER_V2  vsync of the second store (default 0 = none)
--   LEGAIA_BGM_ID2     second track word
--   LEGAIA_FRAMES      vsyncs to run (default 400)
--
-- Vsync-driven, no breakpoints: run with --fast. Output is retail
-- RAM-derived: never commit it.
package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local probe = require("probe")

local SSTATE = probe.getenv("LEGAIA_SSTATE",
    os.getenv("HOME") .. "/Tools/pcsx-redux/SCUS94254.sstate1")
local FRAMES = probe.getenv_num("LEGAIA_FRAMES", 400)
local TRIG_V = probe.getenv_num("LEGAIA_TRIGGER_V", 120)
local BGM_ID = probe.getenv_num("LEGAIA_BGM_ID", 2001)

local function u8(a) return probe.read_u8(a) or 0 end
local function u16(a) return probe.read_u16(a) or 0 end
local function u32(a) return probe.read_u32(a) or 0 end

local out
local TRIG_V2 = probe.getenv_num("LEGAIA_TRIGGER_V2", 0)
local BGM_ID2 = probe.getenv_num("LEGAIA_BGM_ID2", 0)
local fired2 = false
local vout
local fired = false

probe.run({
    sstate = SSTATE, capture_frames = FRAMES,
    on_arm = function()
        out = probe.csv_open(probe.out_path("swap.csv"),
            "v,frame,step,stage,settle,word,req,loaded,flags,cdmode,cdread,src_open,src_seq,seq_flags")
        vout = probe.csv_open(probe.out_path("voices.csv"), "v,voice,owner,vab,prog,tone,key,vel,env,held,shl,shr")
        PCSX.log(string.format("[bgm-swap] trigger v%d id %d", TRIG_V, BGM_ID))
        return {}
    end,
    on_capture = function(c, elapsed)
        if not fired and elapsed >= TRIG_V then
            fired = true
            PCSX.log(string.format("[bgm-swap v%d] word %d -> %d (req %d loaded %d)",
                elapsed, u32(0x8007BAC8), BGM_ID, u32(0x8007BAB8), u32(0x8007BA9C)))
            probe.write_u32(0x8007BAC8, BGM_ID)
        end
        local nv = u8(0x801CE344)
        for vi = 0, nv - 1 do
            local r = 0x801CDB50 + vi * 0x36
            local sh = 0x801CE080 + vi * 16
            vout:row("%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d", elapsed, vi, u16(r + 0x10), u16(r + 0x18),
                u16(r + 0x14), u16(r + 0x16), u16(r + 0x0E), u16(r + 0x08), u16(r + 0x06), u8(r + 0x1D),
                u16(sh), u16(sh + 2))
        end
        if TRIG_V2 > 0 and not fired2 and elapsed >= TRIG_V2 then
            fired2 = true
            probe.write_u32(0x8007BAC8, BGM_ID2)
        end
        local seq = u16(0x8007052C + 0xA)
        local rec = u32(0x801CD2C0 + (seq % 32) * 4)
        local sflags = -1
        if rec >= 0x80000000 and rec < 0x80200000 then sflags = u32(rec + 0x98) end
        local settle = u32(0x8007BA80)
        if settle >= 0x80000000 then settle = settle - 0x100000000 end
        out:row("%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d",
            elapsed, u32(0x8007B798), probe.read_scratch_u8(0x1F800393), u32(0x8007BA5C), settle,
            u32(0x8007BAC8), u32(0x8007BAB8), u32(0x8007BA9C), u32(0x8007B750),
            u16(0x8007B83C), u16(0x8007B8C2), u16(0x8007052C + 8), seq, sflags)
    end,
    on_done = function()
        if out then out:close() end
        if vout then vout:close() end
        PCSX.quit(0)
    end,
})
