# Frame step: the grounded table

Part of [battle stage and camera](../battle-stage-camera.md): the grounded table, Frog's strike, the strikes against the runner and the polls' share.

## The grounded table

`WorldToggles::battle_grounded_frame_cost`
(`LEGAIA_BATTLE_GROUNDED_FRAME_COST=1`, off by default) prices a census-priced battle frame as
one additive table of retail's own routines (`legaia_engine_battle_loop::grounded_cost`), on
PCSX-Redux's timing alone ([which timing](#the-table-is-pcsx-reduxs-timings)).
No term is fitted to a film. Each is a cycle count the retail interpreter reads off the
routine over the `195` film states and states written inside six films
([the paths through a leaf](../../tooling/retail-frame-cost.md#the-paths-through-a-leaf)),
on the path the frame takes through it, where the [derived table](frame-cost-census.md#the-derived-table)
prices a class at its mean:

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

The first two rows are where a class mean loses a fight. A primitive off the top of the
screen leaves the test after `25` instructions and one off the right edge after `45` to
`63`, so two stages that drop the same count of primitives off screen cost `40` cycles a
primitive apart by where the camera leaves them; a near reject costs twice a winding
reject. The clip morph is a term neither table held: a morphing body costs `1` to `18`
hblanks a frame by its vertex count whatever the lane's weight (Noa's Chain `10.8`,
Caruban `3.3`, Mush Mush `2.9`).

Held against the interpreter's own parts of the same frame (the engine pass paired with the
library state's frame on `--retail-steps`, `151` frames of `22` arts and strike films;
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

The primitives, the dispatcher, the draws and their decodes are retail's to a fraction of a
hblank at the median, and half the frames' whole work lands within `2.5`. A sprite-arm
spark's quad is priced with the ring builds and timed under the list walk, so those two
rows trade (`+2.6` against `-3.3` on Flying Knee's twelve sparks). That reading left four
kinds of count, none a price, and each is now held or named:

- **A party member's clip morph.** The lanes are linked at load out of the equipment
  sections ([player battle files](../../formats/battle-data-pack.md#clip-morphs-equipment-sections--entry-0x04--0x08)),
  and the census walks them on a party seat as on a monster's: Gala's Chain, Super Ironhead
  and Heaven's Drop one lane of `38` or `39` vertices on his seat, Noa's Chain two of `65`.
  On `--retail-steps` Noa's Chain's `0x1F` passes read `7.7` hblanks under retail where they
  read `19.8`, Gala's Chain's `0x1E` `5.3` where `10.5`.
- **The effect pool's population.** A film's pool is a seat, and no seat reached it: the
  still's seat lands when the capture's phase is met, which a gate film never meets, so
  every film walked the replay's own pool. Cort's strike holds `128` live children at the
  state, the displayed frame's list `104`, and the replay drew `96`, `88`, `80` on its
  first passes. Songi's held a master too: retail's pool grows `27`, `31`, `35`, `39` past
  the state with no call of the spawn API `FUN_801DFDF0` (`retail-exec battle-cost --mode
  series`), the walker seeding a master's remaining records, and the replay reached the
  gate with no master live and `22` children falling. A `--physical` film seats the
  RAM's children and masters where it lets go of the drive
  ([a monster's physical attack](../../tooling/cast-sequence-oracle.md#a-monsters-physical-attack)):
  Songi's passes draw `31`, `35`, `39`, `38`, `37`, `36`, `32`, retail's count frame for
  frame, and Cort's walk on from `128`. Few physical film states hold a master.
- **A part on the morph stage.** A move-VM part whose `+0x10 & 0x1000` gate is up is drawn
  through the model draw's morph stage (`FUN_8001C604` an object, `FUN_8005B038` over each
  armed lane's records), which both hosts run (`World::morphed_part_tmd`) and the list walk
  priced at a part's mean. `World::battle_part_morph_work` counts its calls and vertices and
  the term prices them at the field frames' reading of the routine (`320` a call, `22` a
  vertex copied, `61` a vertex blended): Frost Breath's breath meshes, and a hit's parts on
  most arts. Frost Breath's counts are retail's: one call over `72` vertices copied and
  `72` blended through the return (the interpreter's `FUN_8001C604` `1812` cycles of its
  own, `FUN_8005B038` `4402`, against the term's `1904` and `4392`), then one to five calls
  through `0x20` in the interpreter's own mix (`7`, `7`, `4`, `5` frames at one to four;
  `3` at five where the film holds `2`), each blend `61` a vertex.
- **The streak ribbon.** A ribbon is a call of `FUN_801E1D98`, which projects its anchor,
  draws seven `rand()` words with its bottom segment and four with each one above it, and
  links its packets itself; the table priced its packets as linked triangles. The
  interpreter reads a frame's calls at exactly `758` cycles a call and `472` a packet on
  Thunder Blast's bolts (twelve calls over `48`, `40`, `36` packets, eight over `28`) and
  Thunder Burst's (sixteen over `52` and `56`, twelve over `44`), so a twelve-bolt frame
  stood `7.6` hblanks short (`grounded_cost::RIBBON_CYCLES`; the census counts the calls,
  `DerivedUnits::ribbon_calls`).
- **The readout bar's digits.** The packet count is a model, not a draw list: a plate a
  surface and a packet a glyph, the bar's plate fitted on late parties whose member draws
  thirteen or fourteen digits of HP and MP. A first fight's Vahn draws ten, and the
  interpreter's count falls `2.6` packets a digit across the strike states (Frog's strike
  `69` against the model's `77`, Worm's `60` against `68`). The bar takes `23` packets and
  `2` a digit.

The grid has no mean price either. `FUN_801D02C0` pays for every cell by the class its first
pass stores, and a cell in depth range for its lattice's nine transforms whether or not the
four screen tests keep it, so a fixed walk and a visible cell's price read each stage up to
`3` hblanks off (Frog `+0.9`, King Frog `+1.2`). `battle_ground_grid::grid_walk` counts both
passes' paths; its cycles are the interpreter's exactly over random cameras
(`retail-exec`'s `the_ground_grid_emits_what_the_port_kernels_say`) and within `.15` of a
hblank on the film frames.

Inside a film the same holds. States written inside the films (`LEGAIA_RAM_AT`), each
played on in the interpreter and paired with the engine's pass on the recording's step:

| Film, state | Frames | Entry over the interpreter's work | Engine's work less the interpreter's (mean / rms) | Grounded less retail | Fitted less retail |
|---|---:|---:|---|---:|---:|
| Medusa's strike, `0x1E` | `6` | `33.0` | `-0.3` / `3.3` | `+0.0` | `+7.8` |
| Medusa's strike, `0x20` | `13` | `34.4` | `-0.7` / `3.7` | `-1.8` | `+10.5` |
| Medusa's strike, `0x51` | `19` | `36.3` | `-1.4` / `3.8` | `-0.7` | `+7.3` |
| Mad Ogre's strike, `0x20` | `11` | `35.6` | `-0.2` / `3.1` | `-2.5` | `-1.1` |
| Mad Ogre's strike, `0x51` | `16` | `28.2` | `+0.2` / `2.0` | `-4.0` | `-0.1` |
| Frog's strike, `0x20` under `514` | `15` | `18.9` | `+0.4` / `2.8` | `+6.9` | `+1.2` |
| Frog's strike, `0x20` over `526` | `6` | `33.3` | `+3.9` / `7.4` | `+4.0` | `-14.8` |
| Heaven's Drop, `0x20` | `5` | `32.8` | `-1.2` / `2.1` | `-0.6` | `+24.8` |
| Frost Breath, `0x20` | `11` | `33.5` | `-4.6` / `8.4` | `-4.9` | `+3.6` |

The engine's work is the interpreter's within a hblank or two through a strike, its return
and its Done band (Frost Breath's `-4.6` is its breath meshes' nodes, above). What the ring entry holds over that work is the interrupts, and they are
where the table's error now is. The entry runs `33` to `36` hblanks over the interpreter's
work on a two-blank frame, with one frame in four or five `13` to `18` higher still; on a
one-blank frame it runs `19` on Frog's fight and `28` through a Done band, where the turn
pick's side-band read brings CD interrupts (`4.6` a frame at `1.63` hblanks each on the
`--cd-trace` recordings' reading frames). The level under the blanks' steps moves with
what the blank's handler runs, which no count the engine holds reads.

## What the interrupts carry

Three things a frame's interrupts hold decide a rung on their own, and the table prices each where
it lands. All three are read by the grounded pricing alone.

### A side-band slot's sectors

The turn pick's side-band read is two slots of `33` sectors
([the side-band stage](../battle-action-exit-gates.md#the-side-band-stage-sets-the-bands-length)).
On PCSX-Redux a slot's first sector lands `7_229_850` cycles after its `CdlReadN`, `12.8` vsyncs,
and the rest one every `0.4`, so a slot's stage is half quiet and half a sector every other
hundred hblanks. Each sector's data-ready interrupt runs the response dispatcher `FUN_8005DAB0`
into the read poller `FUN_8003EF14`: `3498` cycles from the exception to the dispatcher's exit on
every one of `2311` such interrupts of two `--cd-trace` recordings, `3771` with its return on the
interpreter.

Over the Done bands of the party-arts recordings a frame no sector lands in reads its film's level
(`398` frames, median `0`), and one that takes four, five or six reads `7`, `9` and `12` hblanks
over it (`141` frames). The pass whose transfer SM issues the read (`CdlSetloc`, `CdlSetmode`,
`CdlReadN`, each `CdControl` waiting out its acknowledge in `CdSync`, `11_276` cycles at the
median from the first command to the last acknowledge over `69` reads of four `--cd-trace`
recordings) reads `9.5` over at the median of `40` issuing frames. On Thunder Punch's recording the stage rises on one
`0x51` frame, the next issues the read, the four frames `12.8` vsyncs on read `546`, `527`, `527`
and `533` against `505..513` either side, and the second slot's issuing frame reads `528`.

A mean over the stage (`3.8` hblanks a frame) prices every Done-band frame of a full party
`506..510`, a few hblanks under the second blank, where retail's alternate between `505..509` and
`527..546` and its ring holds step `3` on the dear ones. `WorldToggles::battle_sideband_sector_cost`
(on; `LEGAIA_BATTLE_SIDEBAND_SECTOR_COST=0` keeps the mean) prices the issue on its own pass and
each sector in the frame it lands in, lengthening the frame as it goes, off the pass the stage walk
issued the read on (`grounded_cost::SideBandSlot`, `World::side_band_slot_in_frame`). A drive that
takes time to seek keeps the mean. Grade `capture` for the levels, `disassembly` for the walk.

### A blank's score calc

The vertical blank's handler runs the score's calc `FUN_80062F98`, and its cost is no constant:
over `166` blanks of Frog's strike the interpreter's handler runs `6` hblanks on `123`, and `12`
to `24` on twelve. A burst that lands on a blank inside a frame's time costs that frame ten to
twenty hblanks, and one that carries a frame to its next blank costs it that blank's handler too.
On Demon Fly's strike the interpreter's handler reads `28.0` hblanks on one blank against `11.8`
on its neighbours (pad exchange in), and the recording's frame there reads `542` against
`504..509`: sixteen frames later the ring still holds step `3` on it, where a price that stands
on `505..509` falls to `2`.

The table charges each blank a frame reaches its own calc
(`grounded_cost::with_scored_interrupts`, `WorldToggles::battle_score_blank_cost`, on;
`LEGAIA_BATTLE_SCORE_BLANK_COST=0` keeps the mean): the notes it keys, the voices the blank
before keyed and the other events it decodes, at the field model's prices
([a frame's interrupts](../engine/frame-cost-terms.md#a-frames-interrupts),
`field_frame_units::score_vblank_cycles`), in place of the `0.9` hblanks of calc the handler's
mean holds. Over the arts and strike films the calcs' mean is `1909` cycles a blank against that
`1937`, so the table's level does not move. A pass is priced as it opens, ahead of the blanks its
time will span, so the session's shadow sequencer runs three vblanks ahead of the world and hands
the calcs over (`ScoreShadow::blank_cycles`, `World::note_score_blank_cycles`); what a step of it
returns is unchanged.

A cast film seats the calcs on its state's own score (`LEGAIA_DIAG_FILM_SCORE_STATE`,
`retail_compare::score_blank_cycles_after`), one frame step past its first row. Seven
recordings' lone bursts land there on retail's own frames:

| Recording | Step | Retail's frame, over its neighbours | The table's |
|---|---:|---|---:|
| Berserker's strike (`rugi`) | `3` | `551` over `532` | `554` |
| Back Punch | `3` | `578` over `558` | `580` |
| Guillotine | `3` | `469` over `451` | `470` |
| Speed Wolf's strike | `3` | `562` over `544` | `561` |
| Devil Pump's strike | `3` | `655` over `635` | `652` |
| Seru Absorb | `2` | `339` over `321` | `339` |
| Queen Bee's strike | `3`, behind a gate on `2` | `491` over `473` | `488` |

One tick either way the burst falls on another frame or on the vblank the pacer's wait takes,
which no frame's sample holds. That is also the term's limit: a frame takes a burst or not by its
own phase against the score, so a film whose passes stand a vsync off retail's puts the burst on
another frame, and frames that sit a burst's reach under a rung (Frog's return, below) part from
retail's one by one while agreeing in how often they cross. Grade `capture` + `disassembly`.

### The seek-ahead selector's seek

The battle seek-ahead selector (`FUN_8004DA00`) sends its seek on the first frame the drive
stands idle: `CdlSetloc`, `CdlSetloc`, `CdlSeekL` through `FUN_8003EAE4`, each `CdControl`
waiting out its acknowledge interrupt in `CdSync`. `--cd-trace` recordings of four fights (Gala's
Side Kick, Vahn's Cyclone, the Gaza item round, the ropeway kill) read `16_887..16_904` cycles
from the first command to the last acknowledge's return on the eight seeks sent behind a clip or
a data read, and `9_532..9_555` on the four sent behind another seek.

The frame behind an arts shout's polls pays it. Side Kick's reads `721` hblanks on the recording
(the `VSync` return to the frame's end), one over the `0x2D0` rung, and `711` on the interpreter,
which runs no drive, from a state inside the film; the table priced `713` and left step `4` a
pass early. `WorldToggles::battle_selector_seek_cost` (on; `LEGAIA_BATTLE_SELECTOR_SEEK_COST=0`)
charges the commands to the pass the selector arms on (`grounded_cost::SELECTOR_SEEK_CYCLES`),
and the pass prices `721`. Grade `capture`.

### A shout's window counts sectors

The clip player sets a shout's end `span * 150 / 60` whole sectors past its first
(`0x8003D698..0x8003D6D8`), and the stop watch `FUN_8003D764` sends the `Pause` once the head
passes it. The division truncates, so a clip of an odd span ends half a sector, a fifth of a
vsync, sooner than its span reads. `--cd-trace` recordings time thirty-one shouts of spans `44`
to `366` vsyncs from `CdlReadS` to `Pause`: the odd spans (`45`, `51`, `61`, `75`, `77`, `87`)
pause `.13` to `.25` vsyncs under the even ones' line, and a line through the sector counts,
`3589` hblanks and `106.592` a sector, reads all of them at `18` hblanks rms (`10` on the spans
under `100`) where the line through the spans reads `46`. The table ends a shout's polls on the
sector count (`frame_clock::arts_shout_sector_window_hblanks`); the fitted line keeps the span's
(`arts_shout_window_hblanks`). Grade `disassembly` for the count, `capture` for the line.

Where the polls end decides the frame behind them. Cyclone's recording (span `75`, `187`
sectors) pauses `89.36` vsyncs past its read, `89.4` on the sector count and `89.6` on the span,
`66` hblanks into the frame behind its last fully polled one, and sends the seek three hblanks
later in the same frame (`754` hblanks of work). That frame is not what parts the film: the
commit frame under the polls is. Its work under the ratio prices `2624` hblanks, which with the
frame end's six (`frame_clock::frame_span`) is `2630`, ten vsyncs to the hblank, and
runs eleven; retail's frame is `2590` long and runs ten. The polled frames of the same recording
read `1681..2217` against the price's `1696..2201`, `34` to `69` over on nine of eleven.

### A shout's polled passes keep the fitted work

A polled frame's span is its work times the poll ratio, and the shout's ratios, its seek wait and
its window were fitted over the fitted leaves' work
([the polls' share](#the-polls-share-on-the-grounded-work)). On the grounded work, `11` to `25`
hblanks under it on a full party, a polled frame closes a vsync early about once a shout:
Acrobatic Blitz's polled frames run `6`, `9`, `8`, `8`, `9`, `8` vsyncs on retail, `7`, `8`, `8`,
`8`, `9`, `8` on the fitted work and `6`, `8`, `8`, `8`, `9`, `8` on the grounded, one short, and
the film falls from `1.0000` to `.9423`. A shout's polled passes therefore keep the fitted
leaves' work under the grounded pricing (`push_frame_cost`'s `work_polled`), and every other
census-priced pass takes the table. Grade `capture`.

The ratio is not what is off. Over `300` frames of twenty-one `--cd-trace` recordings that are
polled from end to end and that the port's film prices, the frame's length (the `VSync` return
to its end) reads `3.192` of the table's work at `38` hblanks rms, and that price spans the
vsyncs retail's frame does on `.92` of them against the fitted work's `.88`. Filmed, it trades:
Cyclone returns to `1.0000` and Super Tempest gains `.076`, Acrobatic Blitz, Triple Lizard,
Electro Thrash and Dolphin Attack fall `.03` to `.06`, and the set nets `-.087`. The spread is
the polls' own, `13` to `55` hblanks inside one film, against a vsync of `263`: about one polled
frame in ten spans a vsync more or less than retail's whichever work the ratio multiplies.

### The table is PCSX-Redux's timing's

Every term is read off PCSX-Redux recordings and the interpreter on PCSX-Redux's clock, so the
toggle prices that timing alone (`World::battle_grounded_in_force`). A console's and Mednafen's
timing, which a player's session and the audio comparison run on, price a census frame as they
do without it, the fitted price rescaled onto the console clock, and take the table's console
twin on its own opt-in (`WorldToggles::battle_console_twin_cost`). With the twin the Rage
string's audio row reads `.456` at the cast's offset against `.796`, its cast a mean `1.4`
vsyncs off retail's.

### A battle end's reads and its results frame

Two of the battle end's passes carry work no census count reads, and the table takes both
from where the fitted leaves already price them. A pass that starts one of the end's data
reads (the stream request, the teardown staging and its streamer's reads,
`frame_clock::battle_end_read_starts`) sends `CdlSetloc`, `CdlSetmode`, `CdlReadN`, the three
commands a side-band slot's issue is, and pays the issue's cycles
(`grounded_cost::SIDE_BAND_ISSUE_CYCLES`) where no slot stands. The results sequencer's heavy
passes (`World::stage_victory_sequencer_work`: the pose pick, the reward commit) add their
own work to the pass in flight. Without them a full party's load hold steps `2` where
retail's read frames hold `3`, and the results frame prices `698` for the line's `729`, under
the `0x2D1` rung, so the results hold runs a vsync short. With them the two `garmel` end
films read `.999` for the line's `.986` with every hold at `1.000`, and the ropeway kill
`.992` for `.990`. Grade `capture`.

## What a rung costs a film

The films that fall with the table on fall on single passes, not on a level. The frame step
is the ring's worst of sixteen entries, so one pass priced across a rung holds the wrong step
for sixteen, and retail's own frames stand on the rungs: Hyper Elbow's five two-ghost frames
are `721`, `729`, `721`, `723` and `737` hblanks long on its `--cd-trace` recording, one to
three over `0x2D0`, and Caruban's Fire Breath runs `703..714`, six under it. The table reads
those frames within a few hblanks (`720`, `720`, `733`, `723`, `732` on Hyper Elbow, `710..721`
on the breath) and the film turns on which side of the rung the first of them lands. The
fitted line parts the same way on other films, which is where the table's gains come from.
The blanks themselves are not what is off: the battle pacer already counts a frame from the
`VSync` return, the first blank `252` hblanks in and the second `514`
([the interrupts](#what-the-interrupts-carry)).

Three terms the recordings show and the table does not hold:

- **Moves run at once.** A party seat's facial animator moves two VRAM rects a frame. A move
  called while the table's transfer is in flight is queued for that transfer's interrupt to
  drain; one called after it runs at once and raises an interrupt of its own, `1.27` hblanks.
  `dma_irq_cycles` places the calls at fixed cycles and agrees with the interpreter's count on
  `.57` of `249` frames of the strike and arts states (`retail-exec battle-cost --mode dma`);
  the calls move by two to three thousand cycles with the acting seat's tick, and a rule that
  takes each seat's pair together agrees on `.66`. Hyper Elbow's two-ghost frames link
  `35_300..35_600` words, the transfer ends where the third seat's calls land, and the
  interpreter and the recording run both of its moves at once where the table queues one.
- **The results streamer's frames.** Through a battle end's results hold the streamer
  `FUN_801F6B24` starts a `16`-sector read every `24` vsyncs. The frame that starts one is `22`
  to `32` hblanks over its neighbours on the ropeway's recording and `8` to `13` on Gaza's, of
  which the three commands are `9.5`; the rest is the streamer's own work on what it read,
  which differs by scene. On the ropeway those frames (`526..533`) hold the ring on step `3`
  through the hold, the table prices them `510`, a hblank under `0x1FF`, and the hold runs
  `257` vsyncs for retail's `255`.
- **A shout's polled frames**, a vsync either way on one in ten
  ([above](#a-shouts-polled-passes-keep-the-fitted-work)).

## Frog's strike sits on the second blank

The two return-state pairs that fall under the
HUD term are frames whose work stands `491` to `499` hblanks on the interpreter, flat, and
whose ring entries read `509`, `509`, `513`, `532`, `532`, `527`, `512`, `528`: with one
blank's interrupts (`12` to `21` on this fight) a frame lands `509..513`, and the frames
that reach `514` take the second blank's handler and land `527..532`. Nothing the census
counts differs between the two kinds of frame; the first blank's interrupt time does. The
HUD count is a hblank over on this fight and the grid's law two, so the grounded work
stands `498..502` and prices every one of them across the blank (`531..535`), where the
fitted leaves price every one short of it (`508..515`). Retail runs four each way. Grade
`capture` (runner and recordings).

On retail's own trajectory (`--retail-steps`, each pass priced beside the recording; the
unloaded census-priced frames of `21` strike films, the `22` arts films and `28` enemy
casts; hblanks, price less retail's entry) the three pricings read:

| Set | Films | Fitted leaves | Derived table | Grounded table |
|---|---:|---|---|---|
| Party arts | `22` | `+7.4` / `13.1` / `10.4` / `.981` | `+8.2` / `13.7` / `9.5` / `.978` | `-4.2` / `9.0` / `4.7` / `.987` |
| Monster strikes | `21` | `+3.4` / `11.0` / `6.3` / `.978` | `+2.4` / `12.1` / `8.3` / `.977` | `-1.5` / `7.6` / `3.8` / `.987` |
| Enemy casts | `28` | `-13.4` / `27.1` / `12.5` / `.984` | `-9.2` / `25.4` / `15.6` / `.986` | `+0.5` / `21.9` / `8.7` / `.984` |

Each cell is the mean, the rms over frames, the rms of the films' own offsets and the share
of census-priced passes whose step the ring law reads as retail's, replayed over the prices.
The per-fight offset the fitted prices and the class means carry falls by a third to a
half. The arts' mean stands under retail's on that reading by the party's morphs and their
parts' morph stage, which this reading does not hold and the table now counts; the enemy casts' frame rms is their capture modules' own work, which no table
counts.

Filmed plain, one build on the same recordings, every set whole, the fitted line against
the grounded table (image mean; "exact" is the share of pixels identical):

| Set | Films | Fitted | Grounded | Net | Exact | Vsyncs on retail's step | Past `.01` |
|---|---:|---:|---:|---:|---|---|---|
| Party arts | `71` | `.9778` | `.9874` | `+.679` | `.887` against `.825` | `.974` against `.965` | `15` up, `5` down |
| Monster strikes | `170` | `.9920` | `.9948` | `+.478` | `.953` against `.924` | `.979` against `.965` | `14` up, `3` down |
| Enemy casts | `163` | `.9828` | `.9859` | `+.493` | `.901` against `.885` | `.948` against `.940` | `14` up, `4` down |
| Item uses | `25` | `.9592` | `.9599` | `+.018` | `.717` against `.715` | `.914` against `.911` | none |
| Seru casts | `29` | `.9927` | `.9927` | `0` | - | - | none: their passes run their arm tables |

Every cue still lands: no film loses a matched cue, the strikes match three more
(`1433` of `1437`), and the cues' summed offset falls on the arts (`591` vsyncs against
`670`), the strikes (`129` against `198`) and the enemy casts (`1087` against `1174`). The
camera's sustained error falls on every set that moves (arts `1.17` px against `1.73`,
strikes `.17` against `.29`, enemy casts `2.44` against `2.63`). The battle-end films read
`.999` on the two `garmel` ends for the line's `.986`
([the end's reads](#a-battle-ends-reads-and-its-results-frame)). Biron Rage reads `.981`
against `.851`, Somersault `.998` against `.872`, Guillotine `1.000` against `.926`,
Dragon Fangs `1.000` against `.942`, Wailing Bird's strike `1.000` against `.934`.

Twelve films fall past `.01`, and two of them lose frames that were identical (Caruban's
Fire Breath its two, Rogue's Flame four of `17`), so the table stays opt-in. What parts
each:

| Film | Fitted | Grounded | What parts it |
|---|---:|---:|---|
| Hyper Elbow | `.997` | `.951` | two-ghost frames price `720..733` where retail's run `721..737`: the first stands a hblank under `0x2D0`, a move the table queues and retail runs at once ([what a rung costs](#what-a-rung-costs-a-film)) |
| Rolling Combo | `.996` | `.960` | a polled frame a vsync off retail's ([the polls](#a-shouts-polled-passes-keep-the-fitted-work)); the pose decodes then alternate against retail's |
| Cyclone | `.997` | `.974` | its commit frame under the polls, ten vsyncs to the hblank ([the window](#a-shouts-window-counts-sectors)) |
| Pyro Pummel | `.997` | `.980` | a polled frame a vsync off |
| Maximum Blow | `.935` | `.923` | a polled frame a vsync off |
| King Frog's strike | `.937` | `.908` | retail's frames straddle `0x2D0` (`700..719`); the table prices `719..722` across them |
| Green Slime's strike | `.951` | `.923` | the second blank: retail's work stands at `492..502` and the table's at `495..511`, on the `0x1FF` rung |
| Frog's strike | `.995` | `.981` | the second blank ([above](#the-grounded-table)) |
| Caruban's Fire Breath (`rugi`) | `.997` | `.956` | the breath's frames stand at `694..715` on retail and `716..721` on the table, on the `0x2D1` rung |
| Rogue's Flame (`rugi`) | `.995` | `.978` | the film's opening passes, on the `0x1FF` rung |
| Jette's Shadow Break | `.997` | `.986` | its capture module's frames, which no table counts |
| Slippery's Poisonous Breath | `.995` | `.985` | one pass at `720` against the line's `722` |

Nova's and Neo Grude's strikes fall `.010` and `.009` on the same `0x2D0` rung.

## The three strikes against the runner

Three strike films hold the grounded table back on the strikes:
King Frog, Neo Grude and Frog. On retail's own steps each pass that parts the table from
retail stands a few hblanks from a rung, King Frog's and Neo Grude's `715..719` frames on
`0x2D1` and Frog's spark-burst passes, which stop short of the second blank.
Set term by term against the retail runner's parts of the same passes on the recording's own
steps (`retail-exec battle-cost --mode parts --steps`), the pose decodes land on the runner's
to `.2` hblanks rms on all three films, pass for pass, so no cursor stands half a keyframe
off. Run on its own ring, with no interrupts in it, the runner holds step `2` seven passes
longer than Frog's recording, and from there its decodes alternate against the film's.

One term stood on the wrong pass, the effect walker's. The census is taken behind a pass, so
the price a pass pushes holds the last drawn frame's primitives, poses and parts, and the
walker's branches were read at the push, a frame ahead of them; a spark burst caught up in
the tail (`Pool::catch_up_master`) also counted its sweeps beside the frame's own, six where
retail's `FUN_801E0080` sweeps `frame_skip` times once.
`WorldToggles::battle_walker_census_frame` (`LEGAIA_BATTLE_WALKER_CENSUS_FRAME`) reads the
walk off the census's frame at that frame's step, and the walker's rms against the runner
falls from `2.6`, `3.9` and `2.4` hblanks to `.6`, `.1` and `.3` on Frog, Neo Grude and King
Frog.

What was left was the interrupts' level, flat in a fight and different between them: a quiet
two-blank frame's entry ran `31` hblanks over the runner's parts on Frog, `34` on King Frog, `36`
on Neo Grude and `38` on Aluru. It is the GPU's DMA. The frame end hands the GPU the table
as the window opens, and PCSX-Redux's transfer takes a cycle a word. Each party seat's facial animator
(`FUN_8004C7B4`) then moves two VRAM rects through libgpu's queue (`FUN_8005A120`), which holds a
command behind a transfer in flight, for that transfer's one interrupt to drain, and runs it at
once on an idle channel, where its own transfer raises an interrupt. A long table outlasts every
seat's moves and takes two DMA interrupts (Songi), a short one takes eight (Aluru), and a lone
member has one seat's moves to queue.

With the transfer timed and its interrupt taken in the runner
(`retail-exec battle-cost --mode dma`), the recordings' entries stand `15.6` hblanks over it on
two-blank passes whichever the fight (`72` of `74` films inside `13.4..16.9`) and `9.3` on one-blank passes. That rest is the pad
exchange, `5.9` hblanks a blank on PCSX-Redux, flat, and a pass level of about `3.5` that, on Gobu Gobu's state, no routine's work holds
([the pad exchange](../../tooling/retail-frame-cost.md#the-pad-exchange)). The table counts the DMA interrupts from the words the last frame linked
(`grounded_cost::table_words`, `dma_irq_cycles`), and no constant belongs to a fight. On retail's
steps King Frog's passes then part from retail's rung once where they parted five times. Grade
`disassembly` for the queue, `capture` (runner and recordings) for the levels.

The strikes' scores turn on single passes: with one interrupt level for every fight the same set
read `+.030`, Frog up and King Frog down `.019`. That is not a better level. On the runner's own work
for `2331` unpolled passes of the strike and arts recordings, the DMA count puts `12` off
retail's rung and one level `14`, and half of the entries stand within `1.5` hblanks of the first against `1.7`.
What is left in the table is its fixed routines, priced by action state: the list walks and the
tick pass read one to three hblanks under the runner's on these fights.

On the fitted leaves the walker's own frame is no gain: one pass of
Noa's Chain that the early walker lifted over the `0x1FF` rung drops under it and the film
falls `.998` to `.964`, so the toggle is off there and the grounded pricing always reads the
census's frame.

`WorldToggles::battle_burst_spawn_order` (on; `LEGAIA_BATTLE_BURST_SPAWN_ORDER=0` turns it
off) is the other half of the catch-up: it seats a hit's spark burst where the anim tick
does, trigger and burst ahead of the one walk that sweeps it, so the burst's draws come
ahead of the walker's for the older masters. A pass that does both draws as many words
either way; what moves is who takes them. A `--retail-parts` recording of Thunder Punch
holds Gala's lightning child for child until the first hit that lands among it, and the
children seeded on that pass then stood elsewhere. The fitted leaves count the burst's
sweeps as they did behind the walk, so no frame step and no later word moves. Explosive
Fist reads `.993` to `.998` on `--retail-steps`, Lightning Storm `.992` to `.995`.

Three more fell before their counts were held. Noa's Chain (`.969`) read under retail by
her weapon's two morph lanes and ran step `2` for fourteen passes retail ran on `3`; with
the party's lanes linked it reads `.998`. Zenoir's Fire Claw (`.896`) was no price and no
late effect: its save stands on a frame boundary, the film's ring held the gate pass twice,
and the step fell `3` to `2` a pass early
([a save on a frame boundary](../../tooling/cast-sequence-oracle/rand-stream.md#a-save-on-a-frame-boundary));
seated, it reads `.997` where the fitted leaves, which never leave step `3` there, read
`.922`. Thunder Burst reads `.993` by the same seat. Theeder's Thunder Blast's bolt is no late
onset: on `--retail-steps` the census links the bolt on retail's own frame (`2253`
primitives where the interpreter links `2268` outside the HUD, then `3138` against
`3154`). Its first frame costs retail `701` and the next ones clamp (`0x2D0` or over),
where the table priced `688`, `712` and `719` with the ribbons at a triangle's price, so
the engine reached step `4` three passes behind; at the ribbon's own law they price `696`,
`720` and `727`. On the film's own trajectory the step comes a pass early instead (the table
above), and the image falls past `.01`. Grade `capture` (interpreter and recordings).

## The polls' share on the grounded work

On the arts' `--cd-trace` recordings a fully
polled frame costs `3.16` times the grounded price where the grid draws (`356` frames),
`3.17` where neither the grid nor the pair does and `3.14` where the pair draws without the
grid: one ratio across the three classes, where the leaves read `3.11`, `3.18` and `3.20`
([the backdrop share is the grid's walk](frame-cost-leaves.md#the-backdrop-share-is-the-grids-walk)). The span
it gives lands on retail's vsync count for `.80` of those frames at `3.2`, the leaves' for
`.83` at `3.1`. A module line's polled frames read the one-price line by default under
either pricing, so the two lines keep their lengths: Gigaton Press's arm 4 `297` ticks for
retail's `348` vsyncs, Call Wave's arm 2 `491` for `515`. With the polled-leaf price
(`LEGAIA_BATTLE_POLLED_LEAF=1`) the leaves run them `318` and `528` and the grounded work
`320` and `539`: one share seats neither line on either base, Gigaton's frames `8%` short
and Call Wave's `5%` long, and Call Wave falls (`.955` against `.980`, its arm 3 `.775`
against `.911`) as Gigaton rises (`.996` against `.990`). What parts the two lines is
therefore neither the frame's fixed work nor its primitives' prices, and the polled-leaf
price stays off. Grade `capture`.

Port: `grounded_cost::frame_terms`, from the census's `PrimTally::path_cycles` and
`GroundedCounts` (`battle_link_census`) and the world's `GroundedWorld`. The film recorder
writes the price, its terms and its counts beside the other pricings whichever one the
push takes (`meta.csv` `p_grounded` / `g_terms` / `g_world`, `units.csv` `g_census`).
