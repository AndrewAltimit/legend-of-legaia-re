# Cutscene: record pacing on the 60 Hz sub-clock

Part of [cutscenes](../cutscene.md): the sub-clock that paces timeline records.

Retail paces cutscene records in **display frames**, and the two clocks that matter both count
them through the same factor:

- Op-`0x4A` `WAIT_FRAMES` accumulates `DAT_1F800393` into `ctx[+0x54]` per visit and returns to
  the caller while the sum is below the operand (`overlay_0897_801de840.txt`, case `0x4A`).
- The camera mover accumulates the same `DAT_1F800393` into its progress (`FUN_801DC0BC`).

`DAT_1F800393` is the adaptive frame-skip factor - the number of display frames one logic tick
spans (it reads `2`-`3` through the opening chain). A logic tick that runs once per `dt` display
frames and credits `dt` per visit banks one unit per display frame on average, so **every
authored duration is a duration in 60 Hz frames**, to within one game frame.

That last game frame is measurable. The op credits the frame that *reaches* it as well, and
passes on the first visit whose sum is at or past the operand (`0x801E09CC..0x801E0A00`:
`ctx[+0x54] += DAT_1F800393`, compare, clear on the pass), so a wait of `N` at step `s` holds its
record for `s * (ceil(N / s) - 1)` vsyncs:

| Step | Scene and record | Operand → vsyncs held |
|---|---|---|
| `2` | `opstati` `P2[0]`, `opurud` `P2[9]` | `6` → `4`, `30` → `28`, `32` → `30`, `45` → `44`, `80` → `78`, `90` → `88` |
| `3` | `opdeene` `P2[18]`, `opstati` `P2[0]` | `5` → `3`, `8` → `6`, `10` → `9`, `30` → `27`, `40` → `39`, `45` → `42` |
| `4` | `opurud` `P2[9]` | `5` → `4`, `15` → `12`, `45` → `44`, `50` → `48`, `75` → `72`, `90` → `88`, `430` → `428` |

Every row is read off a per-vsync capture of the zero-input opening chain
(`scripts/pcsx-redux/autorun_opdeene_pacing.lua` from the New Game state): all 59 waits the chain
holds at one step from end to end fit the formula, at every residue of the operand the chain
offers. The step is the adaptive one, not the floor - `opdeene` runs at `3` because its prescript
stager raises the floor, while `opstati` and `opurud` sit on a floor of `2` and step by `2`, `3` or
`4` as their frames cost. A wait the step changes under still fits the per-visit rule (each visit
adds that frame's step). No field scene steps by `1`: that floor belongs to the name entry, the
menus and the battle.

One engine tick is one vsync, and the record contexts are stepped on every one
([`World::step_spawned_record_contexts`](../../../crates/engine-core/src/world/narration.rs)), so the
field VM's frame delta is the game frame's length on the vsyncs that are game frames and zero
between them (`FrameClock::script_frame_delta`, keyed on the actor pool's game-tick clock). The
wait sum then moves exactly as retail's does, and a record that reaches a wait between two game
frames falls onto the frame grid at its first credit. Crediting one unit per vsync instead holds
a wait for `N - 1` ticks - up to two vsyncs long per wait at step `3`, which over the opening
record's waits put it some thirty vsyncs behind retail by its last vignette. The narration roller
counts the same display frames, and `World::clock.display_frames` counts elapsed display frames
for consumers that advance in retail-frame time - the camera glide diffs it rather than counting
ticks.

A voice line breaks the "duration in 60 Hz frames" rule. The field's CD-XA one-shot
`FUN_8003D53C` installs the same stop watch the battle's clips run
([battle-stage-camera](../battle-stage-camera/frame-cost-cd.md#the-cd-stop-watch)): `FUN_8003D764` polls the
head from the CD interrupt, back to back, until it passes the clip's end sector, so the frame's
work runs in what the polls leave of the CPU and the frame outlasts the step it credits. On
PCSX-Redux the polls take about two thirds of it. `garmel` `P2[12]` (Zeto's appearance, from
`chapter2_garmel_pre_zeto`, on the recompiler and the interpreter alike) runs at step `2` and
two vsyncs a frame up to the line at `+0x43F`, then at step `4` and six to seven vsyncs a frame,
its ring entries at the clamp (`700`), until the drive word `0x8007BC20` clears `554` vsyncs
after the start; its `270`-frame wait at `+0x544` takes `393` vsyncs. Before the line and in
the opening chain, which has no voice, the waits fit the rule above. On a console the polls take
about `.065` of the CPU, so the same beat would run near its frame count.

The engine prices a field frame under a clip's read at its work over the polls' share
(`World::field_xa_polled_cost`), behind `WorldToggles::field_frame_span_law`, on the machine
`WorldToggles::field_cd_timing` names. Play runs a console's (`PLAY_FIELD_CD_TIMING`,
`console_poll_cost`): `garmel` `P2[12]`'s wait takes `268` vsyncs and the beat from the seek to
the `36 FF FF` after the wait `566`. The harnesses, films and comparison children run
PCSX-Redux's, the recordings' (`field_xa_loaded_frame_cost`, below, with the drive word held
for the read tail; `LEGAIA_FIELD_CD_TIMING=pcsx-redux` in play). A harness standing the engine on a state
saved under a line seats the drive's remaining read from the stop watch's sectors
(`RetailObs::xa_drive_left`).

The field's polls take a share of every vsync, not of the frame's work.
[`autorun_field_cd_trace.lua`](../../../scripts/pcsx-redux/autorun_field_cd_trace.lua) records
each frame's CD interrupt time (breakpoint core), and
[`field-cd-frames.py`](../../../scripts/ci/field-cd-frames.py) prices the frame's work apart from it.
Inside the frame's CPU window every trace gives the same share, `168` to `170` hblanks of CD time a
vsync of CPU time: `garmel` `P2[12]`'s line (Zeto's appearance, 90 frames), record 14's (Zeto's
defeat, `garmel_zeto_defeat_pre_line`, 171 vsyncs before its first line, Cross every 20 vsyncs; 66
frames), `rugi` `P2[72]`'s flight in (`juui1_vortex_exit_flash`, Cross every 8; 67 frames) and
`retock`'s inn stay (34 frames). So the work runs in the `94` hblanks a vsync leaves it, and the
CPU time is that stretch and nothing more: `2.77`, `2.77`, `2.80` and `2.82` times the frame's own
work (means `531`, `497`, `820` and `301` hblanks). The script once subtracted every CD interrupt up
to the next frame's `VSync(n)` return, the vsync of polls a loaded frame waits out after its
CPU-done included; that read the work short (`443`, `410`, `737`, `181`), left a remainder of about
a vsync on the Zeto and rugi frames (`258`, `251`, `280`) and read the inn's share as `210`.
What the remainder stood for is that a loaded frame works more than its unloaded neighbours
(each extra vsync's vblank among it): the inn's `301` against `278`, Zeto's lines `40` to `80`
over the unloaded frames after them. The engine priced a voiced field frame at `work * 263 / 96 + 263`
on its unloaded work estimate, the `+ 263` standing for that extra work at Zeto's size; it now prices
it by the own law below (`field_xa_loaded_frame_cost`). Filmed on both sides under the old law
(`LEGAIA_RC_WALK_COST=1`), counting the frames past `4` vsyncs:

| Beat | Retail | Engine |
|---|---|---|
| `garmel` `P2[12]`, Zeto's appearance | 90, mean `6.16` vsyncs | 90, `6.16` |
| record 14, Zeto's defeat | 65, mean `5.82` | 66, `5.85` |

The law holds no floor. The battle's loaded-frame floor (`XA_STREAM_FRAME_COST`, `1063`) is a
battle measurement, and a light field frame under a clip costs less: `retock`'s inn stay (the
rest cue's clip over `276`-hblank frames) runs every loaded frame `4` vsyncs on retail (the ring's
clamped `700`, so past `0x2D0` and under `1052`), which `work * 263 / 96 + 263` prices at `1019`;
held at the floor the engine ran them `5` vsyncs each (`inn_stay`'s attach and first chord one
vsync nearer retail without it).

The frame that starts the line is a loaded frame too. The one-shot `FUN_8003D53C` runs from
the record's op `0x36` inside the frame and issues its seek and read commands there, and the
clip's polls take the rest of it: the Zeto's-defeat trace reads the one-shot at vsync `166`, that
frame's CPU time `1109` hblanks against `347..361` for the frames before it and `1122..1167`
for the frames after, and the frame runs `5` vsyncs at step `2`. The pacer stores that time in
its ring, so the next frame already runs at step `4`. The engine prices a field frame as it
opens, before its scripts, so a line the frame's own scripts start stretches the frame after
the fact and replaces its ring sample (`World::stretch_frame_for_xa_start`,
`FrameStepTelemetry::revise_last`). Priced unloaded, that frame stays two vsyncs long and the
step stays `2`, and every loaded frame of the line runs on another grid than retail's: filmed
camera rows off retail read `204` with the stretch against `531` without it over Zeto's defeat (`700` vsyncs), `38` against `281`
over the shorter defeat film and `48` against `112` over the approach.

<a id="a-one-shot-off-a-parked-head-seeks-first"></a>
That holds for a head a seek-ahead parked on the clip's file (`garmel`'s lines run `36` with
selector `0` first). Any other one-shot seeks before it reads: the starter hands the sequencer
`FUN_8003D764` a `CdlSetloc`, whose completion issues `CdlSeekL` (`li a0,0x15` at `0x8003D7DC`),
and only the seek's completion sends the commands up to `CdlReadS` and the polls. `retock`'s inn
stay is one. Its breakpoint trace (`autorun_field_cd_trace.lua` from `retock_inn_stay_prompt`,
`captures/film-retail/_w79-s2/inn_stay_cd`) issues the `CdlSeekL` `22` hblanks into the one-shot's
frame and the next command `1811532` cycles later, PCSX-Redux's four sector times
(`FIELD_XA_SEEK_SETTLE_VSYNCS`); the one-shot's frame and the one after it cost
`285` and `276` hblanks and run two vsyncs each, and the polls load every frame from the third
(`836..890` hblanks, four vsyncs). The port seeks first the same way (`World::push_field_xa_cue`,
`FIELD_XA_ONESHOT_SEEK_HBLANKS`, `AudioState::field_xa_seek_left`): a frame prices its work before
the seek's completion unloaded and the rest loaded, and the drive word holds through the seek.
It had stretched the inn's one-shot frame to five vsyncs and ended the drive word's hold before
the read's end, so on the `inn_stay` film the score came back five and six vsyncs early; with the
seek in, the attach and the first chord read one and two vsyncs early and the widest music offset
falls from `7` vsyncs to `3`. What is left is the loaded frames' price: the law reads `1019`
hblanks for the inn's `276`-hblank work where the trace's frames cost `851` (`888..890` while
the score's fade runs), its fixed `+ 263` pricing an extra loaded work the inn's light frames
do not carry (`22` hblanks, `62` priced), so with the fade's vblank charge on top the port's first three loaded
frames run five vsyncs where retail's run four, and the music stop lands three vsyncs late.
Grade `disassembly` + `capture`.

A vblank for each vsync the polls add does not replace that `+ 263`. Priced as the work plus
PCSX-Redux's `11.6`-hblank vblank interrupt (`VBLANK_IRQ_CYCLES`) for each vsync past the
work's own span, at `263 / (263 - 169)`, the inn's loaded frames cost `837` and run four vsyncs
(`inn_stay`'s widest music offset `3` to `1`, `noaru_p2_31`'s camera rows off `1173` to `587`),
but Zeto's appearance runs five where retail's run six (`garmel_zeto`'s cue and music offsets
`0` and `3` to `24` and `30` vsyncs). The engine prices Zeto's frames as retail's unloaded
neighbours cost (`388..400` against `380..403` before the line), and retail's loaded frames work
`516` inside their window: four vblanks explain `46` of the `120` between them, and the other
`70` or so, which the inn's frames do not carry, is not traced.

The `120` is interrupt accounting, not work. Profiled pass by pass
([`autorun_field_frame_profile.lua`](../../../scripts/pcsx-redux/autorun_field_frame_profile.lua):
the frame driver `FUN_80016444`'s inclusive cycles against every interrupt that lands inside it), a
loaded frame's own work, interrupts out, is what its passes cost unloaded, and the frame's time is
that work times one ratio: `3.316` over Zeto's appearance (33 frames, own work `390..490` rising as
his model draws, the actor render pass `FUN_8001D140` from `209` to `353`), `3.347` over the inn
(34 frames of `248`) and `3.369` over the flight into `rugi` (24 frames of `576..660`). The CD's
interrupts and the vblanks taken inside them leave the work `79` hblanks a vsync. The field-CD trace's
`516` counted the vblanks as work; no dialogue, typewriter or XA-driven pass grows in the loaded
frames. Priced as the frame's work less the interrupts its unloaded price carries, times
`263 / 79`, `rugi`'s flight holds clip `7` `712` vsyncs and starts the leg at `398`, retail's own
figures, and `inn_stay` reads `1` vsync; but Zeto's line still closes `30` vsyncs early, and `11`
with the priced work taken whole. Retail runs that line's first loaded frames five vsyncs and the
rest six or seven, and its frames straddle the six-vsync rung by a few hblanks, so the line's length
rides on a price error of about `5` per cent. The engine prices by this law
(`FIELD_XA_CD_HBLANKS_PER_VSYNC` `184`, `field_xa_loaded_frame_cost`, `frame_interrupt_in_x100`)
since that error was found (below).

## A loaded frame's span

Timed on Zeto's line
([`autorun_frame_span.lua`](../../../scripts/pcsx-redux/autorun_frame_span.lua), Cross every 8
vsyncs, `1000` vsyncs), a frame spans `floor((offset + cpu) / 263) + 1` vsyncs, the step its floor:
`cpu` from the frame end's `VSync(n)` return to the CPU-done `VSync(1)`, and `offset` the return's
place in its vsync. That holds on 90 of the 92 loaded frames, the other two at the step's floor,
and on every unloaded one. The offset is the vblank's path: `11.6..12.6` hblanks on every unloaded
frame and on 70 loaded ones, where the vblank enters through the exception vector, and `5` on 22
loaded ones, where the dispatcher is already looping on a CD interrupt and takes it there
([the calc's place in the vblank](../audio/pcm-cast-core.md#the-calcs-place-in-the-vblank)). No loaded frame
stands within `7.9` hblanks of a rung. So the span rule is not what Zeto's line misses: priced on
its own work (above), the engine's first loaded frames start within two vsyncs of retail's, but
from the line's second half retail's frames run `1407..1484` hblanks (own work about `425..447`)
where the engine prices `1253..1286` (about `380..390`), six vsyncs against five, and the line
ends `30` vsyncs early. The engine's unloaded price for the frames Zeto stands in, past his rise,
is that much short of retail's, which the law's old `+ 263` covered. On a retail state at vsync `700`
of the line (`captures/film-retail/_w80-s3/garmel_zeto_states`) the actor render pass runs `267.7`
hblanks against the engine's `233`: its eight one-packet arcs cost their rings' columns, which the
packet price left out, and the field cost terms price the frame's models and placed meshes by their
outcomes ([the terms together](../engine/frame-cost-terms.md#the-field-cost-terms-together)). With both, the line's cue
and music land on retail's vsyncs (`garmel_zeto`'s heard offset `2`, its cue `0`).

The rest of those rows were two defects in the record's timing and the frame's price. The
record fades flat `29`'s CLUT cells twice in a row, `CC 1D 61 .. 08 00` at `+0x2EC` and again at `+0x2FD`: the
extended form with a frame count raises `0x400` on its target and hands that context to the
emitter as its owner (`0x801E1B9C..0x801E1C58`), whose teardown clears it
(`FUN_801E4794`, `0x801E4B08..0x801E4B24`), so the second fade waits at the dispatcher's
prologue until the first has run its frames. Retail's record parks there three frames
(`+0x9E` reads `0x2FD` from vsync `167` to `182`); the port ran through it and every later op ran
two frames early, the swap of flats `29` and `30` and the morph arm with them (`World::spawn_held_clut_cell_fx`,
`ClutFadeHolder`). And the frame that arms flat `30`'s morph pays for it on its own draw
([engine](../engine/field-frame-cost.md#the-field-frame-cost-model)). With both, the record's ops land on
retail's vsyncs and the line's `545` vsyncs run on retail's frame grid; camera rows off fall
from `193` to `122` and placements off from `20` to `0`, the other `garmel` defeat film from
`38` to `0`. The line's end is the read's. The stop watch polls until the head passes the
end sector and pauses the drive, and the stop `FUN_8003EE00` clears the drive word
(`0x8003EE2C`): the same trace with that store stamped reads the clear `381.3` vsyncs after
the one-shot, `18` past the clip's `0x16B`, as a battle module's line of that span reads
(`frame_clock::xa_read_tail_vsyncs`, which the field's drive word holds for; `garmel`
`P2[12]`'s `0x216` line keeps its `20`). The clear lands `3.4` vsyncs into the frame that
opens `378` vsyncs after the one-shot, and that frame runs `5` vsyncs where one loaded to its
end runs `6`: the polls load only the frame's first vsyncs and its work past them runs at full
speed (`frame_clock::xa_poll_tail_cost`, from `World::field_xa_polled_cost`). With both the
film's camera rows agree on all `699`.

The appearance's shortfall is the actor draw pass. A per-routine profile of the same line
([`autorun_field_frame_profile.lua`](../../../scripts/pcsx-redux/autorun_field_frame_profile.lua),
Cross every 20 vsyncs as the trace ran) reads `FUN_8001D140`, called once a frame for each
of the five actor lists. Before the line the lists cost `30`, `49`, `0`, `111` and `31`
hblanks; through the line the second costs about `150` and the first empties, about `60`
over the frame's pre-line work, with the decoration pass at its pre-line `108`. (The
profile's interrupt split holds over the line's first `200` vsyncs and not past them; there
the calls are scaled by the decoration pass's own ratio.)

Two models leave the walk under the camera's dolly on both sides. The dolly carries the eye
past the party's two placements (flat `27` and `28`), whose view depth `+0x34` (the
`MVMVA` of the origin at `0x8001AE20`) falls under `0xA1` and then below zero, and the
kind-`1` arm drops them there (`slti v0,v0,0xa1` at `0x8001AE9C`; `+0x52 & 0x20` is clear):
the walk film's actor columns read `64` and `832` on the frame the first goes, `-2793` and
`-3560` from the end of the dolly to the cut. The engine's near reject drops the same two
(`npc_models` `3` to `1`), and so do both play hosts' NPC passes at retail's vantage
(`field_view_window::npc_near_rejected`, the kernel `World::field_npc_near_rejected` shares
with the cost model); the frames agree: rendered at four states through the
crossing in PSX mode and the clean rasteriser, the port shows the same heads leaving at the
same frames (`0.999..1.000` and `0.992..0.997`). The retail pass drops `37` hblanks there
(`retail-exec frame-cost`, `299` to `262`).

What the work model missed is Zeto's clip arm. His actor's `+0x42` is up while he rises out
of the teleport pad, so each of his six objects goes through `FUN_8001C204` and the TMD
renderer `FUN_8002735C` (`0x8001BC34..0x8001BD88`), `90356..121407` cycles a frame, where the
model had priced him through the dispatcher at about a third of that. Priced by its own units
([engine](../engine/derived-frame-cost.md)), the engine's step-`4` frames over the
line cost a median `435` (retail `444`) and run `91` frames at `6.09` vsyncs (retail `90`,
`6.12`). Grade `capture` for the depths and the frames, `disassembly` for the arm.

The legs a record runs on an actor are on the same grid. The walk kernel `FUN_8003774C` spends
the frame step (`lbu s2,0x393` at `0x80037864`) once a game frame against a compass walk's or a
turn's budget, and an actor's tick `FUN_8003BC08` runs it after the script runner
(`0x8003BD34`, then `0x8003BD50`). The placements tick on the list behind the spawned records
(`_DAT_8007C354` after `_DAT_8007C34C`), so a walk or turn a record arms on one takes its first
step in the arming frame, and one that lands clears the actor's `0x400` after that frame's
script slice: the record's next op on the actor runs on the following game frame. The engine
steps every timeline leg - player and NPC compass walks, NPC turns and face-ats, the player's
turn and face-at parks - by `FrameClock::script_frame_delta`, nothing on the vsyncs between game
frames, and holds a landed actor until the next game frame
(`CutsceneTimeline::player_landed_hold` / `npc_landed_hold`). Stepped one unit a vsync instead,
a leg landed up to a frame early and the next op ran between two game frames, and the residue
added up over a chain of legs: `map01`'s credits record (`P2[40]`, five player walks and turns)
put Vahn about a dozen vsyncs ahead of its camera glide. The Door of Light arrival record
(`map01` `P2[9]`, captured at step `2`) runs `295` vsyncs against retail's `294`.

The clip cursors the end-latch spins wait on (`AC <id> 08` / `AD <id> 08`) are on the grid too.
The anim tick `FUN_800204F8` runs once a game frame and multiplies each clip's step by the frame
step before it adds it (`mult a0,v0` at `0x80020660` / `0x80020680`), so the engine advances
every placed-prop, NPC and cross-context cursor `step * DAT_1F800393` on a game frame and not at
all between (`PropAnim::tick_scaled`, `World::tick_actor_anims`), and a timeline's player spin
counts its clip's length down by the frame step.

Two more facts close the spins, both read off a per-vsync capture of `opdeene` `P2[18]`
(`scripts/pcsx-redux/autorun_opdeene_pacing.lua`, which records where the record and the
vignette actor stand in the walk order):

- **The actor ticks after the record.** The record's context is on the first list head
  (`_DAT_8007C34C`), flat 5 on the third (`_DAT_8007C354`), and `FUN_8002519C` walks the heads in
  order, so the clip latch `+0x62 & 0x100` lands after the record's slice and the record sees it
  on the next game frame: every spin ends on a game frame. The engine's record re-tests an NPC
  end latch only on game frames.
- **A new clip takes two steps on the poke's frame.** Flat 5's cursor reads `48`, `24` and
  `224 - 48` (reversed) on the first frame after `A2 05 08`, `A2 05 09` and `A2 05 08`, two
  scaled steps each, and one a frame from there. `World::bind_npc_scene_clip` ticks the new
  cursor once at the frame step ahead of the frame's own tick and writes the control word it
  left (a consumed restart request `0x200`) back over the actor's `+0x62`. Where the second step
  comes from inside the poke (`FUN_80024E08` into `FUN_80020F88`) is not traced.

With both the three spins hold `27` / `57` / `27` vsyncs as in retail (stepped a vsync at a time
they held `30` / `60` / `29`), and the record runs from its second opening wait to its dolly wait
in `1515` vsyncs and to its scene change in `3828`, both retail's counts.

The legs a talk runs on its placements and the player (`InlineDialogue::player_walk` /
`player_turn`, the free-standing face-at, turn and compass-walk legs) and the walk-to-tile legs
(`C7 <id> ..`, `World::tick_field_npc_motions`) keep the same grid. A parked record - a player
walk-to-tile, turn or face-at - resumes on the game frame after the one its leg lands on
(`CutsceneTimeline::park_landed`): the kernel takes the leg's first step in the arming frame
and its landing after that frame's script slice. A talk holds the same way: a placement a talk
arms a leg on sits at the tail of its actor list behind the talk (`town0c` flat 59 in
`rim_elm_queen_bee_battle`, `dolk2`'s face-at targets in `dolk2_market_noa`), so the next op
the talk aims at it waits for the game frame after the landing (`FieldNpcState::landed_ticks`,
`talk_player_landed` for the player's legs).

The disc-gated oracle
[`opening_chain_wall_time`](../../../crates/engine-scene-host/tests/opening_chain_wall_time.rs) pins the
result against a headless capture of retail playing the same zero-input chain, per leg and for
the whole chain.

The residual errors are **one-sided**: a retail leg span (scene-label flip to scene-label flip)
includes the scene's load + mode-transition window before its opening record's first tick, which
the engine does not model - its scene loads are instant. The `map01` leg carries the largest
window (~355 display frames of kingdom-bundle load + mode-2 init before the walk-on trigger's
record starts, measured by aligning the retail camera trace against the P2[38] disasm), so the
engine lands short of the retail label-to-label span by roughly that window. The oracle's
per-leg bands are asymmetric for this reason: running LONG is the regression signal.
