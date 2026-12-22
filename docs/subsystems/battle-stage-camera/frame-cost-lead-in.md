# Frame step: lead-ins, slow frames and the ring

Part of [battle stage and camera](../battle-stage-camera.md): how a film is set up before its
first frame, where a slow frame's vsyncs go, the port's per-vsync tick and what the cost ring
holds. The terms are defined on the [census page](frame-cost-census.md#vocabulary).

<a id="the-films-lead-in"></a>
## Film lead-in

A film replays rounds to reach the state or cast it records, and those rounds are priced on the
action-state table, not on the census. The replayed rounds draw `rand()` on the frame step, so
pricing them differently would change the round the film reaches its gate on. The rounds before
the gate are a harness device, not the cast under test, so `LEGAIA_LEADIN_TABLE_COST=1` (through
`--engine-env`) prices them on the table and raises the census where the film starts: the
capture's gate, or the recorder's cast begin on a seeded spell.

The effect of the setting on each film set is in the [case
notes](frame-cost-case-notes.md#film-lead-in).

### First passes of a film

The table's lead-in leaves its ring behind, and the film opens on it. Where the film and the
recording open on different steps, the cause is the frame the engine stands on before the cast,
and not the price of a primitive ([measurements](frame-cost-case-notes.md#first-passes)).

The same setting also prices the film's first pass on the table: the recorder learns the film has
started only behind the tick that opened it, and the census comes back on the next. Retail's ring
entry for that pass is its own frame's, read inside the pass. The harness therefore prices that
pass again once the census has counted it (`World::reprice_opening_pass_on_census`, the push
redone from the ring as it stood before it).

A film no gate seeds a ring on (the seeded spells and the casts filmed from a gate outside the
strike loop) runs on from the capture state's own ring instead of the lead-in's table entries: the
driver reads it off the state (`0x80084098`, cursor `0x8007B758`) as `LEGAIA_FILM_COST_RING`.

### Voice seek in the lead-in

Action state `0x0A` waits for the battle voice's seek. A capture drive crosses the command band
in a few ticks and lands its side-band read there, and the drive then finds the seek over, as
retail's captures do. The replayed rounds of a film were found on the longer wait, so
`LEGAIA_LEADIN_SEEK=1` keeps that wait up to the gate. Without it the fight is dealt differently:
three reaction films win or lose it before the recorded action, and
`map03_acid_slime_strike` records another attack.

### Span law in the lead-in

The span law is held off in the lead-in in the same way (`LEGAIA_LEADIN_SPAN_LAW=1`), because its
longer frames would re-deal the rounds the replay plays to the gate. The span law then carries the
CD stop watch's wait into the film.

Three corrections were needed before the span law and the census together matched the table's
scores:

- The scanline wash has a CPU cost of its own. PROT 0898's colour wash in its scanline modes
  (`ctx[+0x27D]` `1` / `2`) builds every screen line on the CPU (`FUN_801F2410`,
  `0x801F2958..0x801F2D20`: a `236`-instruction body with two `div`, two `mult` and a `POLY_FT4`
  linked per strip through `FUN_8003D2C4`, for each of `224` lines), work the census does not
  count, since the wash is a screen layer. About `580` cycles a line on PCSX-Redux is `60` hblanks
  a frame (`SCANLINE_WASH_WORK`). Grade `disassembly` for the loop, an instruction count for the
  price.
- A spent line does not load the Done band. The census prices a cast's tail frames under retail's,
  so a voice line covers more of the port's passes than of retail's and loads `0x51` on step `4`
  where retail's runs `3` (Scythe Wind, Water Crystals, Terio Punch). The Done band's cut to the
  line's span on retail's frames ([a voice line loads no Done-band
  frame](frame-cost-gpu.md#a-voice-line-loads-no-done-band-frame)) runs under the law too.
- A cue's distance on the engine side is counted on its game clock. A frame's overrun ticks drain
  no game time (`Side::live_clock`), as retail's game clock spreads a slow frame's step over its
  vsyncs, so a cue keyed on the next pass of an eight-vsync frame does not read a pass late
  (Astral Wave's `0x2B`). This is a harness rule.

### Defaults

The census and the span law are both on by default (`WorldToggles::battle_poly_frame_cost`,
`battle_frame_span_law`; `LEGAIA_BATTLE_POLY_COST=0` / `LEGAIA_BATTLE_FRAME_SPAN=0` lower them on
a native session). The battle stills take both lead-in settings (`battle_run`'s child, and the
headless seed runs the table and the default overrun), so a still's replay reaches its capture on
the same rounds.

The Seru band's two tail states keep the table under the census, as the band does (`0x37` /
`0x38`, `World::push_frame_cost`). Their own frames' work sits under the step-`2` edge on every
Seru film (retail's `172..370` hblanks), and retail still runs them at `2` and `3` off the band's
frames left in the ring, which the band's arm tables stand in for with their step alone.

The film scores, and the films that still differ, are in the case notes, for the
[census](frame-cost-case-notes.md#census-and-span-law-on-the-film-sets) and for the [window's own
count](frame-cost-case-notes.md#window-count-on-the-film-sets).

<a id="where-a-slow-frames-vsyncs-go"></a>
## Vsyncs of a slow frame

A battle frame runs past its step because of its own cost, and no battle routine waits. No battle
overlay calls `VSync` (`FUN_8005FB84`) or `DrawSync` (`FUN_80058104`), and the forced step
`gp+0x5D8` and the floor `0x8007B9D8` have no writer that runs in a battle (`jal` scan of every
image, `find-gp-relative-refs.py 0x5d8 --prot` and `--va 0x8007b9d8 --prot`). The slow frames the
films differ on are therefore work and the CD stop watch, as `--cd-trace` recordings show
([`cd-poll-steps.py`](../../../scripts/ci/cd-poll-steps.py)'s frame split). Four examples are in
the [case notes](frame-cost-case-notes.md#slow-frames).

Grade `disassembly` for the absence of a wait, `capture` for the examples.

A capture recovers only its newest sixteen frames. `gp+0x480` counts frames and
the libetc vsync count `0x8007A894` counts vsyncs, but the frame counter
restarts somewhere no `SCUS_942.54` store shows (only its increment at
`0x80016BA8` is there) and nothing records the vsync count beside it. Two
captures of one session show how mixed the steps are:
`player_steal_skeleton_pre` to `_banner` is `304` vsyncs over `115` frames.

<a id="port"></a>
## Port of the frame clock

The engine ticks once a vsync, which keeps every per-vsync rate
whatever the step; the step only places the frame boundaries.
`BattleFrameClock` groups the ticks into frames - two vsyncs by default - for
the root-motion carry and the camera (`BattleCamera::set_frame_step`). The
camera keeps every tween's length in display frames: a step fires every `step`
vsyncs, the walker scales each increment by it, a tween armed over `a3` frames
lands in `a3 / step` steps (`frames_to_steps`; `steps_of` for the glides
authored in default-step steps), and the idle orbit turns `2 * step` a step.

Outside a summon band a frame runs the frame driver's own law over a measured cost ([ring entries](#what-the-ring-holds)). Inside a band, each module arm runs on a step read off a retail
recording of the cast (`legaia_engine_cast::cast_module_frame_step`,
`World::apply_cast_arm_frame_step`): a band opens at `1` and its whole-screen arms read `4` on
PCSX-Redux, where a voiced arm's frames carry the [CD stop
watch](frame-cost-cd.md#the-cd-stop-watch); the players' timing reads the same arms at a console's
CD response time. The table is a measurement standing in for the frame's cost. It is not game data
and does not model the cause; the [arm step table](arm-step-table.md#what-the-arm-step-table-is)
says how far it holds.

The capture band reads a second table of the same measurement (`capture_arm_frame_step`), keyed on
the action id because one module's bodies differ, off harvest-state casts: its arms read `3` or
`4` on the emulator's cost model where the default is `2`, and an arm that seats a record every
pass seats half as many at `4` (V-Windhash's blade trail;
[cast-module](../cast-module/notes-enemy-casts.md#prot-0947-v-windhash-and-neo-windhash)). The
enemy cast films add the casts the harvest states never reached, and a cast no recording names
keeps the ordinary step in every arm ([the capture band on the films](frame-cost-gpu.md#the-capture-band-against-the-films)).

A replay that knows retail's step installs it while the action SM sits in one state
(`World::seed_battle_frame_step`). The pass that leaves that state hands the frame back to the
ordinary step, and the arm tables and the ring set it from there. The retail-compare drive does so
for a replayed cast caught in the summon close-up `0x33` / `0x34`, where each pass re-arms case
`0x12`'s three-frame tween: at step `3` the walker lands it every pass, at `2` it trails
([retail-compare](../../tooling/retail-compare/battle-camera-ease.md)).

<a id="a-pass-runs-on-the-step-the-frames-before-it-left"></a>
## Order of the step and the wait

A pass runs and is waited out on the step that the frames before it left; the step its own cost
raises belongs to the next pass. The frame-end pass stores the new step to `0x1F800393`
(`0x80017130..0x8001715C`, floor at `0x80017198`), waits `VSync(0x1F800392)`
(`0x800171B0..0x800171C0`), and only then copies the new step into `0x1F800392` (`0x800171D8`). A
pass's step and its frame's length are one value, read off the ring through the frame before it.
The first frame of an expensive draw therefore runs on the cheaper step
([example](frame-cost-case-notes.md#step-order-in-fire-breath)).

`FrameCostRing::push` keeps this order: it stores a pass's cost and returns the step of the next
one, and the engine installs that step when the next pass opens its frame
(`BattleState::pending_frame_step`, taken by `World::battle_sm_pass_due` and the per-pass claims
beside it, and only by a claim of a later frame than the one that left it), so the pass that
raised it is still waited out on the step it ran at. The effect scene graphs claim the pass's own
frame in the frame tail, after the pass has run (`World::summon_fx_pass_vsyncs`,
`World::action_fx_pass_vsyncs`); taken there, every new step re-timed the pass that raised it.

An arm table's step is the arm's own frames' cost and goes through the ring the same way, so a
more expensive arm's first pass runs on the step the frames before it left and the arm's own step opens
its second pass, as retail's ramps read: Nova's arm 3 runs `1` then `4`, Vera's arm 4 `2`, `2`,
`2` then `4`, Palma's arm 5 `2` then `4`. A cheaper arm after an expensive one runs the ring's
step until the expensive entries leave it ([below](arm-step-table.md#what-the-arm-step-table-is)).
Spanning a pass's own frame with the step its push returned would shorten every ring-driven step
change by a pass, and spanning it with the step read before the push would leave the pass's drain
a step behind its frame.

<a id="what-the-ring-holds"></a>
## Ring entries

A ring entry is the larger of the CPU's time and the GPU's time for the last table:
`max(cpu, gpu of the last table)`. `FUN_800173BC` reads the hblanks since the last vsync
(`VSync(1)`, stored at `gp+0x3A8`), waits on `DrawSync(0)`, and reads them again (`gp+0x3AC`, the
value it returns). Across the library's PCSX-Redux battle states the two words agree on `.997` of
them, so on that machine the entry is the CPU's time alone and the GPU has no cost. Mednafen
states do show a gap, up to `127` hblanks.

On PCSX-Redux the GPU half is free, by the emulator's own source. Its interpreter adds two cycles
an instruction (`Emulator::BIAS`, `src/core/psxinterpreter.cc`) and one more for each data load
and store through the memory map (`src/core/psxmem.cc`), with no cost for a GTE operation; a GPU
ordering-table DMA completes after as many cycles as the chain holds words
(`scheduleGPUDMAIRQ(gpuDmaChainSize(..))`, `src/core/gpu.cc`), and the GPU status word always
reads idle. Fill area, semi-transparency and primitive setup cost nothing, so `DrawSync(0)`
returns at once: a profile of `party_basic_attack_vs_gobu_gobu` puts `0.1` hblanks of each
`326`-hblank frame inside `FUN_80058104`. On Mednafen a field state can be GPU-bound as a battle
can: `keikoku_chest_pre` reads CPU `236` and entry `287` (the table model `270`),
`zenoir_summon_mid_cast` CPU `141` and entry `268`.
