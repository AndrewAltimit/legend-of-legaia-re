-- autorun_actor_list_order.lua
--
-- The actor lists in their link order, once, two vsyncs after the state
-- loads, or at each vsync LEGAIA_LIST_VSYNCS names ("1572,1576"; the count
-- is autorun_field_walk_film.lua's): for each list head
-- 0x8007C34C + 4 * k (k = 0..8) one row per node,
--
--   lists.csv  vsync, list, pos (order in the list), node, flat (+0x50),
--              tick word (+0x0C; 0x8003BC08 = a field placement),
--              flags (+0x10), x (+0x14), z (+0x18), unsigned
--
-- The order is what a walk that keeps its last hit reads: the action
-- probe FUN_801CF9F4 walks list 2 and the later of two boxed actors
-- answers (docs/subsystems/script-vm.md).
--
--   bash scripts/pcsx-redux/run_probe.sh --headless --fast \
--     --scenario retock_field_card_boot --frames 5 \
--     --lua scripts/pcsx-redux/autorun_actor_list_order.lua --out-dir <dir>
--
-- Vsync-driven, no breakpoints. Output is retail RAM-derived: never commit it.
package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local probe = require("probe")
local SSTATE = probe.getenv("LEGAIA_SSTATE", "")
local at, last = {}, 0
for v in probe.getenv("LEGAIA_LIST_VSYNCS", "2"):gmatch("%d+") do
    at[tonumber(v)] = true
    last = math.max(last, tonumber(v))
end
local out
probe.run({
    sstate = SSTATE, capture_frames = last + 1,
    on_arm = function()
        out = assert(io.open(probe.out_path("lists.csv"), "w"))
        out:write("vsync,list,pos,node,flat,tick,flags,x,z\n")
        return {}
    end,
    on_capture = function(_, el)
        if not at[el] then return end
        for k = 0, 8 do
            local n, pos, seen = probe.read_u32(0x8007C34C + 4 * k), 0, {}
            while probe.in_ram(n) and pos < 512 and not seen[n] do
                seen[n] = true
                out:write(string.format("%d,%d,%d,%08X,%d,%08X,%08X,%d,%d\n", el, k, pos, n,
                    probe.read_u16(n + 0x50), probe.read_u32(n + 0x0C), probe.read_u32(n + 0x10),
                    probe.read_u16(n + 0x14),
                    probe.read_u16(n + 0x18)))
                pos = pos + 1
                n = probe.read_u32(n)
            end
        end
        out:flush()
    end,
    on_done = function() if out then out:close() end PCSX.quit(0) end,
})
