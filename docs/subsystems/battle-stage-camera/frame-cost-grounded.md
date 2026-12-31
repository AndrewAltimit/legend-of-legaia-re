# Frame step: the grounded table

Part of [battle stage and camera](../battle-stage-camera.md): an opt-in price table that takes
every term from retail's own routines, what the interrupts add to it, and the films it still
misses. The terms are defined on the [census page](frame-cost-census.md#vocabulary).

<a id="the-grounded-table"></a>
## Grounded table

The grounded table prices a battle frame as a sum of retail's own routines, and no term is fitted
to a film. It is an opt-in (`WorldToggles::battle_grounded_frame_cost`,
`LEGAIA_BATTLE_GROUNDED_FRAME_COST=1`, off by default) and lives in
`legaia_engine_battle_loop::grounded_cost` and applies on PCSX-Redux's timing alone
([timing](#timing-of-the-table)). Each term is a cycle count the retail interpreter reads off the
routine over the `195` film states and states written inside six films ([the paths through a
leaf](../../tooling/retail-frame-cost.md#the-paths-through-a-leaf)), on the path the frame takes
through it, where the [derived table](frame-cost-census.md#the-derived-table) prices a class at
its mean:

| Term | What decides it | Engine count |
|---|---|---|
| A primitive's leaf pass | its leaf and its path: the winding reject, the near reject, off screen or linked, a quad's second half | the census, as it decides the fate |
| The off-screen test `FUN_80044798` | the edge it leaves at and the corner that ends each edge's test | the census, on the integer corners |
| The dispatcher | a call, a group | objects, the meshes' groups |
| A body's or ghost's draw `FUN_80048A08` | its stream's objects, a party seat, each angle of the decoded pose that is not zero | the pose the draw poses |
| Its pose decode `FUN_8004998C` | the objects, and whether the cursor stands on a keyframe | the pose's cursor |
| Its clip morph `FUN_800495C8` / `FUN_80049858` | the entry's lanes, records and vertices | the playing clip's lanes, a monster's or a party member's |
| A shadow's build, an effect node's ring build | the shape and the count | one a body drawn, each ring node (a sprite-arm node's quad is inside the list walk) |
| A streak ribbon `FUN_801E1D98` | a call and a packet it links, its `rand()` words inside | a cast ring's points, a flight's bolts, the clip-tag ribbon, the streak's ribbon arm |
| The ground grid | its walk and a visible cell | the grid's gate and cells |
| The tick pass | the action state's arm, a standing seat, a fallen one, a drawn one, a party seat | the world |
| The frame driver | the action state's arm, a seat, an ordered pair of drawn bodies (the separation pass), the party's walk back | the world |
| The list walks, the draw ticks | a part's node by its path and its morph stage's calls and vertices, a body, a ghost, a damage numeral | the census, the world |
| A part's tick, its seating and its way out | the ops its program runs, its arm, whether it halted | the scenes, as each part runs ([part paths](#a-parts-paths)) |
| The template tick `FUN_8004DA00` | a packet it links | the HUD's surfaces and the readout bar's digits |
| The effect walker | its branches | the pool's walk |
| The interrupts | a level, and a step at each vertical blank the frame reaches (`252`, `514`, then every `263` hblanks) | the price itself |
| A blank's score calc | the notes and events the score keys in that blank | the session's shadow sequencer, fifteen vblanks ahead |
| A changed audio level | the frame that applies it and the next blank's voice writes | the cast band's level, the voices the score owns |
| The GPU DMA's interrupts | the last table's words against the calls that move VRAM rects, behind the driver's own cycles | the census, the party seats |
| A clip's polls | a fixed share of the time from the read's opening to the `Pause` | the clip's window |
| A side-band read's CD interrupts | the pass that issues a slot's read, and each sector that lands in the frame | the stage walk's issue pass |
| The seek-ahead selector's seek | the pass that sends it, behind a read or behind a seek | the selector's arm |
| A clip cue's own commands | the pass that cues a clip the drive has to seek to | the shout's or the summon line's cue |
| A cast's read commands | the pass that leaves for `0x32`, `0x6E` or `0x6F` | the action machine's transition |

A class mean loses a fight on the first two rows. A primitive off the top of the screen leaves the
test after `25` instructions and one off the right edge after `45` to `63`, so two stages that
drop the same count of primitives off screen cost `40` cycles a primitive apart by where the
camera leaves them; a near reject costs twice a winding reject. The clip morph is a term the other
tables do not hold: a morphing body costs `1` to `18` hblanks a frame by its vertex count whatever
the lane's weight (Noa's Chain `10.8`, Caruban `3.3`, Mush Mush `2.9`).

### Comparison with the interpreter

The table was held against the interpreter's own parts of the same frame (the engine pass paired
with the library state's frame on `--retail-steps`, `151` frames of `22` arts and strike films;
hblanks, engine less interpreter):

| Term | Interpreter | Mean | Rms | Median | Widest films |
|---|---:|---:|---:|---:|---|
| The leaves' passes | `321.2` | `-0.34` | `1.25` | `0.50` | Songi's strike `-3.7` |
| The dispatcher | `15.6` | `+0.02` | `0.06` | `0.03` | none past `.1` |
| The draws | `24.7` | `-0.64` | `1.12` | `0.38` | Heaven's Drop `-3.6`, Super Ironhead `-3.4` |
| Their decodes | `11.8` | `+0.03` | `2.00` | `0.04` | Twin Tomb's strike `+1.1` |
| The ring builds | `16.2` | `+0.49` | `1.50` | `0.00` | Flying Knee `+2.6`, Songi's strike `-2.6` |
| The ground grid | `90.1` | `-0.12` | `1.38` | `0.92` | Lava Face's strike `-2.1` |
| The tick pass and the driver | `21.3` | `+0.05` | `1.57` | `0.55` | Super Ironhead `+4.3` |
| The list walks, draw ticks and parts | `11.2` | `-0.99` | `1.57` | `0.42` | Cort's strike `-4.3`, Flying Knee `-3.3` |
| The walker | `11.8` | `-0.32` | `4.37` | `0.14` | Cort's strike `-11.9`, Songi's `-9.1` |
| The template tick | `6.8` | `+0.05` | `0.39` | `0.24` | Worm's strike `+0.9`, Frog's `+0.7` |
| The handler and the pacer | `4.9` | `+0.01` | `0.65` | `0.38` | none past `.5` |
| The frame's work | `535.6` | `-1.77` | `6.96` | `2.53` | Cort's strike `-17.2`, Songi's `-16.0` |

The primitives, the dispatcher, the draws and their decodes are retail's to a fraction of a hblank
at the median, and half the frames' whole work lands within `2.5`. A sprite-arm spark's quad is
priced with the ring builds and timed under the list walk, so those two rows trade (`+2.6` against
`-3.3` on Flying Knee's twelve sparks). Five counts needed a rule of their own:

- **A party member's clip morph.** The lanes are linked at load out of the equipment sections
  ([player battle
  files](../../formats/battle-data-pack.md#clip-morphs-equipment-sections--entry-0x04--0x08)), and
  the census walks them on a party seat as on a monster's.
- **The effect pool's population.** A film's pool has to be seated from the state it starts on,
  children and masters both. A `--physical` film seats the RAM's children and masters where it
  lets go of the drive ([a monster's physical
  attack](../../tooling/cast-sequence-oracle.md#a-monsters-physical-attack)).
- **A part on the morph stage.** A move-VM part whose `+0x10 & 0x1000` gate is up is drawn through
  the model draw's morph stage (`FUN_8001C604` an object, `FUN_8005B038` over each armed lane's
  records), which both hosts run (`World::morphed_part_tmd`) and the list walk priced at a part's
  mean. `World::battle_part_morph_work` counts its calls and vertices and the term prices them at
  the field frames' reading of the routine (`320` a call, `22` a vertex copied, `61` a vertex
  blended).
- **The streak ribbon.** A ribbon is a call of `FUN_801E1D98`, which projects its anchor, draws
  seven `rand()` words with its bottom segment and four with each one above it, and links its
  packets itself. It costs `758` cycles a call and `472` a packet (`grounded_cost::RIBBON_CYCLES`;
  the census counts the calls, `DerivedUnits::ribbon_calls`).
- **The readout bar's digits.** The packet count is a model, not a draw list: a plate a surface
  and a packet a glyph, the bar's plate fitted on late parties whose member draws thirteen or
  fourteen digits of HP and MP. The bar takes `23` packets and `2` a digit.

The ground grid is priced cell by cell. `FUN_801D02C0` pays for every cell by the class its first
pass stores, and a cell in depth range for its lattice's nine transforms whether or not the four
screen tests keep it, so no fixed price fits every stage. `battle_ground_grid::grid_walk` counts
both passes' paths; its cycles are the interpreter's exactly over random cameras (`retail-exec`'s
`the_ground_grid_emits_what_the_port_kernels_say`) and within `.15` of a hblank on the film
frames.

The recordings behind each count, and the frames measured inside films, are in the [case
notes](frame-cost-case-notes.md#grounded-table-against-recordings).

The engine's work is the interpreter's within a hblank or two through a strike, its return and its
Done band. What the ring entry holds over that work is the interrupts, and they are where the
table's error now is.

<a id="what-the-interrupts-carry"></a>
## Interrupt costs

Five costs that come with a frame's interrupts can decide a rung on their own, and the table
prices each where it lands. Only the grounded pricing reads them.

<a id="a-side-band-slots-sectors"></a>
### Sectors of a side-band read

The turn pick's side-band read is two slots of `33` sectors ([the side-band
stage](../battle-action-exit-gates.md#the-side-band-stage-sets-the-bands-length)). On PCSX-Redux a
slot's first sector lands `0.8` vsyncs after its `CdlReadN`, inside the pass that sent it, the
second at `7_229_850` cycles (`12.8` vsyncs) and the rest one every `0.4`, so a slot's stage is half quiet and half a sector every other hundred hblanks. Each
sector's data-ready interrupt runs the response dispatcher `FUN_8005DAB0` into the read poller
`FUN_8003EF14`: `3498` cycles from the exception to the dispatcher's exit on every one of `2311`
such interrupts of two `--cd-trace` recordings, `3771` with its return on the interpreter.

The port prices the read where it lands: `WorldToggles::battle_sideband_sector_cost` (on;
`LEGAIA_BATTLE_SIDEBAND_SECTOR_COST=0` keeps the mean) prices the issue on the pass that sends it
and each sector in the frame it lands in, lengthening the frame as it goes
(`grounded_cost::SideBandSlot`, `World::side_band_slot_in_frame`). The sending pass is the one
behind the pass the stage walk names (`SidebandTurnPasses::read_at`): the walk steps at a pass's
head for the applier that closed the pass before it, and the Hyper Elbow and Side Kick `--cd-trace`
recordings send `CdlSetloc` `28_000` cycles into the second frame that leaves `0x51`. A drive that
takes time to seek keeps the mean. Grade `capture` for the levels, `disassembly` for the walk. The
levels are in the [case notes](frame-cost-case-notes.md#side-band-sectors).

A summon reads a third slot, and a fourth where its base slot byte `ctx[+0x277]` is `0xCB` or above
([side-band token](../cast-module/cast-voice.md#the-side-band-token)). With such a base, the pass
whose applier takes the third slot in (`FUN_801F12D0` stage `6`) sets the transparency bits of a raw palette row, sends two
`LoadImage` calls and copies `0x2188` words of the part pool out of the streaming buffer
(`0x801F1754..0x801F1774`). It costs `146_050` cycles, `68` hblanks, on PCSX-Redux's timing and
`112_610` on a console's (`grounded_cost::RAW_SLOT_COPY_CYCLES`), read by running the routine on the
RAM of four summon states. The applier's other stages cost under a fifth of a hblank. Grade
`disassembly` for the work, `capture` for the cycles.

<a id="a-blanks-score-calc"></a>
### Score calc

The vertical blank's handler runs the score's calc `FUN_80062F98`, and its cost varies with the
music: over `166` blanks of Frog's strike the interpreter's handler runs `6` hblanks on `123`, and
`12` to `24` on twelve. A burst that lands on a blank inside a frame's time costs that frame ten
to twenty hblanks, and one that carries a frame to its next blank costs it that blank's handler
too.

The table charges each blank a frame reaches its own calc
(`grounded_cost::with_scored_interrupts`, `WorldToggles::battle_score_blank_cost`, on;
`LEGAIA_BATTLE_SCORE_BLANK_COST=0` keeps the mean): the notes it keys, the voices the blank before
keyed and the other events it decodes, at the field model's prices ([a frame's
interrupts](../engine/frame-cost-terms.md#a-frames-interrupts),
`field_frame_units::score_vblank_cycles`), in place of the `0.9` hblanks of calc the handler's
mean holds. A blank with no count keeps the mean. A pass is priced as it opens, ahead of the blanks its time will span, so the session's
shadow sequencer runs fifteen vblanks ahead of the world and hands the calcs over
(`ScoreShadow::blank_cycles`, `World::note_score_blank_cycles`); what a step of it returns is
unchanged.

A frame takes a burst or not by its own phase against the score, so a film whose passes stand a
vsync off retail's puts the burst on another frame. Seven recordings' lone bursts land on retail's
own frames ([case notes](frame-cost-case-notes.md#score-bursts)). Grade `capture` + `disassembly`.

<a id="the-opening-blanks-calc"></a>
### The opening blank's calc

A frame's window does not start at its opening blank. The pacer waits in `FUN_8005FB84`, which
stores the horizontal count the window is measured from on its way out
(`0x8005FCA4..0x8005FCB0`), after that blank's handler has run. A burst the handler keys there is
no part of the frame's own time, but it holds the frame's start back, so the blanks behind it land
that much earlier in the window and a frame a few hblanks short of one reaches it.

The table brings a frame's blanks forward by the opening blank's calc over a quiet one
(`GroundedWorld::open_score`, `WorldToggles::battle_score_opening_blank`, on;
`LEGAIA_BATTLE_SCORE_OPENING_BLANK=0` leaves them in place). Over the arts films it moves one, Tough
Love, from `.9598` to `1.0000`. Grade `disassembly` + `capture`.

<a id="the-seek-ahead-selectors-seek"></a>
### Seek of the seek-ahead selector

The battle seek-ahead selector (`FUN_8004DA00`) sends its seek on the first frame the drive stands
idle: `CdlSetloc`, `CdlSetloc`, `CdlSeekL` through `FUN_8003EAE4`, each `CdControl` waiting out
its acknowledge interrupt in `CdSync`. The commands cost about `16_900` cycles behind a clip or a
data read and about `9_500` behind another seek.

`WorldToggles::battle_selector_seek_cost` (on; `LEGAIA_BATTLE_SELECTOR_SEEK_COST=0`) charges the
commands to the first pass no poll loads (`World::charge_selector_seek_ahead`,
`grounded_cost::SELECTOR_SEEK_CYCLES`): retail runs the selector once inside each frame's window,
and the port's own arm, stepped a vsync at a time, falls behind that pass's push. Grade `capture`.
The recordings are in the [case notes](frame-cost-case-notes.md#selector-seek).

### Commands of a clip's cue

A clip the drive has to seek to costs its cue's pass the same three commands. The clip player
`FUN_8003D53C` sends `CdlSetloc` and waits out its acknowledge in `CdSync`; the interrupt's callback
sends the second `CdlSetloc` and the `CdlSeekL`. On a `--cd-trace` recording of Pyro Pummel the
three run `13_932` cycles from the first command to the last acknowledge's return, `6.5` hblanks
(`grounded_cost::CLIP_SEEK_ISSUE_CYCLES`). The interpreter, which runs no drive, reads that pass at
`664.3` hblanks of work and the table at `664.6`. Over the arts films, `40` passes that cue such a
clip stand `6.5` hblanks over their film's level at the median, and `18` that open a polled stretch
without one stand level with it. Grade `capture`.

### Seek ahead of a summon's line

A summon module parks the drive on its line's file with a `CdlSetloc` of its own, on the pass its
seek arm runs. PCSX-Redux answers a `CdlSeekL` to another sector after `1_811_520` cycles and one
to the parked sector after `6_175`, and the next command waits until the answer is in. On the
summons with a side-band read (`0x9A` to `0x9D`, `0x9F` and `0xA0`) the selector has sent its seek
one or two passes before, so the module's command waits it out inside the pass: `592` to `594`
hblanks one vsync behind it, `337` to `339` two vsyncs behind. That entry holds the step for sixteen
passes.

The port runs both seeks on one clock (`battle_cd_drive::PcsxSeek`,
`WorldToggles::battle_pcsx_cast_drive`, on; `LEGAIA_BATTLE_PCSX_CAST_DRIVE=0`). A line whose file is
parked already sends its `CdlReadS` on the cue's own pass
(`grounded_cost::summon_line_read_hblanks`). Grade `capture` (`--cd-trace` recordings of the
summons).

Gimard's module (PROT `0903`) sends no second seek. Its arm 2 sends its own only while the
selector's latch `0x8007BDB0` reads `-1` (`0x801F6CD4..0x801F6CDC`) and leaves once the latch holds
clip `7`, so a selector that has already sought the file leaves it nothing to do
(`World::module_seek_stands_down`). The other summon modules test the side-band stage alone. This
holds on every timing. Grade `disassembly`, with a `--cd-trace` recording of the Gaza fight that
shows one seek.

### Commands of a cast's read

A cast queues its module's read on the pass that leaves for `0x32` (a summon) or `0x6E` (an enemy's
cast): `CdlSetloc`, `CdlSetmode` and `CdlReadN`, the three commands of a side-band slot
(`grounded_cost::SIDE_BAND_ISSUE_CYCLES`). The last pass of `0x6E` seeks the voice file with the
read landed (`FUN_8003EAE4`), the selector's three behind a read. `--cd-trace` recordings of
Rogue's Flame and of Gimard's summon send them on those passes, and
`World::arm_capture_read_wait` charges them there, with the grounded table on alone. Grade `capture`.

### Audio level changes

Several arms move the live audio level `_DAT_8007B910` a step at a time: the ducks at a cast's
start, the ramp back in state `0x51`, and Juggernaut's fade. The frame-begin pass `FUN_8001698C`
compares it with the level it last applied (`0x80016A1C..0x80016A34`) and hands a change to
`FUN_8002614C`, which sets the volume of every loaded sequence and marks each voice the score owns.
On the interpreter a frame behind a change costs `1867 + 568 * n` cycles over a quiet one, with `n`
voices owned; `45` states with `14`, `20` and `21` voices agree within `24` cycles. The first
vertical blank behind it writes the marked voices, `829` cycles each.

The setter compares the halved level, so an arm that moves the level by one a pass at step `1` pays
every second pass, and retail's entries in state `0x35` alternate by `6` to `8` hblanks. The port
charges both costs on PCSX-Redux's timing (`WorldToggles::battle_level_change_cost`, on;
`LEGAIA_BATTLE_LEVEL_CHANGE_COST=0`; `World::note_level_change`), with the voices the session's
shadow sequencer has seen the score key. Grade `disassembly` for the compare, `capture` for the
cycles.

<a id="a-shouts-window-counts-sectors"></a>
### End of a shout's window

A shout's polls end on a whole number of sectors. The clip player sets a shout's end
`span * 150 / 60` whole sectors past its first (`0x8003D698..0x8003D6D8`), and the stop watch
`FUN_8003D764` sends the `Pause` once the head passes it. The division truncates, so a clip of an
odd span ends half a sector, a fifth of a vsync, sooner than its span reads. The table ends a
shout's polls on the sector count (`frame_clock::arts_shout_sector_window_hblanks`); the fitted
line keeps the span's (`arts_shout_window_hblanks`). Grade `disassembly` for the count, `capture`
for the line.

The recordings behind the count are in the [case
notes](frame-cost-case-notes.md#shout-windows-in-sectors).

<a id="a-shouts-polled-passes-keep-the-fitted-work"></a>
<a id="the-polls-share-on-the-grounded-work"></a>
### Polls' share of the time

A clip's stop watch answers every `CdlGetlocL` and `CdlGetStat` with the next from the interrupt
path, so its polls take a fixed share of the time and not of the frame. The table stretches the
frame's own cycles by that share (`grounded_cost::polled_hblanks`, `CLIP_POLL_SHARE_MILLI`), from
where the clip's read opens to where its `Pause` lands. It needs no ratio over a frame's work.

Interrupt handlers are not stretched. The kernel runs a handler with the other interrupts masked, so
the CD's answer waits until it returns and no poll takes time from it. A handler does cost less while
the polls run, because it no longer has an exception to itself:

- **DMA interrupts.** Each is served inside a poll's exception and leaves off the entry and return of
  its own, `1838` and `273` cycles (`EXCEPTION_CYCLES`). Of `1312809` exceptions in the polled frames
  of twenty-four recordings, none holds an interrupt without a poll. The frame's DMA interrupts all
  land in its first `32` hblanks, so a shout's read that opens later pays for them whole.
- **Vertical blanks.** A blank lands `252` hblanks in, at `514`, then every `263`, and adds its handler
  with [the score's calc](#score-calc) of that blank. One that lands inside a poll's handler is served
  by libetc's dispatcher before the poll returns. It takes no exception, and it is acknowledged before
  the kernel looks at the pad driver's verifier again, so it runs no pad exchange either: `4.4` hblanks
  on a quiet tick against `10.8`. The table takes the mean of the two cases by the polls' share
  (`polled_blank_saving`), because the phase of the polls against the blanks is not known.

A full party's frame under a clip reaches ten or eleven blanks. A frame that ends ahead of its first
blank pays for none.

The share depends on the PCSX-Redux core that made the recording. A film that needs a breakpoint runs
on the interpreter: the party arts, the strikes, the party's strings and every `--cd-trace`. The
others run on the recompiler: the Seru casts, the summons, the items and most enemy casts.

| Core | Share | Read from |
|---|---:|---|
| Interpreter | `.694` | one poll's cycles, and `19677` frames of ninety recordings polled from end to end (`.6939`) |
| Recompiler | `.690` | the vsyncs that `55546` polled frames of `282` films span |

- **Interpreter.** An answer is dispatched `4460` cycles behind its command, `1838` of them the
  exception's entry. The callback sends the next command `756` or `956` cycles in and returns after
  `1480` or `1680`. A poll therefore comes round every `5320` cycles on average and holds `3692` of
  them. The recordings' own means run from `.6927` to `.6947`, for any clip and any arm.
- **Recompiler.** It takes no breakpoint, so the share is read from the vsyncs each frame spans. `.690`
  puts as many frames a vsync long as short. The kinds of film agree within `.002`. The field's loaded
  frames, whose own work is known, read the same: `324` and `344` hblanks of work last `1073..1077`
  and `1142..1145` on the recordings, and `1075` and `1139` in the port.
  The seven enemy casts recorded on the interpreter give the interpreter's share, so the core decides it
  and not the action. Which of the recompiler's own rules makes its polls cheaper is not traced.

The difference is worth `14` hblanks on a four-vsync frame, enough to move a pass over a vsync's edge.
Fury Boost's frames in state `0x40` last five vsyncs on a trace and four on its film. The trace of
`teien_berserker_pre_stone_circle__B9` stands `13.8` vsyncs from its film on average, and a second
recording on the recompiler stands `1.2` from it. A trace of a recompiler film gives a frame's parts
and not the film's pace.

The port takes the interpreter's share unless the replay names the other core
(`grounded_cost::clip_poll_share_milli`, `LEGAIA_SEAT_RECOMPILER`), which `cast-sequence.py` reads
from the recording's own log.

The game keeps each frame's unclamped length in `gp+0x3A8`, on both cores. `cast-sequence.py
--gpu-cost` writes it to the `cpu` column of `gpu.csv`. Over `5760` passes of seven Seru casts on the
recompiler, half of the port's lengths are within `1%` of the recording's and three quarters within
`2%`. Retail does not repeat itself exactly either. Two more recordings of Seru cast `0x8B` differ
from its film by `1.9` vsyncs on average, and two of `0x9D` by `1.2`.

What is left is mostly the blanks' own spread. `53.05` pairs of polls fit in a vsync, so successive
blanks land at nearly the same place in a poll and the two cases come in long runs. Over `2017` polled
blanks of two recordings `39` in a hundred ran the pad exchange, where the share alone gives `31`. A
polled frame whose length stands within some `16` hblanks of a vsync's edge can therefore run a vsync
longer or shorter than the table says. Grade `capture`.

The last arm of Gimard's cast in Gaza's second fight stands on such an edge. Its frames measure `2091`
to `2134` hblanks and last eight or nine vsyncs, and the edge is at `2104`. The port prices them about
`20` lower, because its work stands `3` to `4` hblanks under the interpreter's on `620` and the polls
multiply that by `3.3`.

A shout's read opens behind its commit's `"ME"` decode: the `CdlSetloc` goes out `17`, `20` or `27`
hblanks into the pass by the party seat, plus the decode, and the clip's load opens `7` hblanks
behind it on the parked bank and `849` behind it on any other file
(`grounded_cost::shout_read_hblanks`). Grade `capture`.

<a id="the-table-is-pcsx-reduxs-timings"></a>
### Timing of the table

Every term is read off PCSX-Redux recordings and the interpreter on PCSX-Redux's clock, so the
toggle prices that timing alone (`World::battle_grounded_in_force`). A console's and Mednafen's
timing, which a player's session and the audio comparison run on, price a census frame as they do
without it, the fitted price rescaled onto the console clock, and take the table's console twin on
its own opt-in (`WorldToggles::battle_console_twin_cost`).

<a id="a-battle-ends-reads-and-its-results-frame"></a>
### Passes of a battle's end

Behind the end signal (`0x8007BD71` not `0xFF`) a pass runs less code. The frame driver skips the
action machine `FUN_801E295C` and the separation driver `FUN_80051078` (`0x80047048`,
`0x80047050`), and the draw tick `FUN_800480D8` skips the effect walker
(`0x80048114..0x80048128`). The table prices those passes with no walker and with fixed parts of
their own (`grounded_cost::EndFrame`, `end_fixed_cycles`), medians over `33` interpreter states of
seven films. The HUD keeps the plaques linked and adds the end's own windows
([HUD packets](frame-cost-hud.md#the-hud-a-frame-shows)). Grade `disassembly` for the branches,
`capture` (runner) for the cycles.

Two of the battle end's passes carry work no census count reads, and the table takes both from
where the fitted leaves already price them. A pass that starts one of the end's data reads (the
stream request, the voice clip, the reward bank, the teardown staging's six) sends `CdlSetloc`,
`CdlSetmode`, `CdlReadN`, the three commands a side-band slot's issue is, and pays the issue's
cycles (`grounded_cost::SIDE_BAND_ISSUE_CYCLES`); the passes behind it pay for the sectors that land
in them ([their schedule](frame-cost-fight-offset.md#cd-reads-at-the-end-of-a-battle)). The results sequencer's heavy
passes (`World::stage_victory_sequencer_work`: the voice banks' install, the reward commit) add their own
work to the pass in flight. Grade `capture`. The end films are in the [case
notes](frame-cost-case-notes.md#battle-end-films).

### Passes of a summon's opening and tail

States `0x33` and `0x34` ahead of a summon's arms and `0x37` and `0x38` behind them are priced by
their own frames on PCSX-Redux's timing, with either table (`World::band_on_own_frames`). The arm
table's rows for them were measured in one fight. In another fight those rows leave the ring a rung
out for sixteen passes: Gaza's second fight steps `2` where retail steps `3`. Over the Seru films
the frames' own work sits within `25` hblanks of retail's entry on every pass of `0x33` and `0x34`,
where the measured rows do on `.48` and `.19`. Grade `capture`.

## Effect of a single pass

One pass priced across a rung changes sixteen frames, because the frame step is the ring's worst
of sixteen entries, and retail's own frames stand on the rungs. The films that fall with the table
on therefore fall on single passes and not on a level
([examples](frame-cost-case-notes.md#frames-on-a-rung)).

Terms the recordings show and the table does not hold:

- **An acting seat's own tick.** A seat that commits or lands a hit ticks for two to three
  hblanks more than a standing one, and its animator's moves come that much later: the DMA count
  holds on `.70` of the passes the interpreter runs where the exact call times hold `.93`.
- **The results streamer's frames.** Through a battle end's results hold the streamer
  `FUN_801F6B24` starts a `16`-sector read every `24` vsyncs. The frame that starts one is `22`
  to `32` hblanks over its neighbours on the ropeway's recording and `8` to `13` on Gaza's, of
  which the three commands are `9.5`; the rest is the streamer's own work on what it read,
  which differs by scene. On the ropeway those frames (`526..533`) hold the ring on step `3`
  through the hold, the table prices them `510`, a hblank under `0x1FF`, and the hold runs
  `257` vsyncs for retail's `255`.

<a id="the-table-renderers-fan"></a>
## Fan of the table renderer

A body under the floor clip, and a part whose `+0x42` is raised, draw through `FUN_8002735C`. Its fan
`FUN_80027C6C` runs `AVSZ3` over each triangle it emits and leaves ahead of the packet's link where
the depth is at or under the near floor `0x10` or at `0x4000` and up (`0x80027E50`, `0x80027E58`).
Such a triangle costs `79` cycles less (`derived_cost::TABLE_FAN_UNLINKED_CYCLES`). On the
interpreter a triangle's fan reads `270` or `191` cycles and a quad's `504`, `425` or `346`. On a
state of summon `0x9E`, `815` of the `1414` triangles a frame emits stand outside the window, `30`
hblanks in all. Grade
`disassembly` for the test, `capture` (runner) for the cycles.

<a id="a-parts-paths"></a>
## Paths of a part

A move-VM part is priced by what it runs (`legaia_engine_effects::part_cost`), in place of a mean
a tick, a mean a node and a mean a spawn:

- **Its tick `FUN_80021DF4`.** The arm it takes (waiting, in the move VM, halting), its channel
  block and morph envelope, and each op its program runs (`op_cycles`). `SummonScene::work` adds
  them up as the parts run.
- **Its seating.** `1704` cycles outside the part's own first ops, and about `3500` more in an
  actor's tick whose effect script asked for the part.
- **Its node in the list walk `FUN_8001ADA4`.** The branches on kind, scale, spin and billboard
  bits (`NodePath`), which the census reads off the drawn frame.
- **Its way out.** A halted part walks two more frames hidden (`61` cycles a node) and is unlinked
  on the next.

A node whose origin stands nearer than view depth `0xA0`, with a scale and without the exempt bit
`+0x52 & 0x20`, leaves the walk behind its transform (`0x8001B1A8..0x8001B1DC`), ahead of the
on-screen probe, the build and the draw. Only a node with `+0x10 & 0x80` is transformed. Any other,
such as a part locked to the camera, stands at depth `0x7D0` and is never near. It costs `233` cycles against `1069` or more for a drawn
sprite (`part_cost::NODE_NEAR_CYCLES`).

Two more counts come with them: each damage numeral on screen costs `1430` cycles in
`FUN_801DF6B8`, and the acting member's step onto the edge of its reach costs one commit and a
range poll for each try (`REACH_SNAP_CYCLES`).

A pass is charged the work done since the pass before it. Where no census counted a frame (a held
step, or a fight run ahead of its host's draw), the count still closes on the pass, so none of
that work lands on the next priced one. Every figure is the interpreter's (`retail-exec battle-cost
--mode nodes`, `258` states of forty frames). Grade `disassembly` for the branches, `capture`
(runner) for the cycles.

A part whose mesh morphs is counted at its morphed corners, the ones it is drawn at
(`LinkMesh::at_corners_of`).

## Frames with every body hidden

The effect walker `FUN_801E0080`, the cast effects' census `FUN_801E09F8`, the numeral renderer
`FUN_801DF6B8` and `FUN_801E2524` are called from inside `FUN_800480D8`, the draw tick of
a battle body's node, by the first one of the frame (`0x80048100..0x800481B0`, `ctx[+0x272]`).
Whether they run depends on how the bodies are hidden:

| Bodies | What runs | Port |
|---|---|---|
| Hidden by `+0x10 & 8`, or dropped at the near plane | nothing: the dispatcher `FUN_8001ADA4` never calls the draw tick, and the frame is `5` hblanks shorter | no body, no ghost |
| Faded to a zero colour word | the walker and the rest, then the tick leaves on its colour test (`0x800481C0..0x800481CC`): `167` cycles a party seat or the creature, `181` a monster seat | `GroundedCounts::dark_ticks` |

A monster seat whose node colour `+0x74` is zero also leaves its animation tick `FUN_80047430` at
the head (`0x800474D4..0x800474E0`), alive or not. A party seat never does. Only a draw tick writes
that word (`FUN_8004A908` from `FUN_800480D8`), so it is the colour the body was last dispatched
with, not the state of its hide. In Swordie's states (`summon-frame-states/s88`) the dispatcher drops
the hidden monster, its node still reads `0x7F7F7F` and its tick runs in full; in Nova's (`s8B`)
the word is zero and the tick leaves. The port latches the word per body as
`BattleState::dark_nodes`.

A cast's creature sits in seat `7` and ticks by the monsters' rule, since the head exempts only seats
under `3` (`0x80047484`). It is in the tick pass and not in the separation driver, whose loop stops at
seat `6` (`0x800510F0`): `3300` cycles a frame, `3790` drawn (`GroundedWorld::creature`). In arm `6` of
Gimard's cast the pass costs `27215` cycles with three party seats and the creature ticking.

The rule holds inside the casts that hide every monster. RAM states of four films were read on the
interpreter: Jou against three monsters twice, Drake against two, and Neo Windhash. A monster's colour (the
word's top byte aside) is zero on the passes where the port drops its tick and lit on the passes where it keeps it. Three dark
monsters take the pass from `37594` cycles to `25706`.

A fallen party seat ticks in full as well. The head tests the seat before the colour (`0x80047484`)
and never reads the hit points: in Jou's states two party seats stand at zero hit points on dark nodes
and cost `7384` and `7327` cycles each, like the standing one (`7247`). Under a clip's polls the two
come to some `10` to `15` hblanks a frame. With them counted, arms `9`, `10` and `11` of Jou against
three monsters stand `4.0`, `1.4` and `8.7` hblanks under an unclamped recording on the interpreter.
Arms `12` and `14` stand `20` and `14` under, which is open. In arm `14` part of it is the template
tick: `17.1` hblanks against the port's `12.5`. Grade `disassembly` for the gate, `capture` for the
colours.

Gaza's second fight turns on this. Spell `0x81` fades every body, and the frame at vsync `823`
costs `241` hblanks, the last that reaches the step threshold. Without the walker the port priced
`240` and left step `2` a pass early. Grade `disassembly`, with states of summon `0x87` and of that
fight on the interpreter.

## Battle routines the census does not see

Some routines cost a frame time and link nothing the census reads, or link a screen layer it does
not count. Each adds its own cycles to the pass (`BattleState::uncounted_cycles`).

| Routine | Cycles on PCSX-Redux | On a console |
|---|---|---|
| VRAM strip rotation of a mode-`4` part, an axis | `4617` and three DMA interrupts | `5747` |
| Cross Beam's packets | `1258` a beam and `869` a segment | `.832` of them |

- **Strip rotation.** A part in sub-mode `4` turns a strip of VRAM each pass
  (`FUN_80021DF4`, `0x80022CB8..0x80022EE0`): a `StoreImage`, a `MoveImage` and a `LoadImage` an
  axis. The two image transfers and the ordering-table one that follows them raise DMA interrupts
  of their own. Juggernaut and summon `0x9E` run it on almost every pass, `5.7` hblanks each time.
- **Cross Beam.** Arm 3 of PROT 0948 builds the two beams in `FUN_801F726C`, up to `774` packets
  and `105` hblanks a pass (`cast_beam::cross_beam_cycles`). Twenty-one calls on the interpreter
  stand within `1.2%` of the line.

Grade `disassembly` for the routines, `capture` (runner) for the cycles.

## Film scores

On retail's own trajectory the grounded table cuts the per-fight offset by a third to a half. On the
port's own pace no set of films drifts more with it than with the default price: over all `823`
films the mean drift is `1.049` vsyncs against `1.159`, and `362` films keep time throughout against
`339` ([pace on the film sets](frame-cost-case-notes.md#pace-on-the-film-sets)).

It stays opt-in for two reasons. `21` films drift more with it. The battle-end gate also reads [rows under its
baseline](frame-cost-case-notes.md#battle-end-films). The image scores are in the [case
notes](frame-cost-case-notes.md#grounded-table-on-the-film-sets). Frog's strike, whose frames stand
on the second blank, has a [note of its own](frame-cost-case-notes.md#frogs-strike).

<a id="the-three-strikes-against-the-runner"></a>
## Corrections from three strikes

Three strikes that score lower with the table (King Frog, Neo Grude and Frog) were set term by
term against the retail runner's parts. They gave the next three corrections. The measurements are
in the [case notes](frame-cost-case-notes.md#three-strikes-against-the-runner).

### Walker read on the drawn frame

The census is taken behind a pass, so the price a pass pushes holds the last drawn frame's
primitives, poses and parts, and the walker's branches were read at the push, a frame ahead of
them; a spark burst caught up in the tail (`Pool::catch_up_master`) also counted its sweeps beside
the frame's own, six where retail's `FUN_801E0080` sweeps `frame_skip` times once.
`WorldToggles::battle_walker_census_frame` (`LEGAIA_BATTLE_WALKER_CENSUS_FRAME`) reads the walk
off the census's frame at that frame's step. On the fitted leaves the toggle is off, because it
gains nothing there; the grounded pricing always reads the census's frame.

### GPU DMA interrupts

The level of the interrupts differs from fight to fight because of the GPU's DMA. The frame end
hands the GPU the table as the window opens, and PCSX-Redux's transfer takes a cycle a word. Each
party seat's facial animator (`FUN_8004C7B4`) then moves two VRAM rects through libgpu's queue
(`FUN_8005A120`), which holds a command behind a transfer in flight, for that transfer's one
interrupt to drain, and runs it at once on an idle channel, where its own transfer raises an
interrupt. A long table outlasts every seat's moves (Songi), a short one ends ahead of them all
(Aluru), and a lone member has one seat's moves to queue.

The table runs that timeline (`grounded_cost::dma_irq_cycles`): the transfer opens `6335` cycles
into the window, the first seat ticks behind the frame driver's own cycles, the seats follow each
other `6560` apart and each calls its moves `4131` and `5253` into its tick. Every interrupt is
exact over `1928` passes of `battle-cost --mode dma`: `2550` cycles for a transfer with nothing
queued, `3085` and `267` a move for one that drains a queue.

Over the table's work, the blanks' handlers (`24_800` cycles each on a sound tick that runs no
event) and the DMA's interrupts, the recordings' entries hold `3.6` hblanks at the median of `1528`
passes, the same with one blank inside as with two and with one member as with three
(`FRAME_IRQ_CYCLES`). Grade `disassembly` for the queue, `capture` (runner and recordings) for the
levels.

### The separation pass's pairs

The frame driver `FUN_80046A20` ends in the separation driver `FUN_80051078`, which calls
`FUN_80050BB8` for every ordered pair of the seven table seats whose colour word is not zero, `236`
cycles a pair. Two bodies cost it `472` cycles and six `7080`, so a price a seat stood half a hblank
over a short fight and `.7` under a full one. A seat that is down and undrawn ticks for `110` cycles
where a standing one takes `3300`, and `490` more while it draws. Grade `disassembly` for the loop,
`capture` (runner) for the cycles.

### A part's last tick

A part that dies in its own tick takes the tick and leaves the list walk. The table ticks the parts
the frame opened on and walks the ones it ends on (`GroundedWorld::ticked`, `parts`), so the frame
on which a burst's twelve sparks go out no longer stands `6` hblanks low.

### Spawn order of a spark burst

`WorldToggles::battle_burst_spawn_order` (on; `LEGAIA_BATTLE_BURST_SPAWN_ORDER=0` turns it off)
seats a hit's spark burst where the anim tick does, trigger and burst ahead of the one walk that
sweeps it, so the burst's draws come ahead of the walker's for the older masters. A pass that does
both draws as many words either way; what moves is who takes them. The fitted leaves count the
burst's sweeps as they did behind the walk, so no frame step and no later word moves.

Port: `grounded_cost::frame_terms`, from the census's `PrimTally::path_cycles` and
`GroundedCounts` (`battle_link_census`) and the world's `GroundedWorld`. The film recorder
writes the price, its terms and its counts beside the other pricings whichever one the
push takes (`meta.csv` `p_grounded` / `g_terms` / `g_world`, `units.csv` `g_census`).
