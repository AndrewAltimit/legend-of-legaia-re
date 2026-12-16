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
| A shadow's build, an effect node's ring build | the shape and the count | one a body drawn, each kind-4 node |
| A streak ribbon `FUN_801E1D98` | a call and a packet it links, its `rand()` words inside | a cast ring's points, a flight's bolts, the clip-tag ribbon, the streak's ribbon arm |
| The ground grid | its walk and a visible cell | the grid's gate and cells |
| The tick pass, the frame driver | the action state's arm, an actor, a party seat | the world |
| The list walks, the draw ticks, the part ticks | a part's node and its morph stage's calls and vertices, a body, a ghost, a part spawned | the world |
| The template tick `FUN_8004DA00` | a packet it links | the HUD's surfaces and the readout bar's digits |
| The effect walker | its branches | the pool's walk |
| The interrupts | a level, and a step at each vertical blank the frame reaches (`252`, `514`, then every `263` hblanks) | the price itself |
| A blank's score calc | the notes and events the score keys in that blank | the session's shadow sequencer, three vblanks ahead |
| The GPU DMA's interrupts | the last table's words against the calls that move VRAM rects | the census, the party seats |
| A side-band read's CD interrupts | the pass that issues a slot's read, and each sector that lands in the frame | the stage walk's issue pass |
| The seek-ahead selector's seek | the pass that sends it, behind a read or behind a seek | the selector's arm |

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

Four costs that come with a frame's interrupts can decide a rung on their own, and the table
prices each where it lands. Only the grounded pricing reads them.

<a id="a-side-band-slots-sectors"></a>
### Sectors of a side-band read

The turn pick's side-band read is two slots of `33` sectors ([the side-band
stage](../battle-action-exit-gates.md#the-side-band-stage-sets-the-bands-length)). On PCSX-Redux a
slot's first sector lands `7_229_850` cycles after its `CdlReadN`, `12.8` vsyncs, and the rest one
every `0.4`, so a slot's stage is half quiet and half a sector every other hundred hblanks. Each
sector's data-ready interrupt runs the response dispatcher `FUN_8005DAB0` into the read poller
`FUN_8003EF14`: `3498` cycles from the exception to the dispatcher's exit on every one of `2311`
such interrupts of two `--cd-trace` recordings, `3771` with its return on the interpreter.

The port prices the read where it lands: `WorldToggles::battle_sideband_sector_cost` (on;
`LEGAIA_BATTLE_SIDEBAND_SECTOR_COST=0` keeps the mean) prices the issue on its own pass and each
sector in the frame it lands in, lengthening the frame as it goes, off the pass the stage walk
issued the read on (`grounded_cost::SideBandSlot`, `World::side_band_slot_in_frame`). A drive that
takes time to seek keeps the mean. Grade `capture` for the levels, `disassembly` for the walk. The
levels are in the [case notes](frame-cost-case-notes.md#side-band-sectors).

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
mean holds. A pass is priced as it opens, ahead of the blanks its time will span, so the session's
shadow sequencer runs three vblanks ahead of the world and hands the calcs over
(`ScoreShadow::blank_cycles`, `World::note_score_blank_cycles`); what a step of it returns is
unchanged.

A frame takes a burst or not by its own phase against the score, so a film whose passes stand a
vsync off retail's puts the burst on another frame. Seven recordings' lone bursts land on retail's
own frames ([case notes](frame-cost-case-notes.md#score-bursts)). Grade `capture` + `disassembly`.

<a id="the-seek-ahead-selectors-seek"></a>
### Seek of the seek-ahead selector

The battle seek-ahead selector (`FUN_8004DA00`) sends its seek on the first frame the drive stands
idle: `CdlSetloc`, `CdlSetloc`, `CdlSeekL` through `FUN_8003EAE4`, each `CdControl` waiting out
its acknowledge interrupt in `CdSync`. The commands cost about `16_900` cycles behind a clip or a
data read and about `9_500` behind another seek.

`WorldToggles::battle_selector_seek_cost` (on; `LEGAIA_BATTLE_SELECTOR_SEEK_COST=0`) charges the
commands to the pass the selector arms on (`grounded_cost::SELECTOR_SEEK_CYCLES`). Grade
`capture`. The recordings are in the [case notes](frame-cost-case-notes.md#selector-seek).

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
### Polled passes of a shout

A shout's polled passes keep the fitted leaves' work under the grounded pricing
(`push_frame_cost`'s `work_polled`), and every other census-priced pass takes the table. A polled
frame's span is its work times the poll ratio, and the shout's ratios, its seek wait and its
window were fitted over the fitted leaves' work ([the polls'
share](#polls-share-on-the-grounded-work)), so on the grounded work a polled frame closes a vsync
early about once a shout. Grade `capture`.

The measurements are in the [case
notes](frame-cost-case-notes.md#polled-passes-on-the-grounded-work).

<a id="the-table-is-pcsx-reduxs-timings"></a>
### Timing of the table

Every term is read off PCSX-Redux recordings and the interpreter on PCSX-Redux's clock, so the
toggle prices that timing alone (`World::battle_grounded_in_force`). A console's and Mednafen's
timing, which a player's session and the audio comparison run on, price a census frame as they do
without it, the fitted price rescaled onto the console clock, and take the table's console twin on
its own opt-in (`WorldToggles::battle_console_twin_cost`).

<a id="a-battle-ends-reads-and-its-results-frame"></a>
### Passes of a battle's end

Two of the battle end's passes carry work no census count reads, and the table takes both from
where the fitted leaves already price them. A pass that starts one of the end's data reads (the
stream request, the teardown staging and its streamer's reads,
`frame_clock::battle_end_read_starts`) sends `CdlSetloc`, `CdlSetmode`, `CdlReadN`, the three
commands a side-band slot's issue is, and pays the issue's cycles
(`grounded_cost::SIDE_BAND_ISSUE_CYCLES`) where no slot stands. The results sequencer's heavy
passes (`World::stage_victory_sequencer_work`: the pose pick, the reward commit) add their own
work to the pass in flight. Grade `capture`. The end films are in the [case
notes](frame-cost-case-notes.md#battle-end-films).

<a id="what-a-rung-costs-a-film"></a>
## Effect of a single pass

One pass priced across a rung changes sixteen frames, because the frame step is the ring's worst
of sixteen entries, and retail's own frames stand on the rungs. The films that fall with the table
on therefore fall on single passes and not on a level
([examples](frame-cost-case-notes.md#frames-on-a-rung)).

Three terms the recordings show and the table does not hold:

- **Moves run at once.** A party seat's facial animator moves two VRAM rects a frame. A move
  called while the table's transfer is in flight is queued for that transfer's interrupt to drain;
  one called after it runs at once and raises an interrupt of its own, `1.27` hblanks.
  `dma_irq_cycles` places the calls at fixed cycles and agrees with the interpreter's count on
  `.57` of `249` frames of the strike and arts states (`retail-exec battle-cost --mode dma`); the
  calls move by two to three thousand cycles with the acting seat's tick, and a rule that takes
  each seat's pair together agrees on `.66`.
- **The results streamer's frames.** Through a battle end's results hold the streamer
  `FUN_801F6B24` starts a `16`-sector read every `24` vsyncs. The frame that starts one is `22`
  to `32` hblanks over its neighbours on the ropeway's recording and `8` to `13` on Gaza's, of
  which the three commands are `9.5`; the rest is the streamer's own work on what it read,
  which differs by scene. On the ropeway those frames (`526..533`) hold the ring on step `3`
  through the hold, the table prices them `510`, a hblank under `0x1FF`, and the hold runs
  `257` vsyncs for retail's `255`.
- **A shout's polled frames**, a vsync either way on one in ten
  ([above](#a-shouts-polled-passes-keep-the-fitted-work)).

## Film scores

On retail's own trajectory the grounded table cuts the per-fight offset by a third to a half.
Filmed plain, every set that moves scores higher with it, but twelve films fall past `.01`, so the
table stays opt-in. The scores and what parts each film are in the [case
notes](frame-cost-case-notes.md#grounded-table-on-the-film-sets). Frog's strike, whose frames
stand on the second blank, has a [note of its own](frame-cost-case-notes.md#frogs-strike).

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
interrupt. A long table outlasts every seat's moves and takes two DMA interrupts (Songi), a short
one takes eight (Aluru), and a lone member has one seat's moves to queue.

The table counts the DMA interrupts from the words the last frame linked
(`grounded_cost::table_words`, `dma_irq_cycles`), and no constant belongs to a fight. What is left
over them is the pad exchange, `5.9` hblanks a blank on PCSX-Redux, flat, and a pass level of
about `3.5` that, on Gobu Gobu's state, no routine's work holds ([the pad
exchange](../../tooling/retail-frame-cost.md#the-pad-exchange)). Grade `disassembly` for the
queue, `capture` (runner and recordings) for the levels.

What is left in the table is its fixed routines, priced by action state: the list walks and the
tick pass read one to three hblanks under the runner's on these fights.

### Spawn order of a spark burst

`WorldToggles::battle_burst_spawn_order` (on; `LEGAIA_BATTLE_BURST_SPAWN_ORDER=0` turns it off)
seats a hit's spark burst where the anim tick does, trigger and burst ahead of the one walk that
sweeps it, so the burst's draws come ahead of the walker's for the older masters. A pass that does
both draws as many words either way; what moves is who takes them. The fitted leaves count the
burst's sweeps as they did behind the walk, so no frame step and no later word moves.

<a id="the-polls-share-on-the-grounded-work"></a>
## Polls' share on the grounded work

On the grounded work one poll ratio holds for every class of arts frame. On the arts' `--cd-trace`
recordings a fully polled frame costs `3.16` times the grounded price where the grid draws (`356`
frames), `3.17` where neither the grid nor the pair does and `3.14` where the pair draws without
the grid: one ratio across the three classes, where the leaves read `3.11`, `3.18` and `3.20`. The
span it gives lands on retail's vsync count for `.80` of those frames at `3.2`, the leaves' for
`.83` at `3.1`.

Module lines do not follow it: one share seats neither line on either base, and the polled-leaf
price stays off ([Gigaton Press and Call
Wave](frame-cost-case-notes.md#gigaton-press-and-call-wave)). Grade `capture`.

Port: `grounded_cost::frame_terms`, from the census's `PrimTally::path_cycles` and
`GroundedCounts` (`battle_link_census`) and the world's `GroundedWorld`. The film recorder
writes the price, its terms and its counts beside the other pricings whichever one the
push takes (`meta.csv` `p_grounded` / `g_terms` / `g_world`, `units.csv` `g_census`).
