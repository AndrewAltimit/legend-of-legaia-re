-- autorun_cast_sequence.lua
--
-- Retail side of the per-cast frame-sequence oracle
-- (docs/tooling/cast-sequence-oracle.md, driver scripts/ci/cast-sequence.py).
--
-- From a catalogued PRE-cast battle state, rewrite the acting seat's queued
-- action into the cast under test, then write one metadata row per vsync from
-- the inject, and the DISPLAYED frame every LEGAIA_SHOT_EVERY vsyncs from the
-- caster's cast begin (action state 0x28), to LEGAIA_TAIL vsyncs past the
-- cast's Done band. The engine side
-- (`play-window` with LEGAIA_DIAG_CAST_SEQ) writes the same metadata, and
-- `legaia-engine cast-sequence-score` pairs the two on the action-SM clock.
--
-- The injection is the one autorun_w3a_cast_oracle.lua proved out: at action
-- state ctx[+0x07] == 0x0A of the acting seat (past the command-flow
-- validator, before state 0x0C reads the category byte) write
--     actor[+0x1DE] = 2 (Magic), actor[+0x1DF] = spell, actor[+0x1DD] = target
-- and retail pages the module in and runs it on retail bytes.
--
-- Outputs (--out-dir):
--   meta.csv     one row per vsync from the inject: the action-SM state, the
--                module phase ctx[+0x279], the acting seat, the adaptive
--                frame step *(0x1F800393), the countdown / camera words the
--                capture gates use, every seat's HP, and the main loop's
--                frame counter `frame` (gp+0x480), the side-band applier
--                stage `c276` (ctx[+0x276]), and the read-span poll's words
--                `xaspan` / `cdbusy` / `cdmode` / `cdread`, and the BIOS
--                `rand()` seed word 0x80009010 (`rand`, the state A(2Fh)
--                steps). `shot` names the frame taken on that vsync, if any.
--   r_<vsync>.raw  PCSX.GPU.takeScreenShot() pixels (BGR555, or BGR888 when
--                `bpp` says 24); width / height / bpp are on the meta row.
--   sfx.csv      one row per sound cue the drainer FUN_80016B6C plays: the
--                cue ring DAT_8007B6D8[4] (i16 ids) with its countdowns
--                DAT_8007C338[4] (u32, vsyncs), sampled every vsync. A slot
--                plays when its countdown is zero and its id >= 0
--                (0x80016BF8..0x80016C20) and the next frame's ager clears
--                it, so the edge into that condition is one cue. `drain`
--                is the drainer's own gate (0x8007BABC == 0x8007BAA0,
--                0x80016BC0..0x80016BD4).
--   fxspawn.csv  with LEGAIA_FX_SPAWNS=1 (breakpoint core): every effect-pool
--                spawn (FUN_801DFDF0 / FUN_801DFDF8) and prototype seat
--                (FUN_80050ED4), a0..a3, ra and the rand() seed word.
--   keyon.csv    with LEGAIA_VOICE_LOG=1 (breakpoint core): one row per voice
--                of every KON write FUN_8006B854(1, mask), read behind the
--                flush's register writes: libsnd's note record
--                0x801CDB50 + v*0x36 (owner +0x10, `0x21` a cue; note +0x0E,
--                program +0x14, tone +0x16, VAB slot +0x18) and the shadow
--                registers 0x801CE080 + v*16 (levels, pitch, start, ADSR).
--   seq.csv      with LEGAIA_VOICE_LOG=1: a row on each change of an open
--                sequence's volume +0x58, tempo +0x94 or flags +0x98, of the
--                duck level 0x8007B6EC, of the track word 0x8007BAC8 or of
--                the cue cursors: the one-shot voice's gp+0x4BC (`cursor`)
--                and the battle ring's ctx[+0x09] (`ring`).
--   randcall.csv with LEGAIA_RAND_CALLERS=1 (breakpoint core): every rand()
--                draw (FUN_80056798) with its ra and the seed it steps from
--   sfxcall.csv  with LEGAIA_SFX_CALLERS=1 (breakpoint core): every call
--                into the cue producers FUN_80035B50 / FUN_80035BD0, the
--                battle router FUN_8004FE5C and the dispatcher FUN_8004FCC8,
--                with a0, a1 and ra - who fired each sfx.csv cue.
--                A `store` row is a write into the ring's ids
--                (0x8007B6D8..DF): `a0` is the storing pc.
--   seats.csv    per vsync from the cast, seats 0..7: clip +0x1D9, staged
--                +0x1DA, cue-track cursor +0x1F6 (the anim cue walk
--                FUN_800508DC's), and rates.csv beside it: each seat's animation
--                rate +0x21D and node cursor +0x68, off which a reaction's
--                pace reads.
--   ghosts.csv   with LEGAIA_GHOST_TRACE=1 (breakpoint core): one row per
--                after-image ghost drawn (`jal 0x80048A08` at 0x8004950C),
--                with the ghost's ring pose and the live slot 0
--   hits.csv     with LEGAIA_HIT_TRACE=1 (breakpoint core): one row per melee
--                hit FUN_801EC3E4 resolves, at the head of its hit body
--                (0x801EC5A8): the attacker, its target and the BIOS rand()
--                seed word the hit's rolls draw from.
--   wrappers.csv with LEGAIA_WRAPPER_TRACE=1 (breakpoint core): each call of
--                the capture-class damage wrappers FUN_801DD4B0 / FUN_801DD6B4:
--                power, slots, seed and stat words at the entry, the two roll
--                words before and after the finisher.
--   watch.csv    with LEGAIA_WATCH_W=addr,addr (breakpoint core): each store into
--                these bytes with its pc, ra and registers.
--   cd.csv       with LEGAIA_CD_TRACE=1 (breakpoint core): libcd's command
--                calls, CdSync, the CD response dispatcher and its callbacks,
--                every exception and the frame's VSync-return / CPU-done
--                marks, each with the CPU cycle: where a frame's CD time goes
--                (scripts/ci/cd-poll-steps.py). LEGAIA_CD_MARKS=hex,hex adds a
--                `mark` row each time one of those instructions runs.
--   manifest.txt the run's knobs.
-- These are retail pixels and retail RAM: never commit them.
--
-- Env:
--   LEGAIA_SPELL         action id to force (required; e.g. 0x86)
--   LEGAIA_PHYSICAL      1 = no inject: record the action a catalogued
--                        mid-strike state already holds, from the first vsync
--                        in the strike loop (action state 0x1E) to past the
--                        Done band, for whichever seat is acting. The cue
--                        channel of a monster's physical attack.
--   LEGAIA_CASTER_SEAT   seat whose queued action is rewritten (0); 255
--                        writes every party seat. A monster seat (3..7) is
--                        written on the first 0x0A of any seat: state 0x0C
--                        re-picks the actor, so 0x0A's seat is not the one
--                        that acts
--   LEGAIA_TARGET_SEAT   actor-table seat to target (3)
--   LEGAIA_INJECT_STATE  action state to inject on (0x0A)
--   LEGAIA_CAST_QUEUE    hex bytes (`09,0e,ff`) written behind the spell at
--                        +0x1E0.. by LEGAIA_MONSTER_PICK: the clip, shot and
--                        terminator a magic pick stores. A pick that was not
--                        a cast leaves no terminator, and 0x2A parks on it.
--   LEGAIA_MONSTER_PICK  1 = rewrite a MONSTER caster's action where the AI
--                        pick returns instead of at LEGAIA_INJECT_STATE: a
--                        breakpoint on 0x801DAF50 (FUN_801DABA4's monster
--                        arm, straight after `jal 0x801E9FD4`, before
--                        `jal 0x801DB124` reads the queue) writes the cast
--                        over what FUN_801E9FD4 just queued for the seat
--                        ctx[+0x274] names. The 0x0A write cannot do this
--                        for a monster: the pick runs in the same pass as
--                        state 0x0C's category read and overwrites it.
--                        Needs the BP core (not --fast); any seat 3..7 that
--                        owns a clip for the spell can be recorded from any
--                        battle state that reaches its turn
--   LEGAIA_FORCE_ROW     comma list of bytes written over the formation row
--                        FUN_801DA600 returns (needs the BP core, not --fast)
--   LEGAIA_PRESS_UNTIL   tap CROSS until this vsync while not injected (600)
--   LEGAIA_PRESS_PERIOD  CROSS tap period in vsyncs (60)
--   LEGAIA_PARTY_SPD     write this SPD into every party seat while in battle
--                        so the party acts first (0 = leave)
--   LEGAIA_MP_TOPUP      caster MP at the inject (999)
--   LEGAIA_POKE32        comma list of `addr=value` words written at the
--                        inject (hex or decimal), e.g. the per-seat
--                        choreography latch PROT 0946's arm 0 forks on
--                        (`0x801C8FE4=1` sends a seat-0 cast of 0x56 down
--                        Big Wave's branch instead of Call Wave's)
--   LEGAIA_LEARN_LEVEL   put the spell on the caster's list at this level at
--                        the inject (first list slot of roster record = seat).
--                        Off the list, FUN_801DD864 reads slot 0x20 and level 0
--                        wraps into a capped hit: a damage measurement wants
--                        this set (cast-sequence-oracle.md)
--   LEGAIA_MONSTER_HP    write this HP into every living monster seat at the
--                        cast begin, so a cast's whole damage shows in the HP
--                        column (a monster's own swing scales with its HP, so
--                        not before its turn)
--   LEGAIA_XP_TO_LEVEL   comma list of roster slots (0 Vahn, 1 Noa, 2 Gala):
--                        at the cast begin each one's cumulative EXP is set
--                        one short of its next level, so a won fight levels it
--   LEGAIA_PARTY_HP      write this HP into every standing party seat at the
--                        cast begin (1: a monster's strike downs its target)
--   LEGAIA_SHOT_EVERY    vsyncs between frames (2)
--   LEGAIA_MAX_SHOTS     frame cap (1500)
--   LEGAIA_TAIL          vsyncs to keep going past the Done band (60)
--   LEGAIA_RUN_AWAY      1 = with LEGAIA_PHYSICAL, run from the fight: RIGHT at
--                        the round prompt and LEFT at its confirm until the
--                        roll is granted: the recording starts on the run
--                        band's wait 0x65
--   LEGAIA_END_FILM      vsyncs to film past the battle's exit (0 = off, the
--                        default). On, the recording runs through the
--                        battle's END: from the end signal DAT_8007BD71 =
--                        0xFE the st7 column carries a battle-end state in
--                        place of the stale action state - 0xE0 the win-pose
--                        archive's stream hold (ctx[+0x26B] up), 0xE1 the
--                        rest of the load hold (ctx[+0x6CE] == 0), 0xE2 the
--                        results hold (== 1), 0xE3 the exit fade (>= 2), 0xE4
--                        the escape arm (state 0x67), 0xE8 past the battle
--                        (game mode neither 0x15 nor the field's 3: the
--                        loads), 0xE9 the field and 0xEA the title a party
--                        wipe lands on - and end.csv a row a
--                        vsync (the sequencer's words, the BGM id). The run
--                        ends this many vsyncs after the field (or, on a
--                        wipe, the game-over screen) first shows, or on
--                        LEGAIA_TAIL
--   LEGAIA_END_PRESSES   comma list of `<anchor>+<vsyncs>:<BUTTON>[:<hold>]`
--                        presses for an end film, the anchor one of `s` (the
--                        end signal), `r` (the results frame), `x` (the
--                        battle's exit) or `f` (the field's first vsync):
--                        `r+30:CROSS:4,r+60:CROSS:4`
--   LEGAIA_RAM_AT        comma list of vsyncs past the cast begin at which the
--                        full 2 MiB main RAM is written as ram_<vsync>.bin
--                        (the absolute vsync, as in meta.csv), and the whole
--                        emulator state beside it as state_<vsync>.rawsstate
--                        (VRAM included: sstate_vram.py); empty = none
--   LEGAIA_GPU_COST      1 = also write gpu.csv, one row per vsync from the inject:
--                        the frame-cost words gp+0x3A8 / gp+0x3AC and the GPU
--                        draw-time model of the table the GPU was handed last
--                        (lib/probe/gpu_cost.lua), in hblanks
--   LEGAIA_CAST_PARTS    1 = also write parts.csv from the cast begin, one row per
--                        vsync per live move-VM part (actor-list nodes on the
--                        part tick FUN_80021DF4): the retail half of the engine
--                        recorder's LEGAIA_DIAG_CAST_PARTS, colour word, level,
--                        draw kind, draw mode, packed colours, radius and height
--                        channels, position, scale, UV / tpage / CLUT and the
--                        mode-3 H / S / V adds
--                        and fxpool.csv beside it: every live effect-pool child
--                        (_DAT_8007BD30) with its frame count, cursor and position
--   LEGAIA_POSE_OBJECTS  1 = pose.csv (breakpoint core): at each burning-body emit
--                        on the summon creature, its cursor, pair, facing and
--                        decoded object table; LEGAIA_POSE_OBJECTS_SLOT picks
--                        another pool slot (a struck party member)
--   LEGAIA_PRIM_CALLS    1 = primcall.csv (breakpoint core): each prim dispatcher
--                        FUN_80043390 entry with its colour word, level, caller
--                        and first group words, and each cued leaf it reaches
--   LEGAIA_SAVE_INJECT   1 = write the whole emulator state as
--                        state_inject.rawsstate on the first vsync after the
--                        inject: a pre-cast state with the cast already
--                        queued, which replays on its own (back it up to the
--                        save library with manage-states.py)
--   LEGAIA_PRE_TRACE     1 = also write pre.csv, one row per vsync BEFORE the
--                        inject: the action state, the acting seat, the frame
--                        step, the yaw counter ctx[+0x6DA], the strike cursor
--                        ctx[+0x15], and per seat 0..3 the committed / staged
--                        clip (+0x1D9 / +0x1DA), the rate +0x21D, the node's
--                        anim cursor (+0x22C -> +0x68), the ground pair and
--                        the per-action damage total +0x00: the retail
--                        timeline of whatever the party played on the way to
--                        the cast (a combo's per-clip cadence); and the
--                        battle camera: the live pitch / yaw, TR trio and
--                        focus trio (stored negated) with the depth word
--                        ctx[+0x6D0] and all nine {step, endpoint} records
--                        of the tween table ctx[+0x118C]
--   LEGAIA_PAIRS_TRACE   1 = also write pairs.csv, one row per in-battle
--                        vsync before and after the inject: every seat's
--                        live pair +0x34/+0x38, body pair +0x3C/+0x40,
--                        whether its colour word +0x04 is raised, its clip,
--                        node cursor, facing +0x46 and status word +0x16E:
--                        what the separation
--                        pass FUN_80051078 reads, and where a near-camera
--                        ghost stands (the engine half is the child's
--                        LEGAIA_DIAG_CAST_PAIRS)
--   LEGAIA_PRE_SHOTS     1 = with LEGAIA_PRE_TRACE, also take a frame each
--                        vsync before the inject while the action state is
--                        a strike / return / Done one (0x1E..0x20, 0x50..0x5A)
--                        (pre_NNNNN.raw, named in pre.csv's shot column):
--                        which pass's pose the display shows; 2 also
--                        shoots the action seed and the walk-in (0x0C..0x1D)
--   LEGAIA_PARK          quit when the action state and the module phase
--                        have not moved for this
--                        many vsyncs after the inject (900): a cast the
--                        caster cannot run parks (a monster with no clip
--                        for the spell sits on 0x2A)
package.path = package.path .. ";scripts/pcsx-redux/lib/?.lua"
local probe = require("probe")

local SSTATE_PATH  = probe.getenv("LEGAIA_SSTATE", "")
local FRAMES       = probe.getenv_num("LEGAIA_FRAMES", 4000)
local SPELL        = probe.getenv_num("LEGAIA_SPELL", 0x86)
local CASTER_SEAT  = probe.getenv_num("LEGAIA_CASTER_SEAT", 0)
-- The injected category +0x1DE: 2 casts SPELL, 1 uses it as an item id, 4 takes
-- the Spirit turn (its recording begins on the Spirit band's 0x46), 5 runs (a
-- party member's 0x64, a monster's 0x68).
probe.inject_category = probe.getenv_num("LEGAIA_CATEGORY", 2)
probe.begins_on = function(st7)
    if probe.inject_category == 4 then return st7 == 0x46 end
    if probe.inject_category == 5 then return st7 == 0x64 or st7 == 0x68 end
    return st7 == 0x28 or st7 == 0x3C
end
local TARGET_SEAT  = probe.getenv_num("LEGAIA_TARGET_SEAT", 3)
local INJECT_STATE = probe.getenv_num("LEGAIA_INJECT_STATE", 0x0A)
local FORCE_ROW    = probe.getenv("LEGAIA_FORCE_ROW", "")
local MONSTER_PICK = probe.getenv_num("LEGAIA_MONSTER_PICK", 0) ~= 0
local CAST_QUEUE = {}
for v in string.gmatch(probe.getenv("LEGAIA_CAST_QUEUE", ""), "[^,]+") do
    CAST_QUEUE[#CAST_QUEUE + 1] = tonumber(v, 16)
end
local PHYSICAL     = probe.getenv_num("LEGAIA_PHYSICAL", 0) ~= 0
local SAVE_INJECT  = probe.getenv_num("LEGAIA_SAVE_INJECT", 0) ~= 0
local inject_saved = false
local PRESS_UNTIL  = probe.getenv_num("LEGAIA_PRESS_UNTIL", 600)
local PRESS_PERIOD = probe.getenv_num("LEGAIA_PRESS_PERIOD", 60)
local MP_TOPUP     = probe.getenv_num("LEGAIA_MP_TOPUP", 999)
-- Hung off `probe`: on_capture sits at Lua's 60-upvalue cap, and one over it
-- fails the whole file at load.
probe.cast_cfg = {
    party_spd = probe.getenv_num("LEGAIA_PARTY_SPD", 0),
    learn_level = probe.getenv_num("LEGAIA_LEARN_LEVEL", 0),
    monster_hp = probe.getenv_num("LEGAIA_MONSTER_HP", 0),
    party_hp = probe.getenv_num("LEGAIA_PARTY_HP", 0),
}
local POKE32 = {}
for kv in string.gmatch(probe.getenv("LEGAIA_POKE32", ""), "[^,]+") do
    local a, v = string.match(kv, "^%s*([^=]+)=(.+)$")
    if a ~= nil then POKE32[#POKE32 + 1] = { tonumber(a), tonumber(v) } end
end
local SHOT_EVERY   = probe.getenv_num("LEGAIA_SHOT_EVERY", 2)
local MAX_SHOTS    = probe.getenv_num("LEGAIA_MAX_SHOTS", 1500)
local TAIL         = probe.getenv_num("LEGAIA_TAIL", 60)
local PARK         = probe.getenv_num("LEGAIA_PARK", 900)
local PRE_TRACE    = probe.getenv_num("LEGAIA_PRE_TRACE", 0) ~= 0
local PRE_SHOTS    = probe.getenv_num("LEGAIA_PRE_SHOTS", 0) ~= 0
-- LEGAIA_PRE_SHOTS=2 also shoots the action seed and the walk-in (0x0C..0x1D):
-- the seed recentre's frame and the approach run.
local PRE_SHOTS_SEED = probe.getenv_num("LEGAIA_PRE_SHOTS", 0) == 2
-- On the probe table: the capture callback is at luajit's upvalue limit.
probe.pre_shots_seed = PRE_SHOTS_SEED
local RAM_AT = {}
for v in string.gmatch(probe.getenv("LEGAIA_RAM_AT", ""), "[^,]+") do
    RAM_AT[tonumber(v)] = true
end

local ACTOR_TABLE  = 0x801C9370
local CTX_PTR      = 0x8007BD24
local LOADER_ID    = 0x8007BC4C
local GIMARD_CD    = 0x801F7960   -- PROT 0903's module countdown word

local function u8(a)  return probe.read_u8(a)  or 0 end
local function u16(a) return probe.read_u16(a) or 0 end
local function u32(a) return probe.read_u32(a) or 0 end
-- The main loop's frame counter gp+0x480 (gp = 0x8007B318): FUN_80016B6C
-- bumps it once per pass (`sw v0,0x480(gp)` at 0x80016BA8), so the vsyncs
-- between two of its values are what one game frame really took.
local FRAME_COUNTER = 0x8007B798
-- The words FUN_8003DE7C(1) (the read-span poll state 0x32 waits on) reads:
-- the XA read-span countdown gp+0x91C (`xaspan`), the gate halfwords at
-- 0x8007BA70 (`cdbusy`) and 0x8007B8C2 (`cdread`), and the mode halfword at
-- 0x8007B83C (`cdmode`, bit 0 the debug print).
local XA_SPAN = 0x8007BC34
local CD_BUSY = 0x8007BA70
local CD_MODE = 0x8007B83C
local CD_READ = 0x8007B8C2
-- The BIOS rand() seed (A(2Fh): seed = seed * 0x41C64E6D + 0x3039, returns
-- (seed >> 16) & 0x7FFF): the one stream SCUS and every overlay draw from.
local RAND_SEED = 0x80009010
-- The frame driver's cost ring `0x80084098` (sixteen halfwords) and its write
-- cursor `gp+0x440` (`0x8007B758`, the slot the next pass stores to): the
-- newest entry is the hblanks the last finished frame cost (`FUN_800173BC`).
-- (On the probe table: the capture callback is at luajit's upvalue cap.)
function probe.frame_cost_newest()
    local cur = bit.band((probe.read_u32(0x8007B758) or 1) - 1, 15)
    return probe.read_u16(0x80084098 + cur * 2) or 0
end
local function s16(a)
    local v = probe.read_u16(a) or 0
    if v >= 0x8000 then v = v - 0x10000 end
    return v
end
local function s32(a)
    local v = u32(a)
    if v >= 0x80000000 then v = v - 0x100000000 end
    return v
end
-- gpu.csv (`LEGAIA_GPU_COST=1`): per vsync, the frame-cost words `gp+0x3A8`
-- (CPU done) and `gp+0x3AC` (after `DrawSync`), and what the table the GPU was
-- handed last costs to draw on the v2 GPU's measured costs (`probe.gpu_cost`,
-- in hblanks). On the probe table: the frame body has no upvalue to spare.
local GPU_COST = probe.getenv_num("LEGAIA_GPU_COST", 0) ~= 0
function probe.gpu_cost_row(elapsed, st7, cx)
    if not GPU_COST then return end
    if probe.gpu_csv == nil then
        probe.gpu_cost = require("probe.gpu_cost")
        probe.gpu_csv = probe.csv_open(probe.out_path("gpu.csv"),
            "vsync,frame,st7,phase,party,step,cpu,tot,cost,draw,dma,polys,pc,ra")
    end
    local function scratch_u16(a)
        return (probe.read_scratch_u8(a) or 0) + 256 * (probe.read_scratch_u8(a + 1) or 0)
    end
    local draw, dma, polys = probe.gpu_cost.drawn_table(probe.read_u16, scratch_u16)
    -- Where the CPU stood at the vsync: one PC sample a vsync, which over a
    -- long pass says what the pass spends its time on.
    local r = PCSX.getRegisters()
    probe.gpu_csv:row("%d,%d,%d,%d,%d,%d,%d,%d,%d,%.1f,%.1f,%d,0x%08X,0x%08X", elapsed, u32(0x8007B798), st7,
        u8(cx + 0x279), u8(cx), probe.read_scratch_u8(0x1F800393) or 0, u32(0x8007B6C0), u32(0x8007B6C4),
        probe.frame_cost_newest(), draw, dma, polys, bit.band(tonumber(r.pc) or 0, 0xFFFFFFFF),
        bit.band(tonumber(r.GPR.n.ra) or 0, 0xFFFFFFFF))
end
-- parts.csv: every live move-VM part, in list order. On the probe table: the
-- frame body already sits at Lua's limit of 60 upvalues.
local CAST_PARTS = probe.getenv_num("LEGAIA_CAST_PARTS", 0) ~= 0
function probe.cast_parts_row(cast_seen, elapsed, st7, cx)
    if not (cast_seen and CAST_PARTS) then return end
    if probe.cast_parts == nil then
        probe.cast_parts = probe.csv_open(probe.out_path("parts.csv"),
            "vsync,st7,phase,node,flags,colour,level,kind,mode5a,mode9e,a0,a4,b4,b6,b8,ba,x,y,z,scale,f52,c9c,a8,ac,b0,b2,h90,s92,v94,vz,f7a,b6d,f42,r24,r26,r28,c8,ca")
    end
    -- fxpool.csv: every live child of the effect pool `_DAT_8007BD30`
    -- (128 x 32-byte slots at `+0x10`): frame count, cursor, position >> 8.
    if probe.cast_fxpool == nil then
        probe.cast_fxpool = probe.csv_open(probe.out_path("fxpool.csv"),
            "vsync,st7,phase,slot,frames,cursor,x,y,z")
    end
    -- tint.csv: per vsync and per pool slot 0..7 the tint state machine's
    -- words (FUN_80050120): colour +0x04, blend +0x0C, state +0x21C, impact
    -- selector +0x21F (`-1` columns for an empty slot); then the Arts
    -- banner's stage and level ctx[+0x28B] / ctx[+0x28C] (FUN_801E2524).
    if probe.cast_tint == nil then
        local cols = {}
        for k = 0, 7 do cols[#cols + 1] = string.format("s%dcol,s%dblend,s%dstate,s%dsel", k, k, k, k) end
        probe.cast_tint = probe.csv_open(probe.out_path("tint.csv"),
            "vsync,st7,phase," .. table.concat(cols, ",") .. ",banner_stage,banner_level")
    end
    local tint = {}
    for k = 0, 7 do
        local a = u32(ACTOR_TABLE + 4 * k)
        if a >= 0x80000000 and a < 0x80200000 then
            tint[#tint + 1] = string.format("0x%08X,0x%04X,%d,%d", u32(a + 0x04), u32(a + 0x0C), u8(a + 0x21C), u8(a + 0x21F))
        else
            tint[#tint + 1] = "-1,-1,-1,-1"
        end
    end
    probe.cast_tint:row("%d,%d,%d,%s,%d,%d", elapsed, st7, u8(cx + 0x279), table.concat(tint, ","),
        u8(cx + 0x28B), u8(cx + 0x28C))
    local pool = u32(0x8007BD30)
    if pool >= 0x80000000 and pool < 0x80200000 then
        for k = 0, 127 do
            local c = pool + 0x10 + 32 * k
            local frames = u8(c)
            if frames ~= 0 then
                probe.cast_fxpool:row("%d,%d,%d,%d,%d,%d,%d,%d,%d", elapsed, st7, u8(cx + 0x279), k,
                    frames, u8(c + 2), math.floor(s32(c + 0xC) / 256), math.floor(s32(c + 0x10) / 256), math.floor(s32(c + 0x14) / 256))
            end
        end
    end
    -- The lists the frame driver walks (FUN_80016444: slots 0, 1, 2..5 and
    -- 8, 0x800165A4..0x8001663C). Slots 6 and 7 are not list headers: in
    -- battle slot 6 holds a part node, and walked as a header it listed a
    -- freed node's stale chain as live parts until the slot was rewritten.
    for _, k in ipairs({0, 1, 2, 3, 4, 5, 8}) do
        local n = u32(0x8007C34C + 4 * k)
        local guard = 0
        while n >= 0x80000000 and n < 0x80200000 and guard < 512 do
            guard = guard + 1
            if u32(n + 0xC) == 0x80021DF4 then
                probe.cast_parts:row("%d,%d,%d,0x%08X,0x%08X,0x%08X,%d,%d,%d,0x%04X,0x%08X,0x%08X,%d,%d,%d,%d,%d,%d,%d,%d,0x%04X,%d,0x%04X,0x%04X,0x%04X,0x%04X,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d",
                    elapsed, st7, u8(cx + 0x279), n, u32(n + 0x10), u32(n + 0x74), s32(n + 0x78),
                    s16(n + 0x56), s16(n + 0x5A), u16(n + 0x9E), u32(n + 0xA0), u32(n + 0xA4),
                    s16(n + 0xB4), s16(n + 0xB6), s16(n + 0xB8), s16(n + 0xBA),
                    s16(n + 0x14), s16(n + 0x16), s16(n + 0x18), u16(n + 0x72), u16(n + 0x52),
                    s16(n + 0x9C), u16(n + 0xA8), u16(n + 0xAC), u16(n + 0xB0), u16(n + 0xB2),
                    s16(n + 0x90), s16(n + 0x92), s16(n + 0x94), s32(n + 0x34), s16(n + 0x7A), u8(n + 0x6D), s16(n + 0x42),
                    s16(n + 0x24), s16(n + 0x26), s16(n + 0x28), s16(n + 0xC8), s16(n + 0xCA))
            end
            n = u32(n)
        end
    end
end
-- LEGAIA_WATCH_W's breakpoint: who stores this byte, per write.
function probe.arm_watch(addr)
    probe.arm_breakpoint(addr, "Write", 1, "watch", function()
        local R = PCSX.getRegisters()
        local n = R.GPR.n
        local function w(v)
            v = tonumber(v) or 0
            return v < 0 and v + 0x100000000 or v
        end
        local c = u32(CTX_PTR)
        probe.watch_csv:row("%d,%d,0x%08X,0x%08X,0x%08X,0x%08X,0x%08X,0x%08X", probe.cast_elapsed or 0,
            c >= 0x80000000 and u8(c + 7) or -1, addr, w(R.pc), w(n.ra), w(n.v0), w(n.v1), w(n.a1))
    end)
end
-- The seat-relative watches (`sN+0xOFF`), armed once their slot holds an actor.
function probe.arm_pending_watches()
    local pending = probe.watch_pending
    if pending == nil or #pending == 0 then return end
    local left = {}
    for _, e in ipairs(pending) do
        local a = u32(ACTOR_TABLE + 4 * e[1])
        if a >= 0x80000000 and a < 0x80200000 then
            PCSX.log(string.format("[cast-seq] watch s%d+0x%X at 0x%08X", e[1], e[2], a + e[2]))
            probe.arm_watch(a + e[2])
        else
            left[#left + 1] = e
        end
    end
    probe.watch_pending = left
end
local function ptr_ok(p) return p >= 0x80000000 and p < 0x80200000 end
local function ctxp()
    local c = u32(CTX_PTR)
    if not ptr_ok(c) then return nil end
    return c
end
local function actor(slot)
    local p = u32(ACTOR_TABLE + slot * 4)
    if not ptr_ok(p) then return nil end
    return p
end
local function tou32(v)
    v = tonumber(v) or 0
    if v < 0 then v = v + 0x100000000 end
    return v
end

-- `fade_back`: which ordering table holds the screen fade's quad on this
-- vsync (`retail_compare_battle::display_lag::fade_passes_back`). The fade
-- actor links its POLY_F4 (0x2A / 0x2B) into OT bucket 1 of the table its
-- pass builds, so the grab shows the fade `2` passes back when the current
-- record (`gp+0x434`) already links one, `1` when only the other does, and
-- `0` stands for neither.
local DOUBLE_BUFFER, DOUBLE_BUFFER_STRIDE, DOUBLE_BUFFER_INDEX = 0x8007BF30, 0x74, 0x8007B74C
local function kseg0(w) return bit.bor(bit.band(w, 0xFFFFFF), 0x80000000) % 0x100000000 end
local function record_links_fade(i)
    local ot = u32(DOUBLE_BUFFER + i * DOUBLE_BUFFER_STRIDE + 0x70)
    local function in_ram(a) return a >= 0x80000000 and a < 0x80200000 end
    if not in_ram(ot) then return false end
    local p = kseg0(u32(ot + 4))
    for _ = 1, 64 do
        if (p >= ot and p < ot + 0x4000) or not in_ram(p) then return false end
        local tag = u32(p)
        local code = bit.band(bit.rshift(u32(p + 4), 24), 0xFE)
        if bit.rshift(tag, 24) ~= 0 and code == 0x2A then return true end
        p = kseg0(tag)
    end
    return false
end
-- On the probe table, like `cast_parts_row`: the frame body has no upvalue
-- to spare.
function probe.cast_fade_back()
    local cur = bit.band(u16(DOUBLE_BUFFER_INDEX), 1)
    if record_links_fade(cur) then return 2 end
    if record_links_fade(1 - cur) then return 1 end
    return 0
end

-- LEGAIA_RUN_AWAY=1: run from the fight. At the round prompt (flow ctx[+6]
-- 0x1E) RIGHT picks Run, at its confirm (0x32) LEFT takes it, a tap every 40
-- vsyncs until the recording starts on the granted flee's wait, state 0x65
-- (a refused roll plays the round out and the prompt comes back).
probe.run_away = { on = probe.getenv_num("LEGAIA_RUN_AWAY", 0) ~= 0 }
function probe.run_away.step(cx, elapsed, started)
    if not probe.run_away.on then return end
    probe.pad_release(probe.BTN.RIGHT)
    probe.pad_release(probe.BTN.LEFT)
    if started or elapsed % 40 >= 4 then return end
    local flow = u8(cx + 6)
    if flow == 0x1E then probe.pad_force(probe.BTN.RIGHT) end
    if flow == 0x32 then probe.pad_force(probe.BTN.LEFT) end
end

-- The battle-end film (LEGAIA_END_FILM), on the probe table like the rest:
-- the frame body has no upvalue to spare.
probe.end_film = {
    field = probe.getenv_num("LEGAIA_END_FILM", 0),
    presses = {},
    at = {},          -- anchor -> vsync: s, r, x, f
    acting = nil,
    held = {},
    csv = nil,
}
for word in string.gmatch(probe.getenv("LEGAIA_END_PRESSES", ""), "[^,]+") do
    local anchor, off, btn, hold = string.match(word, "^%s*(%a)%+(%d+):(%a+%d?):?(%d*)%s*$")
    if anchor ~= nil and probe.BTN[string.upper(btn)] ~= nil then
        table.insert(probe.end_film.presses, { anchor = anchor, off = tonumber(off),
            btn = probe.BTN[string.upper(btn)], hold = tonumber(hold) or 4 })
    else
        PCSX.log("[end] unreadable press: " .. word)
    end
end
-- One vsync of an end film past the Done band: the battle-end state for the
-- st7 column and the seat for the acting column (held from the signal, so a
-- pose seat's re-pick does not cut the film's first action), with end.csv's
-- row and the scripted presses on the way. `cx` may be nil past the exit.
function probe.end_film.step(cx, st7, acting, elapsed)
    local E = probe.end_film
    local signal = u8(0x8007BD71)
    local mode = u16(0x8007B83C)
    if E.at.s == nil and signal == 0xFE and mode == 0x15 then
        E.at.s = elapsed
        E.acting = acting
        PCSX.log(string.format("[end t%d] battle-end signal, cause %d, seat %d", elapsed, u32(0x8007BD2C), acting))
    end
    local out = st7
    local phase = cx ~= nil and u16(cx + 0x6CE) or 0
    if E.at.s ~= nil then
        if E.at.x == nil and mode ~= 0x15 then
            E.at.x = elapsed
            PCSX.log(string.format("[end t%d] game mode left battle (mode 0x%X)", elapsed, mode))
        end
        if E.at.x ~= nil then
            if mode == 3 then
                if E.at.f == nil then
                    E.at.f = elapsed
                    PCSX.log(string.format("[end t%d] field", elapsed))
                end
                out = 0xE9
            elseif mode == 0x17 and (u32(0x801F0204) == 0x10
                or (u32(0x801F0204) == 0x11 and u32(0x8007BAB4) < 0x100)) then
                -- A party wipe's title: CARD MODE with the title tick on the
                -- live menu, or on AttractDelay with its wash draining (the
                -- level stands at its 0x100 seed through the tick's first
                -- read, 41 vsyncs of black).
                if E.at.f == nil then
                    E.at.f = elapsed
                    PCSX.log(string.format("[end t%d] title", elapsed))
                end
                out = 0xEA
            else
                out = 0xE8
            end
        elseif st7 == 0x67 then
            out = 0xE4
        elseif phase >= 2 then
            out = 0xE3
        elseif phase == 1 then
            if E.at.r == nil then
                E.at.r = elapsed
                PCSX.log(string.format("[end t%d] results frame", elapsed))
            end
            out = 0xE2
        elseif cx ~= nil and u8(cx + 0x26B) ~= 0 then
            out = 0xE0
        else
            out = 0xE1
        end
        acting = E.acting
    end
    if E.csv == nil then
        E.csv = probe.csv_open(probe.out_path("end.csv"),
            "vsync,state,mode,signal,cause,phase,hold,pose,seat,sideband,ctx0b,ctx0c,step,rand,bgm,frame,round,hp,hp_max,status")
    end
    -- The pose seat's HP, max HP and status word, and the round counter
    -- ctx[+0x28A]: what the win-pose tier reads (0x8004E78C..0x8004E83C).
    local pa = cx ~= nil and actor(math.min(u8(cx + 0x13), 7)) or nil
    E.csv:row("%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d", elapsed, out, mode, signal, u32(0x8007BD2C),
        phase, u32(0x8007BD6C), u32(0x8007BD64), cx ~= nil and u8(cx + 0x13) or 0,
        cx ~= nil and u8(cx + 0x26B) or 0, cx ~= nil and u8(cx + 0xB) or 0, cx ~= nil and u8(cx + 0xC) or 0,
        probe.read_scratch_u8(0x1F800393), u32(RAND_SEED), s32(0x8007BAC8), u32(FRAME_COUNTER),
        cx ~= nil and u8(cx + 0x28A) or 0, pa and u16(pa + 0x14C) or 0, pa and u16(pa + 0x14E) or 0,
        pa and u16(pa + 0x16E) or 0)
    for _, b in ipairs(E.held) do probe.pad_release(b) end
    E.held = {}
    for _, p in ipairs(E.presses) do
        local t0 = E.at[p.anchor]
        if t0 ~= nil and elapsed >= t0 + p.off and elapsed < t0 + p.off + p.hold then
            probe.pad_force(p.btn)
            table.insert(E.held, p.btn)
        end
    end
    return out, acting
end
-- Whether an end film has run its length: LEGAIA_END_FILM vsyncs past the
-- field's first (or past the exit, where no field follows within 600).
function probe.end_film.over(elapsed)
    local E = probe.end_film
    if E.at.f ~= nil then return elapsed >= E.at.f + E.field end
    return E.at.x ~= nil and elapsed >= E.at.x + 600 + E.field
end

local meta, body, cam, pre, creature
-- The cue ring's sampler, hung off `probe` (on_capture already sits at
-- Lua's 60-upvalue cap, so it takes no new upvalue).
probe.cast_sfx = {
    ring = 0x8007B6D8,     -- i16 ids[4]
    timers = 0x8007C338,   -- u32 countdowns[4]
    ready = { false, false, false, false },
    prev = { -1, -1, -1, -1 },
    csv = nil,
}
-- LEGAIA_VOICE_LOG: keyon.csv and seq.csv (see the header).
probe.voice_log = { on = probe.getenv_num("LEGAIA_VOICE_LOG", 0) ~= 0, prev = "" }
function probe.voice_log.arm(tou32)
    local L = probe.voice_log
    if not L.on then return end
    L.keys = probe.csv_open(probe.out_path("keyon.csv"),
        "vsync,voice,owner,vab,prog,tone,note,l,r,pitch,start,adsr1,adsr2,rev")
    L.seq = probe.csv_open(probe.out_path("seq.csv"), "vsync,track,duck,cursor,ring,seqs")
    probe.arm_breakpoint(0x8006B854, "Exec", 4, "voicelog", function()
        local n = PCSX.getRegisters().GPR.n
        local mask = bit.band(tou32(n.a1), 0xFFFFFF)
        if tou32(n.a0) ~= 1 or mask == 0 then return end
        local eon = probe.read_u16(0x801CDB4C) + probe.read_u16(0x801CDB4E) * 0x10000
        for v = 0, 23 do
            if bit.band(mask, bit.lshift(1, v)) ~= 0 then
                local q, r = 0x801CDB50 + v * 0x36, 0x801CE080 + v * 16
                L.keys:row("%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%04x,%04x,%d", probe.cast_elapsed or 0, v,
                    probe.read_u16(q + 0x10), probe.read_u16(q + 0x18), probe.read_u16(q + 0x14),
                    probe.read_u16(q + 0x16), probe.read_u16(q + 0x0E), probe.read_u16(r), probe.read_u16(r + 2),
                    probe.read_u16(r + 4), probe.read_u16(r + 6), probe.read_u16(r + 8), probe.read_u16(r + 10),
                    bit.band(eon, bit.lshift(1, v)) ~= 0 and 1 or 0)
            end
        end
    end)
end
function probe.voice_log.sample(elapsed)
    local L = probe.voice_log
    if L.seq == nil then return end
    local open, out = probe.read_u16(0x801CD2B8), {}
    local ctx = probe.read_u32(CTX_PTR)
    local ring = ctx >= 0x80000000 and ctx < 0x80200000 and probe.read_u8(ctx + 9) or -1
    for k = 0, 15 do
        local rec = probe.read_u32(0x801CD2C0 + 4 * k)
        if bit.band(open, bit.lshift(1, k)) ~= 0 and rec >= 0x80000000 and rec < 0x80200000 then
            out[#out + 1] = string.format("%d:%d:%d:%x", k, probe.read_u16(rec + 0x58), probe.read_u32(rec + 0x94),
                probe.read_u16(rec + 0x98))
        end
    end
    local row = string.format("%d,%d,%d,%d,%s", probe.read_u16(0x8007BAC8), probe.read_u8(0x8007B6EC),
        probe.read_u8(0x8007B7D4), ring, table.concat(out, " "))
    if row ~= L.prev then
        L.seq:row("%d,%s", elapsed, row)
        L.prev = row
    end
end
local injected, cast_seen, done_seen = false, false, false
local inject_vsync, cast_vsync, done_vsync = -1, -1, -1
local forced_row = false
local last_elapsed = 0
local shots = 0
local last_flow = -1
local park_st7, park_since = -1, 0
local parked = false
local ground_at_cast = ""
local guard_at_cast = ""
local caster_at_cast = -1
local target_at_cast = -1

-- Each pool slot's live ground pair +0x34 / +0x38 and facing +0x46 (`-` for
-- an empty slot; the facing turns the body pair the range law reads):
-- the engine's inflight seed seats every combatant there at its dispatch, so
-- an action retail ran before the cast (a monster that struck first and was
-- not walked home) leaves the same stage.
probe.cast_seats = {
    csv = nil,
    rates = nil,
    row = function(self, elapsed, actor_of)
        if self.rates == nil then
            local h = {}
            for k = 0, 7 do h[#h + 1] = string.format("s%drate,s%dcur", k, k) end
            self.rates = probe.csv_open(probe.out_path("rates.csv"), "vsync," .. table.concat(h, ","))
        end
        if self.csv == nil then
            self.csv = probe.csv_open(probe.out_path("seats.csv"),
                "vsync,s0clip,s0stg,s0cue,s1clip,s1stg,s1cue,s2clip,s2stg,s2cue,s3clip,s3stg,s3cue," ..
                "s4clip,s4stg,s4cue,s5clip,s5stg,s5cue,s6clip,s6stg,s6cue,s7clip,s7stg,s7cue")
        end
        local cols, rate_cols = {}, {}
        for k = 0, 7 do
            local a = actor_of(k)
            if a ~= nil then
                cols[#cols + 1] = string.format("%d,%d,%d", probe.read_u8(a + 0x1D9) or 0,
                    probe.read_u8(a + 0x1DA) or 0, probe.read_u8(a + 0x1F6) or 0)
                local node = probe.read_u32(a + 0x22C) or 0
                rate_cols[#rate_cols + 1] = string.format("%d,%d", probe.read_u8(a + 0x21D) or 0,
                    node >= 0x80000000 and (probe.read_u16(node + 0x68) or 0) or -1)
            else
                cols[#cols + 1] = "-1,-1,-1"
                rate_cols[#rate_cols + 1] = "-1,-1"
            end
        end
        self.csv:row("%d,%s", elapsed, table.concat(cols, ","))
        self.rates:row("%d,%s", elapsed, table.concat(rate_cols, ","))
    end,
}

local function ground_pairs()
    local t = {}
    for s = 0, 7 do
        local a = actor(s)
        if a ~= nil and u16(a + 0x14E) > 0 then
            local x, z = u16(a + 0x34), u16(a + 0x38)
            if x >= 0x8000 then x = x - 0x10000 end
            if z >= 0x8000 then z = z - 0x10000 end
            t[#t + 1] = string.format("%d:%d:%d", x, z, u16(a + 0x46) % 0x1000)
        else
            t[#t + 1] = "-"
        end
    end
    return table.concat(t, ",")
end

-- The party seats standing in the Spirit stance (`+0x1DE == 4`), as a comma
-- list: both per-move wrappers double the defender roll on it and the
-- finisher halves the hit, so the engine side must stand the same seats.
local function guard_seats()
    local t = {}
    for s = 0, 2 do
        local a = actor(s)
        if a ~= nil and u16(a + 0x14E) > 0 and u8(a + 0x1DE) == 4 then
            t[#t + 1] = tostring(s)
        end
    end
    return table.concat(t, ",")
end

-- pre.csv's camera columns: the live pose, the depth word ctx[+0x6D0] and
-- the tween table's nine {step, endpoint} records as `step:end` pairs joined
-- by `/`; then, under LEGAIA_PRE_SHOTS, a frame in the strike / return / Done
-- states (its file name, or empty).
local function pre_cam_cols(cx, st7, elapsed)
    local tw = {}
    for k = 0, 8 do
        tw[#tw + 1] = string.format("%d:%d", s16(cx + 0x118C + k * 4), s16(cx + 0x118C + k * 4 + 2))
    end
    local shot = ""
    if PRE_SHOTS and ((st7 >= 0x1E and st7 <= 0x20) or (st7 >= 0x50 and st7 <= 0x5A)
            or (PRE_SHOTS_SEED and st7 >= 0x0C and st7 <= 0x1D)) then
        local ok, ss = pcall(PCSX.GPU.takeScreenShot)
        if ok and ss ~= nil then
            shot = string.format("pre_%05d.raw", elapsed)
            local fh = io.open(probe.out_path(shot), "wb")
            if fh ~= nil then fh:write(tostring(ss.data)); fh:close() else shot = "" end
        end
    end
    return string.format("%d,%d,%d,%d,%d,%d,%d,%d,%d,%s,%s",
        u16(0x8007B790) % 4096, u16(0x8007B792) % 4096,
        s32(0x800840B8), s32(0x800840BC), s32(0x800840C0),
        -s32(0x80089118), -s32(0x8008911C), -s32(0x80089120),
        s16(cx + 0x6D0), table.concat(tw, "/"), shot)
end

local function take_shot(elapsed)
    local ok, ss = pcall(PCSX.GPU.takeScreenShot)
    if not ok or ss == nil then return "", 0, 0, 0 end
    local name = string.format("r_%05d.raw", elapsed)
    local fh = io.open(probe.out_path(name), "wb")
    if fh == nil then return "", 0, 0, 0 end
    fh:write(tostring(ss.data)); fh:close()
    local bpp = 16
    if ss.bpp == "BPP_24" or (tonumber(ss.bpp) or 16) > 16 then bpp = 24 end
    shots = shots + 1
    return name, tonumber(ss.width) or 320, tonumber(ss.height) or 240, bpp
end

-- One pre.csv row (LEGAIA_PRE_TRACE): the battle state, each seat's clip and
-- stand, and the camera (pre_cam_cols).
local function pre_trace_row(cx, st7, acting, elapsed)
    if pre == nil then return end
    local cols = {}
    for s = 0, 3 do
        local a = actor(s)
        if a ~= nil then
            local node = u32(a + 0x22C)
            local x, z = u16(a + 0x34), u16(a + 0x38)
            if x >= 0x8000 then x = x - 0x10000 end
            if z >= 0x8000 then z = z - 0x10000 end
            local last = s == 3 and u16(a + 0x14C) or u16(a)
            cols[#cols + 1] = string.format("%d,%d,%d,%d,%d,%d,%d",
                u8(a + 0x1D9), u8(a + 0x1DA), u8(a + 0x21D),
                ptr_ok(node) and u16(node + 0x68) or -1, x, z, last)
        else
            cols[#cols + 1] = "-1,-1,-1,-1,0,0,0"
        end
    end
    pre:row("%d,%d,%d,%d,%d,%d,%d,%d,%s,%s", elapsed, u8(cx + 6), st7, acting,
        probe.read_scratch_u8(0x1F800393), u16(cx + 0x6DA), u8(cx + 0x15),
        u32(cx + 0x87C), table.concat(cols, ","), pre_cam_cols(cx, st7, elapsed))
end

probe.run({
    sstate = SSTATE_PATH, capture_frames = FRAMES,
    on_arm = function()
        PCSX.log(string.format("== cast sequence == spell=0x%02X caster=%d target=%d every=%d",
            SPELL, CASTER_SEAT, TARGET_SEAT, SHOT_EVERY))
        -- The debugger core pauses on a read of unmapped memory (psxmem.cc, after
        -- returning the same 0xFF the recompiler returns) and nothing would resume
        -- it: the run sat there until the driver's timeout.
        probe.cast_resume = PCSX.Events.createEventListener("ExecutionFlow::Pause", function()
            PCSX.log("[cast-seq] emulator paused itself: resumed")
            PCSX.resumeEmulator()
        end)
        probe.env.write_manifest("autorun_cast_sequence.lua", {
            sstate = SSTATE_PATH, spell = string.format("0x%02X", SPELL),
            caster_seat = CASTER_SEAT, target_seat = TARGET_SEAT,
            inject_state = INJECT_STATE, force_row = FORCE_ROW,
            party_spd = probe.cast_cfg.party_spd, monster_pick = MONSTER_PICK and 1 or 0, shot_every = SHOT_EVERY, tail = TAIL,
        })
        meta = probe.csv_open(probe.out_path("meta.csv"),
            "vsync,st7,phase,acting,step,flow,c6d8,c6da,c87c,cd7960,loader," ..
            "hp0,hp1,hp2,hp3,hp4,hp5,hp6,hp7,shot,w,h,bpp,frame,c276,xaspan,cdbusy,cdmode,cdread,rand,fade_back,cost,coin")
        -- The acting seat's body against the camera that frames it: clip,
        -- node cursor, live pair +0x34/+0x38, body pair +0x3C/+0x40, and the
        -- camera focus (stored negated) with its tween endpoints.
        body = probe.csv_open(probe.out_path("body.csv"),
            "vsync,st7,acting,clip,cursor,lx,lz,bx,bz,fx,fz,ex,ez,c87c,facing,tlx,tlz,tbx,tbz,tfacing")
        -- The live camera pose (pitch / yaw `0x8007B790/92`, TR
        -- `0x800840B8..C0`) with the yaw and TR z records of the tween
        -- table `ctx[+0x118C]` (`{step, endpoint}`): a module shot's walk.
        creature = probe.csv_open(probe.out_path("creature.csv"), "vsync,clip,staged,cursor,x,y,z,facing,shatter,colour,flag,hp")
        cam = probe.csv_open(probe.out_path("cam.csv"),
            "vsync,st7,phase,step,pitch,yaw,trx,try,trz,yaw_inc,yaw_end,trz_inc,trz_end")
        probe.cast_sfx.csv = probe.csv_open(probe.out_path("sfx.csv"), "vsync,frame,st7,phase,slot,id,drain")
        if probe.getenv_num("LEGAIA_PAIRS_TRACE", 0) ~= 0 then
            local h = "vsync,st7,acting,step"
            for s = 0, 7 do
                h = h .. string.format(",s%dlx,s%dlz,s%dbx,s%dbz,s%ddrawn,s%dclip,s%dcur,s%dfacing,s%dstatus", s, s, s, s, s, s, s, s, s)
            end
            probe.pairs_csv = probe.csv_open(probe.out_path("pairs.csv"), h)
        end
        if PRE_TRACE then
            pre = probe.csv_open(probe.out_path("pre.csv"),
                "vsync,ctx6,st7,acting,step,c6da,c15,c87c," ..
                "s0clip,s0stg,s0rate,s0cur,s0x,s0z,s0tot,s1clip,s1stg,s1rate,s1cur,s1x,s1z,s1tot," ..
                "s2clip,s2stg,s2rate,s2cur,s2x,s2z,s2tot,s3clip,s3stg,s3rate,s3cur,s3x,s3z,s3hp," ..
                "pitch,yaw,trx,try,trz,fx,fy,fz,c6d0,tween,shot")
        end
        -- LEGAIA_WATCH_W="addr,addr": who stores these bytes (breakpoint core).
        local watch_w = probe.getenv("LEGAIA_WATCH_W", "")
        if watch_w ~= "" then
            probe.watch_csv = probe.csv_open(probe.out_path("watch.csv"), "vsync,st7,addr,pc,ra,v0,v1,a1")
            probe.watch_pending = {}
            for word in string.gmatch(watch_w, "[^,]+") do
                -- `sN+0xOFF`: pool slot N's actor (`0x801C9370[N]`) plus OFF,
                -- armed on the first frame the slot holds an actor (a seat's
                -- +0x34 live x, say); a plain address arms now.
                local seat, off = string.match(word, "^s(%d)%+(0x%x+)$")
                if seat ~= nil then
                    probe.watch_pending[#probe.watch_pending + 1] = { tonumber(seat), tonumber(off) }
                else
                    probe.arm_watch(tonumber(word))
                end
            end
        end
        if probe.getenv_num("LEGAIA_CALC_CLOCK", 0) ~= 0 then
            -- Each libsnd calc FUN_80062F98 (the root-counter callback) and
            -- each KON write FUN_8006B854(1, mask), with the CPU cycle: a calc
            -- skipped or doubled across a cast's blocking arms shows as a
            -- cycle gap of 0 or 2 vsyncs (breakpoint core). The mask is a1.
            -- Each row also carries the calc's lock word 0x801CD2B4 and the
            -- flush's history index _DAT_801CE204 as they stand: a calc
            -- entered with the lock at 1 returns at 0x80062FCC and runs no
            -- flush. The cue key-on FUN_80065034 takes the lock at
            -- 0x800650A4 and frees it at 0x80065288 / 0x80065388 (rows
            -- `lock` / `free`), so a lost calc sits inside a lock..free span.
            local calc_csv = probe.csv_open(probe.out_path("calc.csv"),
                "vsync,st7,phase,kind,cycle,mask,ra,lock,flush")
            local function calc_row(kind)
                local R = PCSX.getRegisters()
                local n = R.GPR.n
                local function w(v)
                    v = tonumber(v) or 0
                    return v < 0 and v + 0x100000000 or v
                end
                local c = u32(CTX_PTR)
                local ok = c >= 0x80000000
                calc_csv:row("%d,%d,%d,%s,%.0f,0x%06X,0x%08X,%d,%d", probe.cast_elapsed or 0,
                    ok and u8(c + 7) or -1, ok and u8(c + 0x279) or -1, kind,
                    tonumber(PCSX.getCPUCycles()), kind == "kon" and w(n.a1) or 0, w(n.ra),
                    u32(0x801CD2B4), u32(0x801CE204))
            end
            probe.arm_breakpoint(0x80062F98, "Exec", 4, "calc", function() calc_row("calc") end)
            probe.arm_breakpoint(0x800650A4, "Exec", 4, "calclock", function() calc_row("lock") end)
            probe.arm_breakpoint(0x80065288, "Exec", 4, "calcfree", function() calc_row("free") end)
            probe.arm_breakpoint(0x80065388, "Exec", 4, "calcfree2", function() calc_row("free") end)
            probe.arm_breakpoint(0x8006B854, "Exec", 4, "kon", function()
                local R = PCSX.getRegisters()
                if (tonumber(R.GPR.n.a0) or 0) == 1 then calc_row("kon") end
            end)
        end
        if probe.getenv_num("LEGAIA_CD_TRACE", 0) ~= 0 then
            -- Where a frame's CD time goes (breakpoint core), each row with
            -- the CPU cycle: libcd's command calls FUN_8005CF80 /
            -- FUN_8005D0B8 / FUN_8005CCB4 (a0 the command, the first param
            -- byte, ra), CdSync FUN_8005CA34's entry and its `jr ra`
            -- (0x8005CCAC, v0 the result), the response dispatcher
            -- FUN_8005DAB0's entry and exit (0x8005DB74), each interrupt
            -- cause it reads (0x8005DAF0, s0), its data-ready and completion
            -- callbacks (0x8005DB20 / 0x8005DB54, v0 the callback), and the
            -- frame tail's CPU-done VSync(1) (0x800174CC).
            local cd_csv = probe.csv_open(probe.out_path("cd.csv"), "vsync,st7,phase,kind,cycle,a0,a1,ra")
            local function cd_row(kind, a0, a1)
                local R = PCSX.getRegisters()
                local c = u32(CTX_PTR)
                local ok = c >= 0x80000000
                cd_csv:row("%d,%d,%d,%s,%.0f,0x%08X,0x%08X,0x%08X", probe.cast_elapsed or 0,
                    ok and u8(c + 7) or -1, ok and u8(c + 0x279) or -1, kind,
                    tonumber(PCSX.getCPUCycles()), a0, a1, tou32(R.GPR.n.ra))
            end
            for _, f in ipairs({ { 0x8005CF80, "ctl" }, { 0x8005D0B8, "ctlb" }, { 0x8005CCB4, "ctlf" } }) do
                probe.arm_breakpoint(f[1], "Exec", 4, f[2], function()
                    local n = PCSX.getRegisters().GPR.n
                    local p = tou32(n.a1)
                    cd_row(f[2], tou32(n.a0), ptr_ok(p) and u8(p) or 0)
                end)
            end
            probe.arm_breakpoint(0x8005CA34, "Exec", 4, "sync", function()
                local n = PCSX.getRegisters().GPR.n
                cd_row("sync", tou32(n.a0), 0)
            end)
            probe.arm_breakpoint(0x8005CCAC, "Exec", 4, "sync_end", function()
                cd_row("sync_end", tou32(PCSX.getRegisters().GPR.n.v0), 0)
            end)
            probe.arm_breakpoint(0x8005DAB0, "Exec", 4, "irq", function() cd_row("irq", 0, 0) end)
            probe.arm_breakpoint(0x8005DB74, "Exec", 4, "irq_end", function() cd_row("irq_end", 0, 0) end)
            probe.arm_breakpoint(0x8005DAF0, "Exec", 4, "cause", function()
                cd_row("cause", tou32(PCSX.getRegisters().GPR.n.s0), 0)
            end)
            probe.arm_breakpoint(0x8005DB20, "Exec", 4, "ready", function()
                local n = PCSX.getRegisters().GPR.n
                cd_row("ready", tou32(n.v0), tou32(n.a0))
            end)
            probe.arm_breakpoint(0x8005DB54, "Exec", 4, "complete", function()
                local n = PCSX.getRegisters().GPR.n
                cd_row("complete", tou32(n.v0), tou32(n.a0))
            end)
            probe.arm_breakpoint(0x800174CC, "Exec", 4, "cpudone", function() cd_row("cpudone", 0, 0) end)
            -- LEGAIA_CD_MARKS=hex,hex,...: a `mark` row (a0 the address) each
            -- time one of these instructions runs, to split a frame's time
            -- between routines (an entry and the instruction past its `jal`).
            for addr in string.gmatch(probe.getenv("LEGAIA_CD_MARKS", ""), "[^,]+") do
                local pc = tonumber(addr, 16)
                if pc then
                    probe.arm_breakpoint(pc, "Exec", 4, "mark", function() cd_row("mark", pc, 0) end)
                end
            end
            -- The frame end's VSync(n) return (0x800171C8, past `jal` at
            -- 0x800171C0), where the cost words' window opens, and every
            -- exception's entry at the vector 0x80000080 (a0 the cause).
            probe.arm_breakpoint(0x800171C8, "Exec", 4, "vsyncret", function() cd_row("vsyncret", 0, 0) end)
            probe.arm_breakpoint(0x80000080, "Exec", 4, "exc", function()
                local ok, cause = pcall(function() return PCSX.getRegisters().CP0.n.Cause end)
                cd_row("exc", ok and tou32(cause or 0) or 0, 0)
            end)
        end
        if probe.getenv_num("LEGAIA_PRIM_CALLS", 0) ~= 0 then
            -- Each entry of the prim dispatcher FUN_80043390: mesh a0, colour
            -- word a1, level a2, the caller, and the mesh's first group words;
            -- and each cued quad / triangle leaf it reaches (breakpoint core).
            local calls = probe.csv_open(probe.out_path("primcall.csv"), "vsync,fn,a0,a1,a2,ra,grp0,grp1")
            probe.arm_breakpoint(0x80043390, "Exec", 4, "primdisp", function()
                local r = PCSX.getRegisters().GPR.n
                local g = u32(tou32(r.a0) + 0x10)
                calls:row("%d,disp,0x%08X,0x%08X,%d,0x%08X,0x%08X,0x%08X", last_elapsed, tou32(r.a0), tou32(r.a1),
                    tou32(r.a2), tou32(r.ra), ptr_ok(g) and u32(g) or 0, ptr_ok(g) and u32(g + 4) or 0)
            end)
            for _, f in ipairs({ { 0x800453BC, "k18b1" }, { 0x80045584, "k19b1" }, { 0x80045BB4, "k19b3" },
                                  { 0x800457C4, "k18b2" }, { 0x80045988, "k19b2" }, { 0x80044DC8, "k17b1" },
                                  { 0x80044C14, "k16b1" }, { 0x80045194, "k15b1" }, { 0x80044FDC, "k14b1" } }) do
                probe.arm_breakpoint(f[1], "Exec", 4, f[2], function()
                    local r = PCSX.getRegisters().GPR.n
                    calls:row("%d,%s,0x%08X,0,0,0x%08X,0,0", last_elapsed, f[2], tou32(r.a1), tou32(r.ra))
                end)
            end
        end
        if probe.getenv_num("LEGAIA_BODY_DECODE", 0) ~= 0 then
            -- The body-pair store of FUN_8004998C (0x8004A5FC, after both
            -- `sh 0x3c` / `sh 0x40`): s3 the decoded actor, s2 + 0x120 /
            -- 0x124 the pose centroid the store rotated by the facing +0x46.
            local dec = probe.csv_open(probe.out_path("decode.csv"),
                "vsync,slot,clip,cursor,cx,cz,facing,lx,lz,bx,bz")
            probe.arm_breakpoint(0x8004A5FC, "Exec", 4, "bodydec", function()
                local r = PCSX.getRegisters().GPR.n
                local a, t = tou32(r.s3), tou32(r.s2)
                local slot = -1
                for k = 0, 7 do if actor(k) == a then slot = k end end
                if slot < 0 then return end
                local node = u32(a + 0x22C)
                dec:row("%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d", last_elapsed, slot, u8(a + 0x1D9),
                    ptr_ok(node) and u16(node + 0x68) or -1, s16(t + 0x120), s16(t + 0x124), u16(a + 0x46),
                    s16(a + 0x34), s16(a + 0x38), s16(a + 0x3C), s16(a + 0x40))
            end)
        end
        if probe.getenv_num("LEGAIA_POSE_OBJECTS", 0) ~= 0 then
            -- The burning-body emitter's loop head (FUN_8004998C,
            -- 0x8004A61C): s3 the decoded actor, s2 its object table (the
            -- pose the draw just decoded, 12 bytes an object), s4 the
            -- stream's part count. One row per emit on the pool slot
            -- LEGAIA_POSE_OBJECTS_SLOT names (default 7, the creature): its
            -- node cursor +0x68, its live pair and every object's
            -- translation.
            local pose_slot = probe.getenv_num("LEGAIA_POSE_OBJECTS_SLOT", 7)
            local pose = probe.csv_open(probe.out_path("pose.csv"), "vsync,cursor,x,y,z,facing,count,objects")
            probe.arm_breakpoint(0x8004A61C, "Exec", 4, "poseobj", function()
                local r = PCSX.getRegisters().GPR.n
                local a = tou32(r.s3)
                if a ~= actor(pose_slot) then return end
                local tbl, n = tou32(r.s2), u8(tou32(r.s4))
                local node = u32(a + 0x22C)
                local objs = {}
                for k = 0, n - 1 do
                    objs[#objs + 1] = string.format("%d:%d:%d", s16(tbl + 12 * k), s16(tbl + 12 * k + 2), s16(tbl + 12 * k + 4))
                end
                pose:row("%d,%d,%d,%d,%d,%d,%d,%s", last_elapsed, ptr_ok(node) and u16(node + 0x68) or -1,
                    s16(a + 0x34), s16(a + 0x36), s16(a + 0x38), s16(a + 0x46), n, table.concat(objs, " "))
            end)
        end
        probe.voice_log.arm(tou32)
        if probe.getenv_num("LEGAIA_SFX_CALLERS", 0) ~= 0 then
            -- Who fills the cue ring: the producer FUN_80035B50 / its
            -- replace FUN_80035BD0, the battle router FUN_8004FE5C and the
            -- dispatcher FUN_8004FCC8, each with a0 / a1 and ra; and the
            -- CD-XA clip starter FUN_8003D53C (`clip`: a0 the clip slot, a1
            -- the channel), which an art's shout reaches from its selector
            -- FUN_8004C140 without passing the dispatcher.
            local calls = probe.csv_open(probe.out_path("sfxcall.csv"), "vsync,fn,a0,a1,ra")
            for _, f in ipairs({ { 0x80035B50, "push" }, { 0x80035BD0, "replace" },
                                  { 0x8004FE5C, "router" }, { 0x8004FCC8, "dispatch" },
                                  { 0x8003D53C, "clip" } }) do
                probe.arm_breakpoint(f[1], "Exec", 4, f[2], function()
                    local r = PCSX.getRegisters()
                    calls:row("%d,%s,%d,%d,0x%08X", last_elapsed, f[2], tou32(r.GPR.n.a0),
                        tou32(r.GPR.n.a1), tou32(r.GPR.n.ra))
                end)
            end
            -- Every store into the ring's id half (four i16 slots): an
            -- inline writer no entry above sees. `fn` is `store`, `a0` the
            -- pc of the store, `a1` the value the slot holds after it.
            probe.arm_breakpoint(0x8007B6D8, "Write", 8, "ringw", function()
                local r = PCSX.getRegisters()
                calls:row("%d,store,%d,%d,0x%08X", last_elapsed, tou32(r.pc),
                    -1, tou32(r.GPR.n.ra))
            end)
        end
        if probe.getenv_num("LEGAIA_RAND_CALLERS", 0) ~= 0 then
            -- Every draw off the BIOS rand() stream: the SCUS thunk
            -- FUN_80056798 with its return address and the seed word
            -- 0x80009010 it steps from, in call order (breakpoint core).
            local rc = probe.csv_open(probe.out_path("randcall.csv"), "vsync,ra,seed")
            probe.arm_breakpoint(0x80056798, "Exec", 4, "randcall", function()
                rc:row("%d,0x%08X,%d", last_elapsed, tou32(PCSX.getRegisters().GPR.n.ra), u32(0x80009010))
            end)
        end
        if probe.getenv_num("LEGAIA_FX_SPAWNS", 0) ~= 0 then
            -- Every effect spawn, in call order: the pool's public entry
            -- FUN_801DFDF0 and the spawn API FUN_801DFDF8 it falls into, and
            -- the prototype-table seat FUN_80050ED4, each with a0..a3, ra and
            -- the BIOS seed word 0x80009010 at entry, and the halfword trio at
            -- a1, the position the pool's entries spawn at (breakpoint core).
            local fx = probe.csv_open(probe.out_path("fxspawn.csv"), "vsync,fn,a0,a1,a2,a3,ra,seed,x,y,z")
            for _, f in ipairs({ { 0x801DFDF0, "pool" }, { 0x801DFDF8, "spawn" },
                                  { 0x80050ED4, "proto" } }) do
                probe.arm_breakpoint(f[1], "Exec", 4, "fx_" .. f[2], function()
                    local r = PCSX.getRegisters()
                    local at = tou32(r.GPR.n.a1)
                    local function s16(o)
                        return ptr_ok(at) and (u16(at + o) + 0x8000) % 0x10000 - 0x8000 or 0
                    end
                    fx:row("%d,%s,0x%08X,0x%08X,0x%08X,0x%08X,0x%08X,%d,%d,%d,%d", last_elapsed, f[2],
                        tou32(r.GPR.n.a0), tou32(r.GPR.n.a1), tou32(r.GPR.n.a2), tou32(r.GPR.n.a3),
                        tou32(r.GPR.n.ra), u32(0x80009010), s16(0), s16(2), s16(4))
                end)
            end
        end
        if probe.getenv_num("LEGAIA_HIT_TRACE", 0) ~= 0 then
            -- Each melee hit the strike kernel FUN_801EC3E4 resolves
            -- (breakpoint core): 0x801EC5A8 is the head of its hit body,
            -- past the head guards and the limb-miss exit and ahead of the
            -- block roll's two draws, so the BIOS seed word there is the one
            -- the hit's rolls draw from - blocked, missed or landed alike.
            -- Beside the word, the block roll's inputs: each side's working
            -- SPD +0x164 and ATK +0x158, the approach terms ctx[+0x6D2] /
            -- ctx[+0x6D4], and the defender's category +0x1DE, clip +0x1D9,
            -- block entry +0x1F3 and juggle window +0x1F7.
            local hits = probe.csv_open(probe.out_path("hits.csv"),
                "vsync,st7,att,tgt,seed,aspd,aatk,dspd,datk,c6d2,c6d4,dcat,dclip,dblock,djuggle")
            probe.arm_breakpoint(0x801EC5A8, "Exec", 4, "hit", function()
                local r = PCSX.getRegisters().GPR.n
                local cx = u32(CTX_PTR)
                local att = tou32(r.s6) % 256
                local a = actor(att)
                local tgt = a ~= nil and u8(a + 0x1DD) or -1
                local d = tgt >= 0 and tgt < 8 and actor(tgt) or nil
                local function st(x, o) return x ~= nil and u16(x + o) or -1 end
                local function sb(x, o) return x ~= nil and u8(x + o) or -1 end
                hits:row("%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d", last_elapsed,
                    ptr_ok(cx) and u8(cx + 7) or -1, att, tgt, u32(0x80009010),
                    st(a, 0x164), st(a, 0x158), st(d, 0x164), st(d, 0x158),
                    ptr_ok(cx) and u16(cx + 0x6D2) or -1, ptr_ok(cx) and u16(cx + 0x6D4) or -1,
                    sb(d, 0x1DE), sb(d, 0x1D9), sb(d, 0x1F3), sb(d, 0x1F7))
            end)
            -- The block verdict (0x801EC878, `beq v0,zero` on `sltu v0,s0,s1`):
            -- the two rolled sides and the verdict, blocked when 1.
            local blocks = probe.csv_open(probe.out_path("blocks.csv"), "vsync,s0,s1,blocked")
            probe.arm_breakpoint(0x801EC878, "Exec", 4, "block", function()
                local r = PCSX.getRegisters().GPR.n
                blocks:row("%d,%d,%d,%d", last_elapsed, tou32(r.s0), tou32(r.s1), tou32(r.v0))
            end)
            -- The damage roll of a landed hit: `in` at the attacker draw
            -- (0x801ECE78, `jal rand`) with the folded ATK s0, the defence
            -- half s1, the scalar index sp+0x18, the juggle ctx[+0x0A], the
            -- approach terms, the attacker's HP +0x14C and committed clip
            -- +0x1D9 and the seed word; `out` at the guard ladder's head
            -- (0x801ED5CC) with the two rolled sides s0 / s1.
            local dmg = probe.csv_open(probe.out_path("damage.csv"),
                "vsync,kind,att,tgt,seed,atk,def,scalar_idx,juggle,c6d2,c6d4,ahp,aclip,raw,guard")
            probe.arm_breakpoint(0x801ECE7C, "Exec", 4, "dmg_in", function()
                local r = PCSX.getRegisters().GPR.n
                local cx = u32(CTX_PTR)
                local att = tou32(r.s6) % 256
                local a = actor(att)
                dmg:row("%d,in,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,,", last_elapsed, att,
                    tou32(r.s4) % 256, u32(0x80009010), tou32(r.s0), tou32(r.s1),
                    u8(tou32(r.sp) + 0x18), u8(cx + 0x0A), u16(cx + 0x6D2), u16(cx + 0x6D4),
                    a ~= nil and u16(a + 0x14C) or -1, a ~= nil and u8(a + 0x1D9) or -1)
            end)
            probe.arm_breakpoint(0x801ED5CC, "Exec", 4, "dmg_out", function()
                local r = PCSX.getRegisters().GPR.n
                dmg:row("%d,out,,,%d,,,,,,,,,%d,%d", last_elapsed, u32(0x80009010),
                    tou32(r.s0), tou32(r.s1))
            end)
        end
        if probe.getenv_num("LEGAIA_WRAPPER_TRACE", 0) ~= 0 then
            -- Each capture-class damage roll (breakpoint core): the two
            -- per-move wrappers FUN_801DD4B0 (respect) and FUN_801DD6B4
            -- (bypass). `in` at the entry: the power a0, the attacker and
            -- defender slots, the BIOS seed word and the stat words each
            -- roll reads (attacker +0x14C / +0x158 / +0x168 / +0x16E,
            -- defender +0x14C / +0x15C / +0x160 / +0x168 / +0x16E /
            -- +0x1DE). `pre` at the finisher's jal (0x801DD678 /
            -- 0x801DD828): the attacker and defender roll words sp+0x18 /
            -- sp+0x1C after the scale stage and the bonus arm. `post` past
            -- it (0x801DD680 / 0x801DD830): the same words after the
            -- finisher, whose difference the wrapper returns.
            local wraps = probe.csv_open(probe.out_path("wrappers.csv"),
                "vsync,st7,phase,kind,ra,power,att,tgt,seed,ahp,aatk,aint,ast,dhp,dudf,dldf,dint,dst,dcat,atk,def")
            local wrap_ra = 0
            local function wrap_row(kind, r)
                local cx = u32(CTX_PTR)
                local sp = tou32(r.sp)
                local head = string.format("%d,%d,%d,%s,0x%08X", last_elapsed,
                    ptr_ok(cx) and u8(cx + 7) or -1, ptr_ok(cx) and u8(cx + 0x279) or -1, kind, wrap_ra)
                if kind == "in" or kind == "in_b" then
                    local att, tgt = tou32(r.a1) % 256, tou32(r.a2) % 256
                    local a, d = actor(att), actor(tgt)
                    local function st(x, o) return x ~= nil and u16(x + o) or -1 end
                    wraps:row("%s,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,,", head, tou32(r.a0),
                        att, tgt, u32(0x80009010), st(a, 0x14C), st(a, 0x158), st(a, 0x168), st(a, 0x16E),
                        st(d, 0x14C), st(d, 0x15C), st(d, 0x160), st(d, 0x168), st(d, 0x16E),
                        d ~= nil and u8(d + 0x1DE) or -1)
                else
                    wraps:row("%s,,,,%d,,,,,,,,,,,%d,%d", head, u32(0x80009010), u32(sp + 0x18), u32(sp + 0x1C))
                end
            end
            for _, w in ipairs({
                {0x801DD4B0, "in"}, {0x801DD678, "pre"}, {0x801DD680, "post"},
                {0x801DD6B4, "in_b"}, {0x801DD828, "pre_b"}, {0x801DD830, "post_b"},
            }) do
                probe.arm_breakpoint(w[1], "Exec", 4, "wrap_" .. w[2], function()
                    local r = PCSX.getRegisters().GPR.n
                    if w[2] == "in" or w[2] == "in_b" then wrap_ra = tou32(r.ra) end
                    wrap_row(w[2], r)
                end)
            end
        end
        if probe.getenv_num("LEGAIA_RIBBON_TRACE", 0) ~= 0 then
            -- Each streak-ribbon call FUN_801E1D98 (breakpoint core), read at
            -- 0x801E1E4C, just past its billboard projection (`jal
            -- 0x800195A8`): the seed word its draws start from, the caller,
            -- the anchor trio the routine copied to sp+0x20, the four
            -- projected corners in the packet s2+0x08..+0x22, and the GTE
            -- view the projection ran under (R, TR, OFX, OFY, H): the
            -- inputs a ribbon's segment count, and so its rand() draws, read.
            local ribbons = probe.csv_open(probe.out_path("ribbons.csv"),
                "vsync,st7,phase,seed,ra,px,py,pz,x0,y0,x1,y1,x2,y2,x3,y3,"
                .. "r0,r1,r2,r3,r4,trx,try,trz,ofx,ofy,h")
            local ribbon_ra = 0
            probe.arm_breakpoint(0x801E1D98, "Exec", 4, "ribbon_in", function()
                ribbon_ra = tou32(PCSX.getRegisters().GPR.n.ra)
            end)
            probe.arm_breakpoint(0x801E1E4C, "Exec", 4, "ribbon", function()
                local r = PCSX.getRegisters()
                local sp = tou32(r.GPR.n.sp)
                local pk = tou32(r.GPR.n.s2)
                local cx = u32(CTX_PTR)
                local c = {}
                for i = 0, 26 do c[i] = -1 end
                pcall(function()
                    for i = 0, 26 do c[i] = tou32(r.CP2C.r[i]) end
                end)
                ribbons:row("%d,%d,%d,%d,0x%08X,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,"
                    .. "%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d",
                    last_elapsed, ptr_ok(cx) and u8(cx + 7) or -1,
                    ptr_ok(cx) and u8(cx + 0x279) or -1, u32(0x80009010), ribbon_ra,
                    s16(sp + 0x20), s16(sp + 0x22), s16(sp + 0x24),
                    s16(pk + 0x08), s16(pk + 0x0A), s16(pk + 0x10), s16(pk + 0x12),
                    s16(pk + 0x18), s16(pk + 0x1A), s16(pk + 0x20), s16(pk + 0x22),
                    c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7], c[24], c[25], c[26])
            end)
        end
        if probe.getenv("LEGAIA_GTE_AT", "") ~= "" then
            -- LEGAIA_GTE_AT=<va,va..> (breakpoint core): the GTE control
            -- words at each execution of an address, for a routine that
            -- projects through whatever the GTE holds when it is called.
            local gte = probe.csv_open(probe.out_path("gte.csv"),
                "vsync,st7,phase,pc,ra,r0,r1,r2,r3,r4,trx,try,trz,ofx,ofy,h")
            for word in string.gmatch(probe.getenv("LEGAIA_GTE_AT", ""), "[^,]+") do
                local va = tonumber(word)
                probe.arm_breakpoint(va, "Exec", 4, "gte_" .. word, function()
                    local r = PCSX.getRegisters()
                    local cx = u32(CTX_PTR)
                    local c = {}
                    for i = 0, 26 do c[i] = -1 end
                    pcall(function()
                        for i = 0, 26 do c[i] = tou32(r.CP2C.r[i]) end
                    end)
                    gte:row("%d,%d,%d,0x%08X,0x%08X,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d",
                        last_elapsed, ptr_ok(cx) and u8(cx + 7) or -1,
                        ptr_ok(cx) and u8(cx + 0x279) or -1, va, tou32(r.GPR.n.ra),
                        c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7], c[24], c[25], c[26])
                end)
            end
        end
        if probe.getenv_num("LEGAIA_POPUP_TRACE", 0) ~= 0 then
            -- Each damage numeral FUN_801DF6B8 projects (breakpoint core),
            -- read at 0x801DF820, past its billboard projection: the ring
            -- timer, the anchor trio at sp+0x20, the four projected corners
            -- in the packet s1+0x08..+0x22, the ordering-table depth the
            -- projection returned (v0) and the GTE view it ran under.
            local popups = probe.csv_open(probe.out_path("popups.csv"),
                "vsync,st7,phase,timer,ax,ay,az,x0,y0,x1,y1,x2,y2,x3,y3,depth,"
                .. "r0,r1,r2,r3,r4,trx,try,trz,ofx,ofy,h")
            probe.arm_breakpoint(0x801DF820, "Exec", 4, "popup", function()
                local r = PCSX.getRegisters()
                local sp = tou32(r.GPR.n.sp)
                local pk = tou32(r.GPR.n.s1)
                local slot = tou32(r.GPR.n.s0)
                local cx = u32(CTX_PTR)
                local c = {}
                for i = 0, 26 do c[i] = -1 end
                pcall(function()
                    for i = 0, 26 do c[i] = tou32(r.CP2C.r[i]) end
                end)
                local v0 = tou32(r.GPR.n.v0) % 0x10000
                if v0 >= 0x8000 then v0 = v0 - 0x10000 end
                popups:row("%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,"
                    .. "%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d",
                    last_elapsed, ptr_ok(cx) and u8(cx + 7) or -1,
                    ptr_ok(cx) and u8(cx + 0x279) or -1,
                    ptr_ok(cx) and u32(cx + 0x85C + slot) or -1,
                    s16(sp + 0x20), s16(sp + 0x22), s16(sp + 0x24),
                    s16(pk + 0x08), s16(pk + 0x0A), s16(pk + 0x10), s16(pk + 0x12),
                    s16(pk + 0x18), s16(pk + 0x1A), s16(pk + 0x20), s16(pk + 0x22), v0,
                    c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7], c[24], c[25], c[26])
            end)
        end
        if probe.getenv_num("LEGAIA_GHOST_TRACE", 0) ~= 0 then
            -- Each after-image ghost the draw tick's walk FUN_80049348 draws
            -- (breakpoint core): 0x8004950C is its `jal 0x80048A08`, the
            -- body's whole object draw run again per ghost, inside the loop
            -- 0x80049458..0x80049544. One row per ghost with the ring depth
            -- `s0` and the seat `s3`, so the rows under one frame counter
            -- count that frame's ghosts.
            -- The node `s1` then holds the ghost's ring position (`+0x14..+0x18`),
            -- cursor `+0x68` and clip record `+0x4C`; the actor `s4` holds
            -- the live ring slot 0 (`+0x4C` position, `+0x17A` cursor).
            local ghosts = probe.csv_open(probe.out_path("ghosts.csv"),
                "vsync,frame,depth,seat,gx,gy,gz,gcur,grec,lx,ly,lz,lcur,lrec,rate,parts,frames,loop_to,loop_end,a21b,a1da,a14c,a1dc,m1,m2")
            probe.arm_breakpoint(0x8004950C, "Exec", 4, "ghost", function()
                local r = PCSX.getRegisters().GPR.n
                local nd, ac = tou32(r.s1), tou32(r.s4)
                local rec = u32(nd + 0x4C)
                local hdr = u32(rec + 0x88)
                local rd = function(a) return probe.read_u8(a) or 0 end
                -- A clip-morph slot's key bytes 1..4 (FUN_800495C8), `-` empty.
                local morph_keys = function(slot)
                    local m = u32(slot)
                    if m == 0 then return "-" end
                    return string.format("%d:%d:%d:%d", rd(m + 1), rd(m + 2), rd(m + 3), rd(m + 4))
                end
                ghosts:row("%d,%d,%d,%d,%d,%d,%d,%d,0x%08X,%d,%d,%d,%d,0x%08X,%d,%d,%d,%d,%d,%d,%d,%d,%d,%s,%s",
                    last_elapsed, u32(FRAME_COUNTER), tou32(r.s0), tou32(r.s3),
                    s16(nd + 0x14), s16(nd + 0x16), s16(nd + 0x18), u16(nd + 0x68), rec,
                    s16(ac + 0x4C), s16(ac + 0x4E), s16(ac + 0x50), u16(ac + 0x17A), u32(ac + 0x234),
                    rd(ac + 0x21D), rd(hdr), rd(hdr + 1), rd(rec + 0x85), rd(rec + 0x86),
                    rd(ac + 0x21B), rd(ac + 0x1DA), u16(ac + 0x14C), rd(ac + 0x1DC),
                    morph_keys(rec + 4), morph_keys(rec + 8))
            end)
        end
        if probe.getenv_num("LEGAIA_RANGE_TRACE", 0) ~= 0 then
            -- Each entry of the range law FUN_8004E2F0(attacker a0, target
            -- a1) (breakpoint core): the caller, the attacker's live pair,
            -- the target's live and body pairs, its heading and its anim
            -- node cursor. The pairs the law reads are the attacker's live
            -- `+0x34` / `+0x38` against the target's body `+0x3C` / `+0x40`.
            local range = probe.csv_open(probe.out_path("range.csv"),
                "vsync,st7,phase,ra,att,tgt,ax,az,tx,tz,bx,bz,tf,tcur,tclip")
            probe.arm_breakpoint(0x8004E2F0, "Exec", 4, "range", function()
                local r = PCSX.getRegisters().GPR.n
                local att, tgt = tou32(r.a0), tou32(r.a1)
                if att > 7 or tgt > 7 then return end
                local a, t = actor(att), actor(tgt)
                if a == nil or t == nil then return end
                local node = u32(t + 0x22C)
                local cx = u32(CTX_PTR)
                range:row("%d,%d,%d,0x%08X,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d", last_elapsed,
                    ptr_ok(cx) and u8(cx + 7) or -1, ptr_ok(cx) and u8(cx + 0x279) or -1, tou32(r.ra),
                    att, tgt, s16(a + 0x34), s16(a + 0x38), s16(t + 0x34), s16(t + 0x38),
                    s16(t + 0x3C), s16(t + 0x40), u16(t + 0x46), ptr_ok(node) and u16(node + 0x68) or -1,
                    u8(t + 0x1D9))
            end)
        end
        if FORCE_ROW ~= "" then
            -- FUN_801DA600 returns the formation row in v0; rewriting its
            -- bytes on the return seats the forced monsters.
            probe.arm_breakpoint(0x801DA600, "Exec", 4, "forcerow", function()
                local r = PCSX.getRegisters()
                local p = tou32(r.GPR.n.v0)
                if not ptr_ok(p) then return end
                local i = 0
                for b in string.gmatch(FORCE_ROW, "[^,]+") do
                    probe.write_u8(p + i, tonumber(b)); i = i + 1
                end
                forced_row = true
                PCSX.log(string.format("[forcerow] row@0x%08X forced %s", p, FORCE_ROW))
            end)
        end
        if MONSTER_PICK then
            -- 0x801DAF50 is the instruction after the AI pick's delay slot
            -- in FUN_801DABA4 (`jal 0x801E9FD4` at 0x801DAF48 with
            -- a0 = ctx[+0x274] - 3), and FUN_801DB124 is called next: the
            -- queue the pick wrote (+0x1DE category, +0x1DF.. stream,
            -- +0x1DD target) is final here and nothing has read it yet.
            probe.arm_breakpoint(0x801DAF50, "Exec", 4, "monsterpick", function()
                if injected then return end
                local cx = ctxp()
                if cx == nil then return end
                local seat = u8(cx + 0x274)
                if seat < 3 or (CASTER_SEAT >= 3 and CASTER_SEAT <= 7 and seat ~= CASTER_SEAT) then
                    return
                end
                local a = actor(seat)
                if a == nil then return end
                local was_cat, was_id = u8(a + 0x1DE), u8(a + 0x1DF)
                if MP_TOPUP > 0 then probe.write_u16(a + 0x150, MP_TOPUP) end
                probe.write_u8(a + 0x1DE, probe.inject_category)
                probe.write_u8(a + 0x1DF, SPELL)
                probe.write_u8(a + 0x1DD, TARGET_SEAT)
                for i, v in ipairs(CAST_QUEUE) do probe.write_u8(a + 0x1DF + i, v) end
                for _, pv in ipairs(POKE32) do probe.write_u32(pv[1], pv[2]) end
                injected = true
                inject_vsync = last_elapsed
                PCSX.log(string.format(
                    "[inject t%d] monster pick seat=%d was cat=%d id=0x%02X -> spell=0x%02X target=%d",
                    last_elapsed, seat, was_cat, was_id, SPELL, TARGET_SEAT))
            end)
        end
        return {}
    end,

    on_capture = function(c, elapsed)
        probe.cast_elapsed = elapsed
        last_elapsed = elapsed
        probe.voice_log.sample(elapsed)
        local cx = ctxp()
        local cs = actor(CASTER_SEAT == 255 and 0 or CASTER_SEAT)
        probe.pad_release(probe.BTN.CROSS)
        if (cx == nil or cs == nil) and probe.end_film.at.s ~= nil then
            -- An end film past the battle: the context is gone, the frames
            -- and the end states go on.
            local st7 = probe.end_film.step(nil, 0, 0, elapsed)
            local shot, w, h, bpp = "", 0, 0, 0
            if (elapsed - cast_vsync) % SHOT_EVERY == 0 and shots < MAX_SHOTS then
                shot, w, h, bpp = take_shot(elapsed)
            end
            meta:row("%d,%d,0,%d,%d,0,0,0,0,0,0,-1,-1,-1,-1,-1,-1,-1,-1,%s,%d,%d,%d,%d,0,0,0,0,0,%d,%d,%d,0",
                elapsed, st7, probe.end_film.acting or 0, probe.read_scratch_u8(0x1F800393),
                shot, w, h, bpp, u32(FRAME_COUNTER), u32(RAND_SEED), probe.cast_fade_back(), probe.frame_cost_newest())
            if probe.end_film.over(elapsed) or elapsed >= done_vsync + TAIL then c.request_quit = true end
            return
        end
        if cx == nil or cs == nil then return end
        probe.run_away.step(cx, elapsed, cast_seen)
        if not injected and not PHYSICAL and elapsed < PRESS_UNTIL then
            local sub = elapsed % PRESS_PERIOD
            if sub >= PRESS_PERIOD / 2 and sub < PRESS_PERIOD / 2 + 4 then
                probe.pad_force(probe.BTN.CROSS)
            end
        end
        local in_battle = u8(cx) >= 1 and u8(cx) <= 3 and u8(cx + 1) >= 1 and u8(cx + 1) <= 4
            and (FORCE_ROW == "" or forced_row)
        if in_battle and probe.cast_cfg.party_spd > 0 and not injected then
            for sx = 0, 2 do
                local a = actor(sx)
                if a ~= nil and u16(a + 0x14E) > 0 then probe.write_u16(a + 0x164, probe.cast_cfg.party_spd) end
            end
        end
        local st7 = u8(cx + 7)
        local acting = u8(cx + 0x13)
        local flow = u8(cx + 6) * 256 + st7
        if flow ~= last_flow and not injected then
            PCSX.log(string.format("[flow t%d] ctx6=0x%02X ctx7=0x%02X acting=%d",
                elapsed, u8(cx + 6), st7, acting))
            last_flow = flow
        end
        if PHYSICAL and not injected and in_battle then
            injected = true
            inject_vsync = elapsed
        end
        if not injected and not MONSTER_PICK and in_battle and st7 == INJECT_STATE
            -- ctx[+0x13] still names the actor before this one at 0x0A; the
            -- seat about to act is ctx[+0x274].
            and (CASTER_SEAT == 255 or CASTER_SEAT >= 3 or u8(cx + 0x274) == CASTER_SEAT) then
            injected = true
            inject_vsync = elapsed
            local seats = {}
            if CASTER_SEAT == 255 then seats = { 0, 1, 2 } else seats = { CASTER_SEAT } end
            for _, s in ipairs(seats) do
                local a = actor(s)
                if a ~= nil then
                    if MP_TOPUP > 0 and probe.inject_category == 2 then probe.write_u16(a + 0x150, MP_TOPUP) end
                    probe.write_u8(a + 0x1DE, probe.inject_category)
                    -- The clip the command ring stamps at the commit.
                    if probe.inject_category == 1 or probe.inject_category == 4 then
                        probe.write_u8(a + 0x1E7, probe.inject_category == 4 and 0x10 or 9)
                    end
                    probe.write_u8(a + 0x1DF, SPELL)
                    probe.write_u8(a + 0x1DD, TARGET_SEAT)
                end
            end
            for _, pv in ipairs(POKE32) do probe.write_u32(pv[1], pv[2]) end
            if probe.cast_cfg.learn_level > 0 then
                for _, s in ipairs(seats) do
                    local rec = 0x80084708 + s * 0x414
                    probe.write_u8(rec + 0x13D, SPELL)
                    probe.write_u8(rec + 0x161, probe.cast_cfg.learn_level)
                end
            end
            PCSX.log(string.format("[inject t%d] spell=0x%02X target=%d acting=%d",
                elapsed, SPELL, TARGET_SEAT, acting))
        end
        if probe.pairs_csv ~= nil and in_battle then
            local cols = {}
            for s = 0, 7 do
                local a = actor(s)
                if a ~= nil then
                    local node = u32(a + 0x22C)
                    local function s16(off)
                        local v = u16(a + off)
                        return v >= 0x8000 and v - 0x10000 or v
                    end
                    cols[#cols + 1] = string.format("%d,%d,%d,%d,%d,%d,%d,%d,%d", s16(0x34), s16(0x38), s16(0x3C), s16(0x40),
                        u32(a + 4) ~= 0 and 1 or 0, u8(a + 0x1D9),
                        ptr_ok(node) and u16(node + 0x68) or -1, u16(a + 0x46), u16(a + 0x16E))
                else
                    cols[#cols + 1] = "0,0,0,0,-1,-1,-1,-1,0"
                end
            end
            probe.pairs_csv:row("%d,%d,%d,%d,%s", elapsed, st7, acting, probe.read_scratch_u8(0x1F800393), table.concat(cols, ","))
        end
        if not injected and in_battle then pre_trace_row(cx, st7, acting, elapsed) end
        if not injected then return end
        if SAVE_INJECT and not inject_saved then
            inject_saved = true
            pcall(function()
                local w = PCSX.createSaveState()
                local sh = Support.File.open(probe.out_path("state_inject.rawsstate"), "TRUNCATE")
                sh:writeMoveSlice(w); sh:close()
            end)
            -- The displayed-frame sidecar beside it (LEGAIA_DISPLAYED_SIDECAR=1).
            probe.displayed.write(probe.out_path("state_inject.rawsstate"))
            PCSX.log(string.format("[inject t%d] state written: state_inject.rawsstate", elapsed))
        end
        -- Cast begin (0x28) is the state every Magic action passes through
        -- first - a party summon, a monster spell, a capture-class cast - and
        -- the engine recorder starts on the same one. A physical recording
        -- starts on the state's own instant, a heal's Spirit / Item flow
        -- 0x3C..0x40 among them (the harvester saves heals at 0x3E); without
        -- those the recording waited for the next actor's strike.
        if not cast_seen and ((PHYSICAL and probe.run_away.on and st7 == 0x65) or (PHYSICAL and not probe.run_away.on and ((st7 >= 0x14 and st7 <= 0x20) or st7 == 0x2B or st7 == 0x70 or st7 == 0x6E or (st7 >= 0x3C and st7 <= 0x40))) or (not PHYSICAL and probe.begins_on(st7)
            and ((CASTER_SEAT == 255 and acting < 3) or acting == CASTER_SEAT))) then
            cast_seen = true
            cast_vsync = elapsed
            ground_at_cast = ground_pairs()
            guard_at_cast = guard_seats()
            caster_at_cast = acting
            target_at_cast = u8(actor(acting) + 0x1DD)
            PCSX.log(string.format("[cast t%d] caster=%d ground=%s", elapsed, acting, ground_at_cast))
            if probe.cast_cfg.monster_hp > 0 then
                for s = 3, 7 do
                    local a = actor(s)
                    if a ~= nil and u16(a + 0x14C) > 0 then
                        probe.write_u16(a + 0x14C, probe.cast_cfg.monster_hp)
                        probe.write_u16(a + 0x172, probe.cast_cfg.monster_hp)
                    end
                end
            end
            -- LEGAIA_XP_TO_LEVEL: each named roster record's cumulative EXP
            -- (+0x0) one short of its next threshold (+0x4), so the fight's
            -- reward levels the character on the results frame.
            for c in string.gmatch(probe.getenv("LEGAIA_XP_TO_LEVEL", ""), "[^,]+") do
                local rec = 0x80084708 + tonumber(c) * 0x414
                local next_xp = u32(rec + 4)
                if next_xp > 0 then
                    PCSX.log(string.format("[cast t%d] char %s exp %d -> %d", elapsed, c, u32(rec), next_xp - 1))
                    probe.write_u32(rec, next_xp - 1)
                end
            end
            -- LEGAIA_PARTY_HP: the standing party's HP, its readout and no
            -- pending delta, so a monster's hit can end the fight.
            if probe.cast_cfg.party_hp > 0 then
                for s = 0, 2 do
                    local a = actor(s)
                    if a ~= nil and u16(a + 0x14C) > 0 then
                        probe.write_u16(a + 0x14C, probe.cast_cfg.party_hp)
                        probe.write_u16(a + 0x172, probe.cast_cfg.party_hp)
                        probe.write_u32(a + 0x10, 0)
                    end
                end
            end
            PCSX.log(string.format("[cast t%d] cast begin loader=%d", elapsed, u8(LOADER_ID)))
        end
        -- 0x65: the Spikefish flute's flee leaves the summon band for the run
        -- band's wait instead (PROT 0925, arm 8) and the fight ends there.
        if cast_seen and not done_seen and (st7 == 0x50 or st7 == 0x51 or st7 == 0x5A or st7 == 0x65) then
            done_seen = true
            done_vsync = elapsed
            PCSX.log(string.format("[done t%d] st7=0x%02X", elapsed, st7))
        end
        if probe.end_film.field > 0 and done_seen then
            st7, acting = probe.end_film.step(cx, st7, acting, elapsed)
        end

        local shot, w, h, bpp = "", 0, 0, 0
        if cast_seen and (elapsed - cast_vsync) % SHOT_EVERY == 0 and shots < MAX_SHOTS then
            shot, w, h, bpp = take_shot(elapsed)
        elseif not cast_seen and probe.pre_shots_seed and st7 >= 0x0C and st7 <= 0x1D then
            -- The walk-in ahead of the cast, every vsync: an earlier
            -- seat's seed recentre and approach (LEGAIA_PRE_SHOTS=2).
            shot, w, h, bpp = take_shot(elapsed)
        end
        if cast_seen and RAM_AT[elapsed - cast_vsync] then
            local buf = probe.read_bytes(0x80000000, probe.RAM_SIZE)
            if buf ~= nil then
                local fh = io.open(probe.out_path(string.format("ram_%05d.bin", elapsed)), "wb")
                if fh ~= nil then fh:write(tostring(buf)); fh:close() end
            end
            pcall(function()
                local w = PCSX.createSaveState()
                local sh = Support.File.open(probe.out_path(string.format("state_%05d.rawsstate", elapsed)), "TRUNCATE")
                sh:writeMoveSlice(w); sh:close()
            end)
            -- The displayed-frame sidecar beside it (LEGAIA_DISPLAYED_SIDECAR=1).
            probe.displayed.write(probe.out_path(string.format("state_%05d.rawsstate", elapsed)))
        end
        local hp = {}
        for s = 0, 7 do
            local a = actor(s)
            hp[#hp + 1] = a and u16(a + 0x14C) or -1
        end
        meta:row("%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%s,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d",
            elapsed, st7, u8(cx + 0x279), acting, probe.read_scratch_u8(0x1F800393),
            u8(cx + 6), u16(cx + 0x6D8), u16(cx + 0x6DA), u32(cx + 0x87C), s32(GIMARD_CD),
            u8(LOADER_ID), hp[1], hp[2], hp[3], hp[4], hp[5], hp[6], hp[7], hp[8],
            shot, w, h, bpp, u32(FRAME_COUNTER), u8(cx + 0x276),
            s32(XA_SPAN), s16(CD_BUSY), u16(CD_MODE), s16(CD_READ), u32(RAND_SEED), probe.cast_fade_back(),
            probe.frame_cost_newest(), u8(cx + 0x26D))
        if cast_seen then probe.cast_seats:row(elapsed, actor) end
        probe.cast_parts_row(cast_seen, elapsed, st7, cx)
        probe.arm_pending_watches()
        probe.gpu_cost_row(elapsed, st7, cx)
        -- creature.csv: pool slot 7's clip, staged byte, cursor and stand, the
        -- engine recorder's file of the same name.
        if cast_seen then
            local a = actor(7)
            if a ~= nil then
                local node = u32(a + 0x22C)
                local function sh7(off)
                    local v = u16(a + off)
                    if v >= 0x8000 then v = v - 0x10000 end
                    return v
                end
                creature:row("%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d", elapsed, u8(a + 0x1D9), u8(a + 0x1DA),
                    ptr_ok(node) and u16(node + 0x68) or -1, sh7(0x34), sh7(0x36), sh7(0x38), sh7(0x46),
                    u16(a + 0x1BA), u32(a + 0x04), u8(a + 0x21C), u16(a + 0x14C))
            end
        end
        -- The cue ring's ready edges (see sfx.csv in the header).
        for i = 0, 3 do
            local id = s16(probe.cast_sfx.ring + i * 2)
            local ready = id >= 0 and u32(probe.cast_sfx.timers + i * 4) == 0
            if ready and (not probe.cast_sfx.ready[i + 1] or probe.cast_sfx.prev[i + 1] ~= id) then
                probe.cast_sfx.csv:row("%d,%d,%d,%d,%d,%d,%d", elapsed, u32(FRAME_COUNTER), st7, u8(cx + 0x279),
                    i, id, u32(0x8007BABC) == u32(0x8007BAA0) and 1 or 0)
            end
            probe.cast_sfx.ready[i + 1], probe.cast_sfx.prev[i + 1] = ready, id
        end
        local function sh(a)
            local v = u16(a)
            if v >= 0x8000 then v = v - 0x10000 end
            return v
        end
        cam:row("%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d",
            elapsed, st7, u8(cx + 0x279), probe.read_scratch_u8(0x1F800393),
            u16(0x8007B790) % 4096, u16(0x8007B792) % 4096,
            s32(0x800840B8), s32(0x800840BC), s32(0x800840C0),
            sh(cx + 0x118C + 1 * 4), sh(cx + 0x118C + 1 * 4 + 2),
            sh(cx + 0x118C + 5 * 4), sh(cx + 0x118C + 5 * 4 + 2))
        local ba = actor(math.min(acting, 7))
        if ba ~= nil then
            local node = u32(ba + 0x22C)
            local function s16(a)
                local v = u16(a)
                if v >= 0x8000 then v = v - 0x10000 end
                return v
            end
            -- Then the facing +0x46 and the target's (+0x1DD) live and body
            -- pairs: the pair a strike's heading and range law read.
            local ta = actor(math.min(u8(ba + 0x1DD), 7))
            local function pair(a, o) return ta ~= nil and s16(a + o) or 0 end
            body:row("%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d",
                elapsed, st7, acting, u8(ba + 0x1D9), ptr_ok(node) and u16(node + 0x68) or -1,
                s16(ba + 0x34), s16(ba + 0x38), s16(ba + 0x3C), s16(ba + 0x40),
                -s32(0x80089118), -s32(0x80089120),
                -s16(cx + 0x118C + 6 * 4 + 2), -s16(cx + 0x118C + 8 * 4 + 2), u32(cx + 0x87C),
                u16(ba + 0x46), pair(ta, 0x34), pair(ta, 0x38), pair(ta, 0x3C), pair(ta, 0x40),
                ta ~= nil and u16(ta + 0x46) or -1)
        end
        -- The module phase counts as movement: a slot-B module runs every
        -- arm inside one band state.
        local park_key = st7 * 256 + u8(cx + 0x279)
        if park_key ~= park_st7 then park_st7, park_since = park_key, elapsed end
        if not done_seen and elapsed - park_since >= PARK then
            parked = true
            PCSX.log(string.format("[park t%d] action state 0x%02X phase %d unchanged for %d vsyncs",
                elapsed, st7, u8(cx + 0x279), PARK))
            c.request_quit = true
        end
        if done_seen and elapsed >= done_vsync + TAIL then c.request_quit = true end
        if probe.end_film.field > 0 and probe.end_film.over(elapsed) then c.request_quit = true end
    end,

    on_done = function()
        PCSX.log(string.format("[cast-seq] inject=%d cast=%d done=%d shots=%d",
            inject_vsync, cast_vsync, done_vsync, shots))
        if meta then meta:close() end
        if body then body:close() end
        if cam then cam:close() end
        if probe.cast_sfx.csv then probe.cast_sfx.csv:close() end
        if probe.voice_log.keys then probe.voice_log.keys:close(); probe.voice_log.seq:close() end
        if probe.cast_parts then probe.cast_parts:close() end
        if probe.cast_seats.csv then probe.cast_seats.csv:close() end
        local fh = io.open(probe.out_path("done.txt"), "w")
        if fh then
            fh:write(string.format("inject=%d\ncast=%d\ndone=%d\nshots=%d\ncaster=%d\nspell=%d\ntarget=%d\ncast_target=%d\nground=%s\nguard=%s\nparked=%d\n",
                inject_vsync, cast_vsync, done_vsync, shots, caster_at_cast, SPELL, TARGET_SEAT, target_at_cast, ground_at_cast,
                guard_at_cast,
                parked and math.floor(park_st7 / 256) or -1))
            fh:close()
        end
        PCSX.quit(0)
    end,
})
