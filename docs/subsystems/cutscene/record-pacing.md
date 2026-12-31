# Cutscene: record pacing on the 60 Hz sub-clock

Part of [cutscenes](../cutscene.md): the sub-clock that paces timeline records.

Every duration in a cutscene record is a count of **display frames** (60 Hz). Two clocks apply it,
and both count through the same factor:

- Op-`0x4A` `WAIT_FRAMES` accumulates `DAT_1F800393` into `ctx[+0x54]` per visit and returns to
  the caller while the sum is below the operand (`overlay_0897_801de840.txt`, case `0x4A`).
- The camera mover accumulates the same `DAT_1F800393` into its progress (`FUN_801DC0BC`).

`DAT_1F800393` is the adaptive frame-skip factor, the number of display frames one logic tick
spans (it reads `2`-`3` through the opening chain). A logic tick that runs once per `dt` display
frames and credits `dt` per visit banks one unit per display frame on average, so an authored
duration holds to within one game frame.

## Wait length

A wait of `N` at step `s` holds its record for `s * (ceil(N / s) - 1)` vsyncs. The op also credits
the frame that *reaches* it, and passes on the first visit whose sum is at or past the operand
(`0x801E09CC..0x801E0A00`: `ctx[+0x54] += DAT_1F800393`, compare, clear on the pass):

| Step | Scene and record | Operand → vsyncs held |
|---|---|---|
| `2` | `opstati` `P2[0]`, `opurud` `P2[9]` | `6` → `4`, `30` → `28`, `32` → `30`, `45` → `44`, `80` → `78`, `90` → `88` |
| `3` | `opdeene` `P2[18]`, `opstati` `P2[0]` | `5` → `3`, `8` → `6`, `10` → `9`, `30` → `27`, `40` → `39`, `45` → `42` |
| `4` | `opurud` `P2[9]` | `5` → `4`, `15` → `12`, `45` → `44`, `50` → `48`, `75` → `72`, `90` → `88`, `430` → `428` |

Every row is read off a per-vsync capture of the zero-input opening chain
(`scripts/pcsx-redux/autorun_opdeene_pacing.lua` from the New Game state): all 59 waits the chain
holds at one step from end to end fit the formula, at every residue of the operand the chain
offers.

The step is the adaptive one and not the floor. `opdeene` runs at `3` because its prescript stager
raises the floor, while `opstati` and `opurud` sit on a floor of `2` and step by `2`, `3` or `4`
as their frames cost. A wait the step changes under still fits the per-visit rule (each visit adds
that frame's step). No field scene steps by `1`: that floor belongs to the name entry, the menus
and the battle.

One engine tick is one vsync. The record contexts are stepped on every one
([`World::step_spawned_record_contexts`](../../../crates/engine-core/src/world/narration.rs)), so
the field VM's frame delta is the game frame's length on the vsyncs that are game frames and zero
between them (`FrameClock::script_frame_delta`, keyed on the actor pool's game-tick clock). The
wait sum then moves exactly as retail's does, and a record that reaches a wait between two game
frames falls onto the frame grid at its first credit. Crediting one unit per vsync instead holds a
wait for `N - 1` ticks, up to two vsyncs too long per wait at step `3`; over the opening record's
waits that is some thirty vsyncs by its last vignette.

The narration roller counts the same display frames, and `World::clock.display_frames` counts
elapsed display frames for consumers that advance in retail-frame time - the camera glide diffs it
rather than counting ticks.

## Frames under a voice clip

A voice line makes a record run longer than its frame counts, because the CD interrupt takes part
of the CPU while a clip plays. The field's CD-XA one-shot `FUN_8003D53C` installs the same stop
watch the battle's clips run
([battle-stage-camera](../battle-stage-camera/frame-cost-cd.md#the-cd-stop-watch)): `FUN_8003D764`
polls the head from the CD interrupt, back to back, until it passes the clip's end sector, so the
frame's work runs in what the polls leave of the CPU and the frame outlasts the step it credits.
On PCSX-Redux the polls take about two thirds of the CPU, and on a console about `.065`, so a
console plays the same beat near its frame count.

### Loaded-frame price

The engine prices a field frame under a clip's read at its work over the polls' share
(`World::field_xa_polled_cost`), behind `WorldToggles::field_frame_span_law`, on the machine
`WorldToggles::field_cd_timing` names.

- Play runs a console's timing (`PLAY_FIELD_CD_TIMING`, `console_poll_cost`), its frames priced on a
  console's CPU ([on a console's clock](../engine/derived-frame-cost.md#on-a-consoles-clock)).
- The harnesses, films and comparison children run PCSX-Redux's, as the recordings do
  (`field_xa_loaded_frame_cost` with the drive word held for the read tail;
  `LEGAIA_FIELD_CD_TIMING=pcsx-redux` in play).

A harness standing the engine on a state saved under a line seats the drive's remaining read from
the stop watch's sectors (`RetailObs::xa_drive_left`).

The field's polls take a share of every vsync, not of the frame's work. Inside the frame's CPU
window every trace gives the same share, `168` to `170` hblanks of CD time a vsync of CPU time, so
the work runs in the `94` hblanks a vsync leaves it.
[`autorun_field_cd_trace.lua`](../../../scripts/pcsx-redux/autorun_field_cd_trace.lua) records
each frame's CD interrupt time (breakpoint core), and
[`field-cd-frames.py`](../../../scripts/ci/field-cd-frames.py) prices the frame's work apart from
it. Counting every CD interrupt up to the next frame's `VSync(n)` return instead takes in the
polls a loaded frame waits out after its CPU-done, and reads the work short. The traces are in the
[case notes](case-notes.md#voiced-frames).

There is no minimum cost for a loaded field frame. The battle's loaded-frame floor
(`XA_STREAM_FRAME_COST`, `1063`) is a battle measurement, and a light field frame under a clip
costs less.

### The line's first frame

The frame that starts the line is a loaded frame too. The one-shot `FUN_8003D53C` runs from the
record's op `0x36` inside the frame and issues its seek and read commands there, and the clip's
polls take the rest of it. The pacer stores that time in its ring, so the next frame already runs
at a longer step.

The engine prices a field frame as it opens, before its scripts, so a line the frame's own scripts
start stretches the frame after the fact and replaces its ring sample
(`World::stretch_frame_for_xa_start`, `FrameStepTelemetry::revise_last`). Priced unloaded, that
frame would stay short and put every loaded frame of the line on another grid than retail's ([case
notes](case-notes.md#zetos-lines)).

<a id="a-one-shot-off-a-parked-head-seeks-first"></a>
### Seek before a one-shot

A one-shot whose head is already parked on the clip's file starts at once (`garmel`'s lines run
`36` with selector `0` first). Any other one-shot seeks before it reads: the starter hands the
sequencer `FUN_8003D764` a `CdlSetloc`, whose completion issues `CdlSeekL` (`li a0,0x15` at
`0x8003D7DC`), and only the seek's completion sends the commands up to `CdlReadS` and the polls.

The port seeks first the same way (`World::push_field_xa_cue`, `FIELD_XA_ONESHOT_SEEK_HBLANKS`,
`AudioState::field_xa_seek_left`): a frame prices its work before the seek's completion unloaded
and the rest loaded, and the drive word holds through the seek. Grade `disassembly` + `capture`.
`retock`'s inn stay shows the sequence ([case notes](case-notes.md#voiced-frames)).

### Interrupt share

The extra time a loaded frame takes is interrupt accounting, not work. Profiled pass by pass
([`autorun_field_frame_profile.lua`](../../../scripts/pcsx-redux/autorun_field_frame_profile.lua):
the frame driver `FUN_80016444`'s inclusive cycles against every interrupt that lands inside it),
a loaded frame's own work, interrupts out, is what its passes cost unloaded, and the frame's time
is `3.316` to `3.369` times that work on the three lines measured. No dialogue, typewriter or
XA-driven pass grows in the loaded frames.

The engine takes the interrupts out of the unloaded price (`frame_interrupt_in_x100`) and prices the
rest by the battle's law (`field_xa_loaded_frame_cost`):

- The stop watch's polls take a fixed share of the time, `.690` on PCSX-Redux's recompiler and
  `.694` on its interpreter ([how the share is
  read](../battle-stage-camera/frame-cost-grounded.md#polls-share-of-the-time)). The work stretches
  by what they leave.
- Each vblank the frame reaches adds its handler unstretched, because the kernel masks the CD while a
  handler runs. One that lands inside a poll runs no pad exchange, and the price is the mean of both
  cases. The first lands about `252` hblanks in, and the others every `263`.

The share comes from battle recordings only. On the field it reads the measured time of `266` loaded
frames within `2.1` hblanks in the mean on each of three lines (Zeto's defeat, `juui1`'s vortex and
`rugi`'s flight in, frames of `1073` to `2672` hblanks), and within `6` to `10` a frame. Grade
`capture`.

<a id="a-loaded-frames-span"></a>
### Span of a loaded frame

A frame spans `floor((offset + cpu) / 263) + 1` vsyncs, with the step as its minimum. `cpu` runs
from the frame end's `VSync(n)` return to the CPU-done `VSync(1)`, and `offset` the return's place
in its vsync. The offset depends on how the vblank enters: `11.6..12.6` hblanks on every unloaded
frame and on 70 loaded ones, where the vblank enters through the exception vector, and `5` on 22
loaded ones, where the dispatcher is already looping on a CD interrupt and takes it there ([the
calc's place in the vblank](../audio/pcm-cast-core.md#the-calcs-place-in-the-vblank)). The rule
was timed on one line
([`autorun_frame_span.lua`](../../../scripts/pcsx-redux/autorun_frame_span.lua), Cross every 8
vsyncs, `1000` vsyncs), and holds on 90 of the 92 loaded frames, the other two at the step's
floor, and on every unloaded one. The figures are in the [case notes](case-notes.md#zetos-lines).

### CLUT fades and the end of a line

Two more rules set a voiced record's timing:

- **Back-to-back CLUT fades wait for each other.** The extended form with a frame count raises
  `0x400` on its target and hands that context to the emitter as its owner
  (`0x801E1B9C..0x801E1C58`), whose teardown clears it (`FUN_801E4794`, `0x801E4B08..0x801E4B24`),
  so the second fade waits at the dispatcher's prologue until the first has run its frames. The
  port does the same (`World::spawn_held_clut_cell_fx`, `ClutFadeHolder`). The frame that arms a
  morph also pays for it on its own draw
  ([engine](../engine/field-frame-cost.md#the-field-frame-cost-model)).
- **The line ends with the read.** The stop watch polls until the head passes the end sector and
  pauses the drive, and the stop `FUN_8003EE00` clears the drive word (`0x8003EE2C`), about `18`
  to `20` vsyncs past the clip's end (`frame_clock::xa_read_tail_vsyncs`, which the field's drive
  word holds for). In the last frame the polls load only the frame's first vsyncs and its work
  past them runs at full speed (`frame_clock::xa_poll_tail_cost`, from
  `World::field_xa_polled_cost`).
- **The start frame.** The polls begin when the record calls `FUN_8003D53C`, so the frame's work
  ahead of the call runs at full speed (`field_frame_units::cycles_before_records`).

Both are measured on the `garmel` lines ([case notes](case-notes.md#zetos-lines)).

## Legs and clips on the frame grid

Walks and turns that a record starts advance once per game frame, by the frame step. The walk
kernel `FUN_8003774C` spends the frame step (`lbu s2,0x393` at `0x80037864`) once a game frame
against a compass walk's or a turn's budget, and an actor's tick `FUN_8003BC08` runs it after the
script runner (`0x8003BD34`, then `0x8003BD50`). The placements tick on the list behind the
spawned records (`_DAT_8007C354` after `_DAT_8007C34C`), so a walk or turn a record arms on one
takes its first step in the arming frame, and one that lands clears the actor's `0x400` after that
frame's script slice: the record's next op on the actor runs on the following game frame.

The engine steps every timeline leg - player and NPC compass walks, NPC turns and face-ats, the
player's turn and face-at parks - by `FrameClock::script_frame_delta`, nothing on the vsyncs
between game frames, and holds a landed actor until the next game frame
(`CutsceneTimeline::player_landed_hold` / `npc_landed_hold`). Stepped one unit a vsync, a leg
would land up to a frame early, and the residue would add up over a chain of legs (`map01`'s
credits record, `P2[40]`, five player walks and turns). The Door of Light arrival record (`map01`
`P2[9]`, captured at step `2`) runs `295` vsyncs against retail's `294`.

The clip cursors the end-latch spins wait on (`AC <id> 08` / `AD <id> 08`) are on the grid too.
The anim tick `FUN_800204F8` runs once a game frame and multiplies each clip's step by the frame
step before it adds it (`mult a0,v0` at `0x80020660` / `0x80020680`), so the engine advances
every placed-prop, NPC and cross-context cursor `step * DAT_1F800393` on a game frame and not at
all between (`PropAnim::tick_scaled`, `World::tick_actor_anims`), and a timeline's player spin
counts its clip's length down by the frame step.

Two more rules fix the length of those spins, both read off a per-vsync capture of `opdeene`
`P2[18]` (`scripts/pcsx-redux/autorun_opdeene_pacing.lua`, which records where the record and the
vignette actor stand in the walk order):

- The actor ticks after the record. The record's context is on the first list head
  (`_DAT_8007C34C`), flat 5 on the third (`_DAT_8007C354`), and `FUN_8002519C` walks the heads in
  order, so the clip latch `+0x62 & 0x100` lands after the record's slice and the record sees it
  on the next game frame: every spin ends on a game frame. The engine's record re-tests an NPC end
  latch only on game frames.
- A new clip takes two steps on the frame that starts it. Flat 5's cursor reads `48`, `24` and
  `224 - 48` (reversed) on the first frame after `A2 05 08`, `A2 05 09` and `A2 05 08`, two scaled
  steps each, and one a frame from there. `World::bind_npc_scene_clip` ticks the new cursor once
  at the frame step ahead of the frame's own tick and writes the control word it left (a consumed
  restart request `0x200`) back over the actor's `+0x62`. The extra step is the op's own:
  the `0x22` arm stores the clip id at `+0x5C` and `-2` at `+0x5E`, then calls the anim tick
  itself (`jal 0x800204F8` at `0x801DEAB4`), ahead of the actor's tick in the same walk.

With both, the three spins hold `27` / `57` / `27` vsyncs as in retail, and the record runs from
its second opening wait to its dolly wait in `1515` vsyncs and to its scene change in `3828`, both
retail's counts.

Talk legs keep the same grid: the legs a talk runs on its placements and the player
(`InlineDialogue::player_walk` / `player_turn`, the free-standing face-at, turn and compass-walk
legs) and the walk-to-tile legs (`C7 <id> ..`, `World::tick_field_npc_motions`) keep the same
grid. A parked record - a player walk-to-tile, turn or face-at - resumes on the game frame after
the one its leg lands on (`CutsceneTimeline::park_landed`): the kernel takes the leg's first step
in the arming frame and its landing after that frame's script slice. A talk holds the same way: a
placement a talk arms a leg on sits at the tail of its actor list behind the talk (`town0c` flat
59 in `rim_elm_queen_bee_battle`, `dolk2`'s face-at targets in `dolk2_market_noa`), so the next op
the talk aims at it waits for the game frame after the landing (`FieldNpcState::landed_ticks`,
`talk_player_landed` for the player's legs).

## Whole-chain check

The disc-gated oracle
[`opening_chain_wall_time`](../../../crates/engine-scene-host/tests/opening_chain_wall_time.rs)
pins the result against a headless capture of retail playing the same zero-input chain, per leg
and for the whole chain.

The errors that remain are in one direction. A retail leg span (scene-label flip to scene-label
flip) includes the scene's load + mode-transition window before its opening record's first tick,
which the engine does not model - its scene loads are instant. The `map01` leg carries the largest
window (~355 display frames of kingdom-bundle load + mode-2 init before the walk-on trigger's
record starts, measured by aligning the retail camera trace against the P2[38] disasm), so the
engine lands short of the retail label-to-label span by roughly that window. The oracle's per-leg
bands are asymmetric for this reason: running LONG is the regression signal.
