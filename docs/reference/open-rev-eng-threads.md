# Open reverse-engineering threads

The live reverse-engineering **questions** about Legaia's runtime: what is
settled, what remains, and what evidence would close each one. It is the short
page of a three-page register - most questions about the retail game are
answered, so the bulk of the register is the settled and falsified pages.

## What this page is for

Before starting a hunt, look for it here. If the question is not on this page,
it is probably already answered or already disproved - the two companion pages
below hold those, and checking them first is cheaper than re-deriving them.

| Page | Holds | Read it when |
|---|---|---|
| This page | Live hunts: `open`, `partial`, `mostly resolved` | You are picking up work, or want to know whether a question is still contested. |
| [`re-settled-threads.md`](re-settled-threads.md) | Answered questions, each carrying an evidence grade | You need the answer to something, or you are about to build on a claim and want to know how firmly it is pinned. |
| [`re-do-not-re-walk.md`](re-do-not-re-walk.md) | Falsified hypotheses, reasoning intact | A reading of the bytes looks obvious and you want to check nobody has already disproved it. |

A closed thread leaves this page: its answer moves to the settled register, and
a reading it disproved moves to the falsified register with its reasoning.
Nothing on any of the three pages counts ports, tests, or coverage. Captures
and disassembly dumps live in the linked docs and under `ghidra/scripts/funcs/`.

## What an evidence grade means

Every settled row carries one of four grades, naming what its own stated
evidence rests on:

| Grade | The row cites |
|---|---|
| `disassembly` | Instructions, addresses, opcode encodings, branch or store sequences. The strongest grade. |
| `capture` | A runtime capture, save state, probe, firehose, or disc-derived oracle. |
| `decompiled-C` | Ghidra's C output, a `FUN_x(...)` call signature, a Ghidra label or plate comment, or a claim about store order / store count / a boolean operator with no instruction behind it. |
| `inference` | Reasoning from surrounding facts, corpus absence, or analogy, with no direct evidence cited. |

`decompiled-C` marks a claim **nobody has confirmed against instructions** - not
a claim known to be wrong. The C is a rendering: dropped register arguments,
`||` printed as nested `if`s, reordered or omitted stores, and hand-written
Ghidra annotations read as fact have each put a wrong statement on these pages.
The catalogue of those rendering artifacts, which is also the grading rubric, is
[`ghidra.md` § decompiler artifacts](../tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims).
When a `decompiled-C` row is load-bearing for something you are about to build,
re-derive it from the disassembly first.

## Status conventions

| Status | Meaning |
|---|---|
| **open** | Active hunt. A concrete next step exists; the row names it. |
| **partial** | The main result is pinned; a residual sub-question remains. |
| **mostly resolved** | The mechanism is pinned; one leg is unconfirmed. |

A row may qualify the status in parentheses - `partial (transcode closed)`,
`open (narrowed)` - naming how far it got.

## How a thread is laid out

Each area below holds a table of one-line rows with four cells: the question,
its status, what is known with its evidence grade, and the concrete next step
that would close it. An area with no live hunt says so and points at the settled
and falsified pages for that area. The measurements behind a row live in a `###`
write-up after the table, which the row's last cell links to; a write-up opens
on what is **Known** and ends on the **Next step**.

## Recently corrected

Readings a re-audit against the disassembly or a capture recently overturned.
They are listed here as well as in the registers, because a claim that was wrong
once is the cheapest place to look for a claim that is still wrong. The list
stays short: an older correction leaves it and keeps its row in the
[settled](re-settled-threads.md) or [falsified](re-do-not-re-walk.md) register.

- **A semi-transparent quad links at its four corners' mean, not at each
  triangle's centroid.** The blend pass read the centroid as "the GTE avg-Z the
  table bins on"; the quad leaf `FUN_80043C6C` runs `AVSZ4` over all four
  saturated `SZ` (`0x80043D58`), so a split quad's halves share one key. On
  Mystic Shield's degenerate fan quads the centroid sorted the pit over the smoke
  ([renderer port](../subsystems/renderer-port.md#the-battle-sorts-by-each-primitives-link)).
- **Zenoir's creature cannot step over its victim.** The step-over reading took
  the range window as the victim's size alone (`14 * 16`, 448 across) against a
  510-unit stride. `FUN_8004E2F0(7, victim)` also sums the creature's size, read
  off its cast record through `0x801C9348[4]` (`30` for Zenoir), so the window is
  `(30 + 14) * 3 / 5 * 16 = 416` either side, and arm 8 exits on every walk
  ([settled battle](re-settled-threads/battle.md#threads)).
- **The member who finished the fight strikes the victory pose, not the leader.**
  The action SM's victory arm writes the acting slot `ctx[+0x13]` last:
  `FUN_801E295C`'s `s5` is `ctx + 0x11` (`0x801E2994`), so its `sb v1,0x2(s5)`
  stores (`0x801E66EC`, `0x801E6740`, `0x801E6760`) are `ctx[+0x13]` stores. A
  search for `0x13(` offsets missed them and read the leader as the poser
  ([settled](re-settled-threads/battle.md#battle-end---the-results-sequencers-timeline-and-who-strikes-the-pose)).
- **Worn gear teaches a summon, and the port never ran it.** The stat aggregator's
  grant and revoke scans were documented and tagged, but no code wrote the spell
  list: a Talisman taught nothing and a final-form Ra-Seru no Meta, Terra or Ozma.
  Running `FUN_80042558` off the disc against the port showed it, and the same
  instrument showed level-ups never rolling their stat spread
  ([method](../tooling/retail-kernel-differential.md)).
- **The record's `+0x08` array is spell experience, and `+0x00` / `+0x04` are XP
  words.** `FUN_801E70BC` compares it against `0x8007656C` (`lw 0x5D0(v0)` at
  `0x801E7208`), so "no consumer has been traced" was stale
  ([battle.md](../subsystems/battle.md#the-three-parallel-spell-arrays)).
- **The gold shop's 99 cap lives in the list, not the stepper.** The glitch
  page read the stackable path as capped by the stepper's `min(gold / price, 99, 99 - held)`;
  run off the disc, the stepper `FUN_801DB7F4` opened at 99 held still buys the
  copy the list seeded (`0x801DB2B4`). Its "every build has a reachable sibling"
  reading overstated it: the USA list builder marks a row built at 99
  (`0x80030F0C`) and the list refuses it before either buy path runs
  ([glitches](glitches/items-and-equipment.md), [shop](../subsystems/shop.md#screen-composition)).

## Field / locomotion

| Thread | Status | What is known | What would close it |
|---|---|---|---|
| What parts the long cutscenes from retail's clock? | open (measured) | Of `63` filmed beats `54` end within `4` vsyncs of retail. The jumps the list read as ops were frame cost: `noaru` `P2[31]`'s shattering tree and `bubu2` `P2[2]`'s tinted bodies, both priced now, and one title card's box format. So was most of `uru` `P2[32]`'s side-band load: its walk waits out the battle pre-stage's read. What is left is `uru`'s spawn order, the rest of that load and a frame a box on `noaru`. Grade `disassembly` + `capture`. | The pre-stage read's start on `uru`, and the box frame ([write-up](#the-cutscene-films-that-end-off-retail)). |

### The cutscene films that end off retail

**Known.** [`cutscene-films.py`](../../scripts/ci/cutscene-films.py) plays a beat on both sides and reads the engine's lag at every stop of the record's program counter ([cutscene films](../tooling/walk-film.md#cutscene-films)). A negative lag is the engine ahead.

| Film | Last op | Where the lag moves |
|---|---|---|
| `noaru` `P2[31]` | `+20` | `+2` at most text boxes from `+0xC1F` on |
| `uru` `P2[32]`, `[30]`, `[34]` | `-21`, `-10`, `-7` | `[32]`: `+0xE9` (`-8`), `+0x2E0` (`-8`) |
| `nilboa` `P2[11]`, `bylon` `P2[17]` | `-12`, `+12` | not read op by op |

Three of the old jumps were not ops. `noaru` `P2[31]`'s `95` vsyncs at `+0xC00` are the `WaitFrames 380` at `+0xB5D`: `94` frames on both sides, of `6` vsyncs on retail and `5` in the port. The frame draws Songi's tree through the shatter renderer and runs under a voiced line's CD polls; the model priced the shatter as a plain draw ([a shattering model](../subsystems/engine.md#the-derived-field-frame-cost-model)).

`noaru` `P2[31]`'s `16` at `+0x70B` was a title card: the `4C E0 00` between the card's press and its line never ran, so the port typed a box retail loads whole. `bubu2` `P2[2]`'s steps were its frames at step `2` where retail's run `3`: its tinted models draw through the depth-cued leaves ([a tinted model's leaves](../subsystems/engine.md#the-derived-field-frame-cost-model)). Grade `disassembly` + `capture`.

`uru` `P2[32]`'s `18` at `+0x2E0` is a side-band load. The record stores request `0x806` at `+0x1D8` (op `36` sub `1`) and parks on its sub `2` gate at `+0x1E0`. Retail's slot walk stands at stage `0` for `20` vsyncs before its read and acknowledges `84` vsyncs after the store. Stage `0` waits on `FUN_8003DE7C(1)`, which on the retail path answers the stream queue's read in flight (`gp+0x988`); its countdown `gp+0x91C` is the development path's and rests at `120` on the film.

A film with the stream words watched (`LEGAIA_WATCH`) holds `gp+0x988` up from `364` to `382` under a `16`-sector read, the battle pre-stage's `PLAYER` head, issued on the frame of the store. The port's walk now waits on the pre-stage's read ([the side-band slot's walk](../subsystems/audio.md#the-side-band-slots-walk)) and acknowledges in `76`. The `8` left is where the port's pre-stage read stands against retail's. Grade `disassembly` + `capture`.

`uru`'s three records also open a frame early: their spawner, the scene's system script `P1[0]` (`44 50`, `44 52`, `44 4E`), is the last node of the actor list, so retail's walk passes the new record over until the next frame ([op `0x44`](../subsystems/script-vm.md#0x44-spawn_record)). `edkorout`'s system script spawns on the same frame, so the spawner's kind does not tell the cases apart. The list order does, and the port keeps none. Grade `capture`.

`noaru` `P2[31]`'s text boxes from `+0xC1F` on each close a frame later than retail's. The pager's rested calls holding a box's cadence (`WorldToggles::pager_rest_cadence`) take its last op from `+20` to `+14`. Grade `capture`.

The camera is a second measure: any of its eight words differs on `16.3%` of the films' vsyncs. On half of those the engine holds retail's whole pose within `12` vsyncs either side, which is the clock again (`ropeway` `P2[31]`, `2131` of its `2547`). Two films are not the clock's: `jouind` `P2[4]` is off on `1418` vsyncs and finds retail's pose on `6` of them, and `nilboa` `P2[20]` is off from the vsync the player is stood on its tile to the end, on every word, with its ops on time. Grade `capture`.

**Next step.** Where `uru`'s pre-stage read starts against retail's `364`. Then `jouind` `P2[4]`'s shots from vsync `806` and `2052`, and for `nilboa` `P2[20]` whether the film's own placement of the player leaves retail on another camera region.

Answered questions: [settled field / locomotion](re-settled-threads/field.md), [settled text / dialog](re-settled-threads/text-dialog.md); falsified readings: [field / locomotion](re-do-not-re-walk.md#field--locomotion), [menus / UI](re-do-not-re-walk.md#menus--ui).

## Battle / rendering

Most live hunts in this area are about pacing rather than law: the port's battle frames carry retail's poses, and what parts a film from its recording is which vsync a pass lands on. That is the frame step, the count of vsyncs a battle frame takes, which follows from the frame's own cost. A row's write-up below the table holds the measurements.

| Thread | Status | What is known | What would close it |
|---|---|---|---|
| Why do a few strikes and casts fall under the measured frame step? | open (measured) | On the step's edge the residue is a per-fight offset in the frame's price that no census count reads: the fitted prices stand over retail's on triangles and under on quads. Grade `capture`. | A per-unit price that holds on a fight off the average mix ([write-up](#the-frame-steps-per-fight-offset)). |
| What holds the party arts' films under retail's? | open (narrowed to knife edges on the `0x2D1` rung) | The step agrees with retail's on `.983` of the arts films' frames and every cue lands; `45` passes of `2698` are off, most within `25` hblanks of the edge, and `33` with the HUD and list-walk opt-ins. Grade `capture`. | The strikes' per-fight offset, which keeps the two opt-in terms off ([write-up](#the-party-arts-frame-cost)). |
| What sets the interrupt time a battle frame takes? | open (narrowed) | A blank's handler costs `5.9` hblanks on a quiet sound tick and up to `24` when the sequencer runs events; priced flat, six of `2600` strike passes change step. The level's spread between fights is the GPU DMA's interrupts, counted from the last table's words; a flat level is left. Grade `disassembly` + `capture`. | The pad exchange run in the interpreter ([write-up](#a-battle-frames-interrupt-time)). |
| What does a full party cost a summon arm? | open (narrowed to pricing: the unit is named) | The hidden members still tick: one battle anim tick a body and a facial animator a party member, `8` to `9` hblanks of work a frame, which a voiced arm's CD stop watch stretches about threefold. Grade `capture`. | Per-frame costs in the summon arm tables, so the engine has a base to add the bodies' work to at the arm's stretch ([write-up](#a-full-partys-cost-on-a-summon-arm)). |
| What does a real console's frame cost read? | partial (measured) | The GPU half is modelled with no free constant and the CD half is PCSX-Redux's response time; on Mednafen's CPU model with the GTE's latency in, a battle pass costs `.93` of PCSX-Redux's cycles. Grade `capture`. | A real console's frame ring in a full party's strike and a cast's voice ([write-up](#a-real-consoles-frame-cost)). |
| What is left of `minigame_dance_retail_go_out`'s `.988`? | open (narrowed to the state's back buffer) | The still reads `.991`. A table rasterised under PCSX-Redux's rule reproduces the buffer its pass drew to a mean error of `4`, and every pass hands the GPU a table that already links its beams. Only the state's own back buffer lacks the `51` beam packets its complete table links. Grade `capture`. | What drew the state's back buffer: a second capture of the same instant, or the pass before it traced ([write-up](#the-dance-halls-988)). |
| What is left of Koru's Gigaton Press film? | open (narrowed to the frame span) | Every cue is in place and `0x6E` reads `1.000`; arm 4 under the module's line runs `297` engine ticks against `349` retail vsyncs. The `koru_pre_*` stills read `1.000` on the backdrop weight their screen drew and the held pass's walker task. Grade `capture`. | The per-fight offset of the first row, which the line's frames carry ([write-up](#koru-gigaton-presss-arm-4)). |
| What is left of the battle camera against retail? | open (narrowed) | On retail's steps and words the strike and arts films hold `0.00` and `0.01` px, the enemy casts `0.011` and the Seru `0.027`; Fatal Decision's arm 11 is the one film over `1` px. Plain runs part on pacing. Grade `disassembly` + `capture`. | Fatal Decision's first case 8 over a victim staging its reaction ([write-up](#the-battle-camera-against-retail)). |
| What holds Seru arms low on every film seat? | open (narrowed) | Ozma's arms 8 and 9, Theeder's first sweep frame, Viguro's arm 12 and Zenoir's arm 7 hold retail's objects in retail's places, and what is left is ribbon and ray edges or the frame pairing. Slippery's arm 10 is the recording emulator's line rasteriser. Kemaro's spear leaves its jaws a pass before retail's. Grade `disassembly` + `capture`. | A primitive read of Zenoir's arm 7 against a RAM image, and a part recording of Kemaro's arm 13 ([write-up](#seru-arms-low-on-retails-steps)). |
| In what order does a fight's opening draw `rand()`? | open (narrowed to the spin-up's last frame) | Three parts are laws the engine runs (the loader's words behind the opening passes' discards, the initiative seeder at the round start, a back attack's round on the intro timer's expiry). The discards ahead of the loader count the first pass's step, which the intro's completion frame leaves: its track attach and the tile shatter's records are priced from the disassembly, and the filmed entries open on retail's step. The Queen Bee's frame runs over its price by one vblank, whose sequencer tick plays the new score's first events. Grade `disassembly` + `capture`. | A price of the spin-up's emitter ([write-up](#the-battle-openings-rand-order)). |
| What step do a summon's opening states run on Mednafen? | open (measured) | Under the flash, state `0x34`, the port prices step `2` on Theeder and `3` on Nighto where the Mednafen recordings run `3` and `2`. The side-band read ahead of it is the drive's law, so the stage drops where retail's does to within a few vsyncs. Grade `capture`. | The two frames' parts on the console clock, against Mednafen's CPU word ([write-up](#a-summons-opening-on-mednafen)). |
| What does the `"ME"` reader cost on a console's timing? | partial (rate modelled) | On PCSX-Redux the reader runs `2.275` cycles an instruction; on a console's and Mednafen's timing it runs out of the instruction cache at `1.165`, the retail interpreter's console clock (Mednafen's cache and load model) over every `readef.DAT` entry. A commit pass over that decode is one more blank, or its own shout's polls. Grade `capture`. | A real console's commit pass ([write-up](#the-me-readers-rate-on-a-consoles-timing)). |

### The frame step's per-fight offset

**Known.** Medusa's strike, Windhash, Spoon's Hyper Heal and Moldy Worm's strike read lower once the ring feeds ordinary frames: on Medusa a party member mid-fade near the lens moves the replay's gate, on Moldy Worm and Devil Pump a bearing unit. Death Trigger parks in `0x19` under the capture's seats.

On the step's edge (Neo Grude, King Frog, Mush Mush) the residue is a per-fight offset that no count reads: on the census's pricing it is the price ([a fight's offset](../subsystems/battle-stage-camera.md#a-fights-offset-is-the-price)), the fit's triangles priced over their leaves and its quads under ([what the fitted prices trade](../subsystems/battle-stage-camera.md#what-the-fitted-prices-trade)). Grade `capture`.

On retail's trajectory, with retail's raw `701..0x2CF` entries scored (`film-step-model.py`, which had kept retail's entry for every frame at or over `0x2BC` and read `1.0` on Neo Grude's and the Mage's strikes), the strike and arts sets read retail's step on `.988` of their census-priced passes on the line, `.989` on the derived pricing and `.992` on the grounded table: `67`, `66` and `42` passes off. The Mage's plain miss is that rung: its `0x1F` and `0x20` frames cost retail `706..715`, and the line prices two of them `721` and `727`. The interrupts are not the offset ([a battle frame's interrupt time](#a-battle-frames-interrupt-time)). Grade `capture`.

Filmed plain, the grounded table gains `.152` over the arts and `.233` over the enemy casts, does not move the Seru casts and loses `.024` over the strikes; seven films fall past `.01`, Frog's and Neo Grude's strikes among them. Pass by pass on the recordings' steps its decodes, walker and grid are the retail runner's to a fraction of a hblank, and the interrupts' level that moved between fights is the GPU DMA's, which the table counts ([the three strikes against the runner](../subsystems/battle-stage-camera.md#the-three-strikes-against-the-runner)). Grade `capture`.

The battle-end films meet the same edge on a full party. On `garmel_levelup_vahn` retail runs Vahn's `0x20` frames from vsync `385` at step `3` on entries `689..719`; the line prices the same passes `722..730` from the state's sixteenth pass on and runs them at `4`. On `ropeway_noa_javelin_kill` retail's exit fade (`0xE3`) costs `496..509`, so its ring falls to step `2` fourteen frames in and the fade lasts `65` vsyncs; the line prices it `517..522`, holds `3` and lasts `66`. On `rugi_flee` retail's run band `0x65` costs `456..494` and enters `0x66` at step `2`; the line prices its last passes `512..523` and enters at `3`. The grounded table prices all three `483..715`, on retail's side of each rung. Grade `capture`.

Filmed with the grounded table (`--engine-env LEGAIA_BATTLE_GROUNDED_FRAME_COST=1`), both garmel films read `.988` against `.980` and Vahn's `0x20` steps are retail's frame for frame, while `ropeway_noa_javelin_kill` falls from `.990` to `.829`: an earlier step there deals Noa's kill another pose (`0x14` against retail's `0x12`). Grade `capture`.

That pose is the stream hold's. The grounded table prices the Done band and the stream hold (`0xE0`) `500..509`, under the rung, where retail's ring keeps step `3` on its `0x51` entries of `512..532`; the side-band request drops a vsync early (`29` against `30`), the pose pick draws on another vsync's `rand()` word, and the exit fade, entered on step `2`, still lasts `66`. The exit fade's length is the step alone: its phase counter steps by the frame step to `67`, retail's from `5` at three a frame until its ring falls to `2`, and a fade that fell on retail's frame would end on retail's vsync. Grade `capture`.

The census is not what the line misses. Held leaf by leaf and fate by fate against the retail runner on states recorded inside the films (`LEGAIA_RAM_AT`, then `retail-exec battle-cost --mode parts`), the census counts each leaf's primitives within a few per cent on the ropeway exit fade, Garmel's `0x20` sixteenth pass, Gobu's results and `rugi_flee`'s run band, and the dispatcher objects exactly.
Priced on the runner's own counts, the leaf fit reads `10` to `20` hblanks over the recorded entries on each full party (ropeway's exit fade `518` against `505`), and its classes miss in opposite directions: the shadows' packets at `.438` an hblank cost `.15` on the runner (`FUN_80028158`, `10.8` hblanks for three bodies against `31.5`),
the grid's share runs `16` to `22` over (`FUN_801D02C0`), a winding-rejected triangle (`68` to `92` cycles a pass) is priced at `105`, and the objects' dispatch, draw and decode run `13` to `30` under. On Garmel's sixteenth pass the walker adds a few more (four sweeps against the runner's three, `65` child steps against `46`). Gobu's lone Vahn reads the other way, `18` under, the party shortfall taking off more than its results frames lack. Grade `capture`.

Re-fitted on the interpreter's own frames, the same terms hold together (`frame_clock::regrounded_leaf_frame_work`, opt-in as `WorldToggles::battle_leaf_regrounded`): the grid at its walk's cycles, a shadow packet at its builder's `.15`, and each drawn body's draw, decode and tick as a term of its own (`12.1` hblanks), the rest fitted by least squares on `619` frames of `194` fights (library battle states and states recorded inside films, no live effect child, outside the summon and capture bands) against the ring entry with its interrupts and the party shortfall added back.
On the half of the fights held out the fitted line reads `+4.2` over at rms `15.8`, the regrounded price `-0.8` at `14.3`. Filmed, Garmel's battle end takes retail's steps (`garmel_levelup_vahn` `.980` to `.992`), but the ropeway's Done band, stream hold and results hold then price `505..516` where retail's ring keeps step `3` on entries of `512..541` the interpreter's frames do not carry (the early Done band reads `10` to `25` over the runner and its blanks' interrupts), and at step `2` the frame span law (`FRAME_END_HBLANKS`) gives a `506..510` frame three vsyncs where retail's exit fade runs such frames in two: the film falls `.990` to `.942`, its results hold `60` vsyncs long. `jou_gala_ironhead_kill` re-deals its end words (`.9885` to `.9827`). Grade `capture`.

The span half is settled ([the frame step](../subsystems/battle-stage-camera.md#the-frame-step)): at an end of `6` hblanks the ropeway's results hold and exit fade run retail's `258` and `66` under the regrounded price. The ring's half is the drive. A `--cd-trace` recording of the ropeway film (`--gpu-cost` beside it) holds every frame CPU-bound, and from the Done band through the results a data read starts every `24` vsyncs (`Setloc`, `Setmode 0xA0`, `ReadN`, each `CdControl` waiting in `CdSync` on its acknowledge interrupt): the frames that start one cost `7` to `44` hblanks over their neighbours,
 `22` on the mean over ten, and they are the `512..541` entries that hold retail's step at `3`. The port prices no such read, so under the regrounded price its Done band falls to `2`, the stream hold ends two vsyncs early and the pose pick draws another word (`0x13` against `0x12`, `.854`). Grade `capture`.
The reads go through the queue `FUN_8003E800`, and marks on it (`LEGAIA_CD_MARKS`) in the garmel, gimard and ropeway battle ends name the same passes on all three: the Done band's first (the side-band read, from `0x80055A4C`), the stream request's raise and its drop, `17` vsyncs past the drop (from `0x8001FD18`), the results frame (the teardown staging, PROT 0978, from `0x8003ECE8`) and five reads of the staging's streamer `FUN_801F6B24` (from `0x801F7060` .. `0x801F72A0`) `29..30`, `51..54`, `73..78`, `95..102` and `121..132` vsyncs past it.
Priced on those passes under the regrounded price (`frame_clock::battle_end_read_starts`, `END_READ_START_WORK`), the ropeway's pose is retail's again and its stream hold `30`: both garmel films read `.990` against `.980`, the ropeway `.982` against `.990`, `jou_gala_ironhead_kill` `.983` against `.9885`, and the battle end's `rand()` and length rows still part on the garmel and ropeway films. Grade `capture`.

Vsync by vsync against the recordings, the battle end's rows that part under the regrounded price come from three places, none of them a read seat.
Garmel's two films: the price stands `20..30` hblanks over retail through the load and results holds (`465` against `437..449`, `480..484` against `448..462`), so the results hold's first pass, dear on both sides (retail `493`, the price `517` with its read), crosses `0x1FF`, and sixteen passes run at step `3` where retail's run `2`: the hold ends a vsync long and the exit fade draws other words.
The ropeway: the Done band prices `506..510` flat where retail's entries scatter `498..532` around the same mean, and the ring's maximum of sixteen keeps retail's step at `3` while the price's falls to `2` sixty-three vsyncs in. The scatter is not a read (the `--cd-trace` recording starts none between the band's first pass and the stream request), and the retail interpreter, GPU DMA timed (`--mode dma`), prices the same frames `488..496` from a state inside them.
`jou_gala_ironhead_kill`: the shout's polled frames (`p_kind` loaded) take their span from the census work under the polls, and `11` hblanks less closes one a vsync early (tick `417` against `418`), which moves every later `rand()` draw by a vsync. `gaza2_s81_kill`'s results hold reads a vsync short with the price off as well. Grade `capture`.
That row is the recording's, not the span law's. The hold's second pass, the results frame, costs the port `1034` hblanks and runs four vsyncs at the span law's end of `6` (five at `20`). On the cached recording retail's runs five (its ring stores the clamp `0x2BC`), the hold `256`; on a fresh `--cd-trace` recording of the same film (`captures/film-retail/_w75-s2b/gaza2-cd`) the same frame ends its work at `844.6` hblanks, runs four, and the hold reads `255`, the port's. Grade `capture`.

**Next step.** A price that holds on a fight off the average mix. Neither grounded primitive price is that on its own: priced at the interpreter's class means or leaf by leaf, the films' per-fight offsets read wider than on the fitted prices, because the fit's terms stand in for each other. The terms would have to be re-grounded together, each against the interpreter's own part of the same frame (`retail-exec battle-cost --mode parts`), and the offsets of Neo Grude, King Frog and Mush Mush read on the result.

### A battle frame's interrupt time

**Known.** A ring entry runs over the retail interpreter's interrupt-free work by a level and a step at each vertical blank, `252` and `514` hblanks in, eleven and thirteen wide. The level moves: `18` on Frog's fight, `20` to `24` on the arts and casts, `28` through a Done band's side-band read, and inside a strike one frame in four or five takes `13` to `18` more ([the grounded table](../subsystems/battle-stage-camera.md#the-grounded-table)). The frames that sit on a rung (Frog's on the second blank, Neo Grude's and King Frog's on `0x2D0`) are decided inside that spread, which is what keeps the grounded table opt-in. Grade `capture`.

Traced exception by exception in the retail interpreter (`retail-exec battle-cost --mode irq`), the blank's handler costs `5.9` hblanks on a sound tick that dispatches nothing and `7` to `24` on one where libsnd's sequencer runs events (`FUN_80066308` and the voice routines under it); a fight's mean is `6.2` to `7.5` over the `65` strike states, and priced at a flat `6.0` six of their `2600` passes change step. The level by fight is the count of blanks a pass spans, not the handler.

The part that moves between fights is the GPU DMA's interrupt, two to eight a frame by whether the party's VRAM moves find the last table's transfer still running ([the three strikes against the runner](../subsystems/battle-stage-camera.md#the-three-strikes-against-the-runner)). With that taken in the interpreter (`--mode dma`), the recordings run over it by `15.6` hblanks on two-blank passes and `9.3` on one-blank passes, sd about one over `74` films ([a pass's window and its interrupts](../tooling/retail-frame-cost.md#a-passs-window-and-its-interrupts)). Grade `disassembly` + `capture`.

**Next step.** Run the pad exchange `FUN_8006CFC8` against an answering port, which should name what is left.

### A full party's cost on a summon arm

**Known.** Six full-party recordings set against the lone caster's read the same on every clamped arm and `14`..`25` hblanks dearer on some arms under the clamp, `29`..`135` on four (Barra's arms 3 and 4 in both fights, Gimard's arm 6, Iota's arm 3) ([the arm step table](../subsystems/battle-stage-camera.md#what-the-arm-step-table-is)). An arm a longer fight runs past the lone recording's length also runs its tail on the closing frame's row (Gimard's arm 12). Grade `capture`.

The unit is the bodies' own ticks. Priced by the retail runner on states from inside Barra's arm 3 (`retail-exec battle-cost --mode parts` / `spans`, the lone caster's and Gala's on `battle_kor_spoon_strike`), the two frames call every routine and link every primitive alike except the battle anim tick `FUN_80047430`, once a body (`2` against `5`), and inside a party member's the facial animator `FUN_8004C7B4` with its MoveImages (`1` against `3`): `8` to `9` hblanks of interrupt-free work.
A `--cd-trace` recording of each cast reads the clip's stop watch at `.64` to `.67` of every frame of arms 3 to 6 on both sides, so that work is about a third of what the frame costs: arm 4's work `84` / `95` hblanks (lone / full), its cost `235` / `277`. Arm 3's dear first frames carry the fight's stage besides. Hiding the members draws nothing, but it does not stop their ticks ([the arm table](../subsystems/battle-stage-camera.md#what-the-arm-step-table-is)). Grade `capture`.

**Next step.** The engine holds the counts, but its summon arm tables carry rungs, not costs. Tables that carry each frame's lone cost (`cast-arm-cost-rows.py` reads it off the same recordings) give the term a base: the bodies' work over the arm's poll share, checked on the full-party Barra and Gimard films before it goes on by default.

### A real console's frame cost

**Known.** The frame's entry is `max(cpu, dma + draw of the previous pass's table)` from one vsync. The GPU half is modelled on the v2 GPU's measured costs with no free constant, which reads mednafen's waits to `8` hblanks at the median ([what a real console's frame costs](../subsystems/battle-stage-camera.md#what-a-real-consoles-frame-costs)). The CD half is PCSX-Redux's response time ([the CD stop watch](../subsystems/battle-stage-camera.md#the-cd-stop-watch)). The instruction cost is two cycles an instruction on PCSX-Redux and the R3000's cache, load and GTE timing on Mednafen. What is left is whether hardware runs at Mednafen's. Grade `capture`.

The retail interpreter's console clock prices the GTE as Mednafen does (a command runs its latency beside the CPU, the next GTE access waits it out): a battle pass's CPU window reads `.93` of its PCSX-Redux cycles (sd `.02`, `1740` passes of the strike and arts states), `.85` without the latency ([a pass's window](../tooling/retail-frame-cost.md#a-passs-window-and-its-interrupts)).

The ratio is each routine's own, `.64` for the ground grid to `1.39` for a culled primitive, and a Mednafen film's frames seated in the interpreter read Mednafen's CPU word on that clock to about a hblank, with eighteen hblanks of interrupts a blank ([a Mednafen frame in the interpreter](../tooling/retail-frame-cost.md#a-mednafen-frame-in-the-interpreter)). The engine prices both timings on it ([the console's clock](../subsystems/battle-stage-camera.md#the-consoles-clock)), so Mednafen's side is closed. Grade `capture`.

The GPU half read the host's drawn meshes, and they held fewer polygons than retail's table. On `player_steal_skeleton_pre` (a Mednafen film, `frame-cost-film.py --ram-out`) the `0x1E` frames after Vahn's first shout are the GPU's: the CPU ends at `495`, `495` and `416` hblanks and the entries read `546`, `520` and `516`, the wait on Mednafen's rules over a table of `2368..2378` polygons reading `511..512`.
The engine prices those passes `492..495` on its own table of `2255..2266`, under the step-`3` rung `0x1FF`, so its ring falls to `2` where retail's holds `3`. Retail's table links the bodies' faces whose `NCLIP` is zero (`172` of `1042` body packets on one frame; the leaves cull a negative area only, [the dispatch table](../subsystems/renderer.md#per-prim-dispatch-table-fun_80043390)), and the census counts them (`1028` body polygons against the host's `881`).

Priced on whole screen pixels with a zero area kept, the same passes read `521..523` and the cast's sound moves from `.724` to `.837`, its score on retail's own steps (`cast_core` `.927` to `.904`); with the leaves' off-screen reject added as well they read `498`, the host's table still about `100` polygons short of the census's. Grade `capture`.

What the steal's `cast_core` window still misses is when its cues key, not what they sound like. Held half a second at a time against the recording (`pcm-retail --per-second`, then each half second's best lag), the engine's cast reads `.90` to `.99` wherever it keys on retail's vsync, and every half second that scores near `0` scores `.81` to `1.000` one or two vsyncs off:
the swing cue `25` of each strike keys a vsync late, and from the second strike's hit (`76`, `775`, then `22`, `22` and `13`, `3.4` seconds on) every cue keys two vsyncs early. Both channels show the same split, the engine's own steps and retail's (`cast_core_steps`, where the drain holds each batch on retail's frame time), and both strikes enter their states on retail's vsyncs, so it is the second strike's hit pass, a frame (three vsyncs) early against its swing, not the frame cost. Keyed on retail's vsyncs, the four half seconds from `3.5` read `.998` to `1.000`. Grade `capture`.

The steal's frames keep their step. In the Mednafen RAM film of the same state (`frame-cost-film.py --ram-out`), libetc's last `VSync` return (`0x800797D4`) moves every three vsyncs through both strikes; what reads as a four-vsync frame on the main loop's counter (`gp+0x480`, at `73`, `78`, `183` and `189` vsyncs past the state) is the counter stepping late behind each `0x11` commit pass, whose `"ME"` decode (`FUN_8002B28C`, `118` hblanks of the pass's `399` on the console clock, the frame stood in the interpreter with `battle-cost --frame-image`) sits inside the cost window. Against those returns the engine's cast on retail's steps commits the second `0x11` a vsync early (`184` against the frame that opens at `185`).
Keyed at the vsync the drain's work ends in rounded up in place of down (`World::battle_ring_drain_vsyncs`), the whole cast's sound rises `.837` to `.862` and its core window falls `.904` to `.873`, so the keying law is not the miss either. Grade `capture`.

The voices settle it. A Mednafen film of the state with each voice's envelope phase and start address a vsync beside libetc's returns (the cue voices are `20..23`) keys every ring cue a vsync after the engine's cast through the step-`2` frames, where the engine's frames open a vsync ahead of retail's (its first frame three vsyncs against retail's four), and two vsyncs after it from the step-`3` frames on, where the two frames open on the same vsyncs from `77`: `76` at `209` against `207`, `22` at `242` and `256` against `240` and `254`, `13` at `271` against `269`, the first strike's `82`, `25`, `7` and `775` the same.
So the second strike's commit is not early: the cue's key is late against its frame at step `3`, by two vsyncs more than the drain law (`World::battle_ring_drain_vsyncs`, the pass's CPU price over `263`) puts it, where at step `2` the law and retail agree. Grade `capture`.

The drain does not key the cue. Each ring slot goes to the cue key-on `FUN_80065034` (`0x80016D94`, `0x80016E70`), which stages the voice's attributes and sets its bit in the key-on accumulator `0x801CDB48` (through the note-on `FUN_80067550`); the sound tick `FUN_80062F98`, entered once a vertical blank, flushes at its head (`jal 0x80065BAC` at `0x80062FDC`), and the flush writes the accumulator to the SPU (`SpuSetKey(1, ..)`, `jal 0x8006B854` at `0x80065F74`). So a cue keys on the first blank after the drain: the pass's CPU end over `263`, rounded up. Grade `disassembly`.
A PCSX-Redux probe of a Gobu strike (breakpoints on the drain's calls, the flush and the key write) keys all `15` drained cues at the next flush, `83` to `151` hblanks after the drain, the drains `374..431` hblanks into step-`2` frames. On the steal's Mednafen film the same law, read on retail's own CPU end (`gp+0x3A8`, stored before the GPU wait), puts every one of the `26` key-ons on the vsync its voice opens: `+2` on the step-`2` frames (CPU `342..365`), `+2` or `+3` on the step-`3` frames (`352..495` and `555..706`). Grade `capture`.
What separates the port's keys from retail's on the steal is the frames, not the law: on retail's vsyncs the port's step-`2` cues key one early (the law rounds down) and its step-`3` cues two early, because its frames from the first step-`3` frame (vsync `76` against retail's `77`) open a vsync ahead: the art commit's pass at vsync `74` (its `"ME"` decode under the shout's polls) costs retail `540` hblanks, so the step-`2` frame runs three vsyncs, and the port prices it `515`, under the span law's edge of `520`, and runs two.
The retail interpreter on that frame's Mednafen RAM image (`battle-cost --frame-image --console-clock --mode irq`) reads its work `411` hblanks with two interrupts (`13.7`) where its neighbour reads `336` with one; the port's work is `402` (`343` on the neighbour), and the polls' share takes both to the cost. Grade `capture`.
Rounded up on the port's own prices (`LEGAIA_DIAG_RING_DRAIN_ROUND_UP`), the cast channels lose more than they gain: `battle_melee_hit_spark`'s core `.998` to `.953`, the steal's `.897` to `.873` (its whole cast `.778` to `.820`), `cort_guilty_cross_mid_cast`'s cast `.913` to `.860`, Gimard's second Tail Fire core `.971` to `.985`, `-0.27` net over the cast states' channels. On the melee the cast already fits a vsync late on the rounded-down law (its offset `-696` samples), so rounding up puts it past the one-vsync reach. The default stays rounded down. Grade `capture`.

**Next step.** A real console's ring (`0x80084098`) with `gp+0x3A8` / `gp+0x3AC`, logged through a full party's strike and a cast's voice, decides both halves. The bodies' share is now priced on the census's linked packets ([the GPU wait on the census's packets](../subsystems/battle-stage-camera.md#the-gpu-wait-on-the-censuss-packets)); the stage, grid and effects are still the host's draws.

### The dance hall's `.988`

**Known.** The beams, shadows, clip phase and camera are retail's ([dance](../subsystems/minigame-dance.md#the-halls-animated-props)). A [film](../tooling/minigame-film.md#what-the-dance-film-pins) of the lamp beams' clip cursors agrees with retail's on every game frame, and the still's seat peaks on the display lag's two passes (`0` / `1` / `2` / `3` / `4` passes back read `.878` / `.916` / `.988` / `.966` / `.904`), so the edges are not the sweep's phase. The rest sits on the beams' edges (mean luma offset `0.6`) and the dancers' outlines ([top band](../tooling/retail-compare.md#the-dance-halls-top-band)). Grade `capture`.

The beams' geometry is retail's on the pass a table keeps. The state's two ordering tables (`ot-raster.py --rule pcsx`) hold a complete older one and a newer one still being built, so neither is the displayed frame's.
The beams are the `POLY_GT4` semi-transparent packets on CLUTs `0x7EC2..0x7EC4`, the hall's clip `2`. The older table is the clip's frame `18` (cursor `288`, one pass back from the RAM's `312`), and the engine seated on that cursor covers the retail beams rasterised alone (the table with and without those CLUTs) on `7420` of their `7807` pixels in the stage's middle, `334` of its own outside them, all on the dither fringe.
The clip's `+0x4C` record has byte `+1` bit 0 clear in RAM, so retail's blender floors the cursor to the frame as the engine does (`PropAnim::pose_key`): cursors `256` to `271` render alike and read `.991`, `272` and on `.954`. Grade `capture`.

On the displayed frame, frame `16` two passes back, `255` of the top band's `474` pixels off by more than `32` sit within two pixels of an engine beam's edge, `110` inside a beam, `82` on retail beam where the engine draws none. No table in the state holds that pass. Grade `capture`.

Two states a pass apart answer the raster. The hall's pass is three vsyncs, and a run from the state that keeps the emulator's state on each of the next six (`autorun_field_walk_film.lua`'s `LEGAIA_SAVE_AT`) shows the table a pass builds drawn into the back buffer in that pass and displayed after the next flip. Rasterised under PCSX-Redux's rule, the table complete two vsyncs in reads a mean error of `4.5` against the buffer its pass drew, and the next pass's `4.0` (the largest channel's difference), so the raster rule and the blend reproduce the GPU's picture on this hall. Grade `capture`.

The state's own complete table does not. Its back buffer (the frame the screen shows next) is that table's picture without the beams: rasterised without the `51` beam packets it reads `6.0` against the buffer, the rest dancer outlines, and with them `10.8`, the buffer holding no beam at all. The beam packets are linked into the table and do not change through the next pass, and the next pass's table draws its own. So a pass can draw its table without the beams it links, and the screen's beam edges are a question of which pass draws them, not of their geometry. Grade `capture`.

The beams are not linked late. A probe on the frame end's `DrawOTag` (`0x80017288`) walks the chain each pass hands the GPU: on the four passes after the state the handed table links `50`, `54`, `53` and `53` beam packets, the counts the table holds once built. The table a pass builds is the one it hands over, beams included, so the engine's same-pass beam draw is retail's. Grade `capture`.

**Next step.** What drew the state's back buffer: neither the state's complete table (its beams and dancer outlines differ) nor any later one. A second capture of the same instant, or a run that traces the pass before the state, says whether that buffer is an older pass's.

### Koru Gigaton Press's arm 4

**Known.** `nilboa_koru_pre_gigaton_press` reads `.981` plain and `.988` on retail's steps, every cue in place; `0x6E` reads `1.000`. What is left is arm 4 under the module's line: `349` retail vsyncs against `297` engine ticks, the line's frames short by the census's per-fight offset times the poll share ([a line's frames](../subsystems/battle-stage-camera.md#a-lines-frames-carry-the-offset)). Every counted term in, the polled-leaf price runs it `318` and Call Wave's arm 2 long ([the ring builds](../subsystems/battle-stage-camera.md#the-ring-builds)). The gold ellipse in the `koru_*_mid_cast` stills is not part of this residue: it is the walk's [floor rings](../tooling/retail-compare.md#a-turning-effect-parts-banks-are-a-clock). Grade `capture`.

The probe-poked stills `koru_pre_*` are Lightning Storm's Done band, a frame the screen shows two passes behind the RAM. The backdrop weight falls through those passes with the latch down, and seated on the weight the screen drew (`1280` against the RAM's `896`) they read `.985` to `.991`. What remained was the case-7 walk back's root (the upper reads `1.000` here, the lower on `cort_evolved_card_pre_doomsday`), and the held pass's walker task, still in the actor pool, names it: the film's pose to the unit, `1.000` on all four ([the walker tasks](../tooling/retail-compare.md#the-walker-tasks-name-the-root)). Grade `capture`.

**Next step.** None of its own: it closes with the [per-fight offset](#the-frame-steps-per-fight-offset).

### The battle camera against retail

**Known.** Ranked by `cast-camera-rank.py` over the strike, arts, Seru and enemy film sets, the residue is pacing, not framing law: where the worst films part, the engine holds retail's pose of the pass before or after to the unit (`kor_shade_pre_fatal_decision`'s `0x6E` chase). What sets the pass is the frame step ([a heavy fight's hit frames](../subsystems/battle-stage-camera.md#a-heavy-fights-hit-frames)) and, in the harness, where a film opens. The player summons, filmed per arm on retail's steps, hold no sustained error over `5` px: what is left there is the exit band's pass a vsync apart ([the image table](../tooling/cast-sequence-oracle.md#a-plain-films-low-arm-can-be-the-recordings)). Grade `capture`.

Ranked again over the strike set (`65` films) the mean sustained error is `0.24` px, every film but `retona_king_frog_strike` (`2.9`) and `jou_nova_v3_strike` (`2.4`) under `1.5`; over the arts set (`22` films) it is `0.74`, Dragon Fangs' super open (`7.3`) and Heaven's Drop at `h6` (`4.9`) the two over `1`, both parting late in a string the step paces. Grade `capture`.

Filmed on retail's own steps and `rand()` words (the strict films), the step is out of the camera and what is left is law. The strike set (`108` films) holds a mean sustained `0.000` px and the arts set (`53`) `0.007`. The enemy casts (`163`) read `0.011` and the Seru (`29`) `0.027`; before the fixes below they read `0.019` and `0.129`. Grade `capture`.

Each fix was a framing order inside a cast module, read from its disassembly:

- PROT 0941's Steal calls case 6 before each arm turns the thief, so a pass frames the heading the pass before left; its `0xFF` arm frames nothing ([its notes](../subsystems/cast-module.md#fourteen-trampoline-arm-bodies)).
- A pass whose last gate returns `0` spends its drift for the whole pass, in the capture band's `0x70` and the summon band's `0x36` (Glare, Dark Typhoon, Big Wave, Lapis Wave, Iota).
- PROT 0917's climb gates on the TR y global, which the walker that lands arm 0's cut has already reset.
- PROT 0903's `0xFF` arm frames case 8 once more.
- Spoon's arm 6 and Nighto's arm 5 build their passing tween over the whole pass's drift.

On those films the strict score gains up to `.052` (`retona_hells_rat_steal` `.933` to `.985`), and none falls. Grade `disassembly` + `capture`.

What is left over `0.1` px:

- `jou_nightmare_forced_fatal_decision` at `1.73` px. Arm 11 frames case 8 (`0x801F8438`) on the pass it stages the victim's reaction (`+0x1DA`, `0x801F83E8`). Retail's TR y heads for about `637` on that pass, the port's for `745`; from the next pass on the two agree within the tween's rounding. Which pose and clip byte case 8 reads before the anim tick commits the reaction is the open part.
- `s9F`'s arm `0xC` row height (TR y `4` units, the mean `+0x3E` over the living monsters, `0x801F7CC4`).
- `s86`'s focus (`4` units).
- `s84`'s yaw ladder, one unit over from arm 7, where the recording's step track and the port's pass part by a vsync.

Grade `capture`.

**Next step.** For Fatal Decision, a RAM read of the victim's `+0x3E` and `+0x1D9` at arm 11's `jal 0x801D5854`, held against the port's view on its tick. The rest is sub-unit.

### Seru arms low on retail's steps

**Known.** Read arm by arm on retail's steps, a few arms of the player Seru set stay low. Ozma's bolt arms 7 to 9 read about `.98` with the `rand()` stream intact.
The bolts of arms 8 and 9 are retail's packet for packet: RAM images of arm 8 (vsyncs `1450`, `1460`, `1480`) read against the engine's primitive census (`LEGAIA_DIAG_BATTLE_PRIMS_TICKS`) pair all `36..39` of each table's bolt packets with none moved on the ticks that table was built on (record 1 of `1460` with ticks `1004..1006`, record 0 with `1008..1010`), so what holds those arms is which pass's ring the paired frame shows, not the ring.
Zenoir's arm 7 (`.931` at its lowest) reads low the same way: paired frames hold the same creature and rays, and the differences run along the rays' edges. It has had no primitive read against a RAM image, so this is a reading of the pictures. Grade `capture`.
Slippery's arm 10 (`.977`) holds retail's `rand()` words, damage and camera; the recording lacks the rain streaks that lean one way, which is PCSX-Redux's shaded-line routine and not the game's ([its notes](../subsystems/cast-module.md#prot-0920-slippery)).
Viguro's arm-12 bolts, the same ribbon call, land stroke for stroke on retail's, pass for pass, leaving one-pixel fringes along each segment. A RAM image of its lowest frame (vsync `1289`) pairs every bolt packet and all `172` of the green streak packets with the census of the paired tick (`1356`) at a median offset under a pixel, none moved, so the arm's residual is below the packet: the rasteriser's edges, not the geometry.
Theeder's first sweep frame, where retail holds a screen-wide wedge ([its notes](../subsystems/cast-module.md#prot-0904-theeder)). The engine's census on the paired tick (`1193` of the `0x82` film) holds arm 11's exit packet, the core alone from the root `(181, 130)` to the rest tip, which stands behind the eye and saturates to `(-1024, 1023)`; its first fan pair comes a tick later (`1194`) and projects through arm 12's framing (root `(162, 98)`). Retail's frame holds that pair through arm 11's view, so the first sweep pass's packet is both a pass early and a view late against the port's.
The disassembly settles which pass draws what. Arm 11's exit pass arms the instant cut to arm 12's framing (`FUN_801D829C`, frame count `1`, at `0x801F7814`) and then calls the fan routine on the rest tip (`0x801F792C`), which finds the count arm 10 zeroed (`0x801F7760`) and draws the core alone; the pass stores the next arm (`0x801F7F04`) and returns, so nothing of arm 12 runs on it. Arm 12's first pass draws the one pair. Both project through `FUN_800195A8`'s `RotTrans` on whatever matrix the GTE holds.
The recording's frames show what that order makes of the cut: the last charge pass (`244`) is on screen at vsyncs `1141` / `1143` in arm 11's close shot, and the next two shots already hold arm 12's scene with the pair; the exit pass's core-alone frame is never captured. Read so, the cut a module arms shows on the following pass's scene, whose packets project through the view the exit pass drew: retail's paired frame is the first sweep pass, the engine's tick (`1193`) the exit pass, whose scene already shows the cut.
Landing Theeder's module shots a pass late in the engine (a trial over every shot of `0x82`) dropped the film `.998` to `.988`, since every other frame of the film pairs on the cut as the engine lands it; the residual is the pairing of that one frame, not the module. Grade `disassembly` + `capture`.
An arm low on the plain seat alone is the recording's pacing, not the director ([the image table](../tooling/cast-sequence-oracle.md#a-plain-films-low-arm-can-be-the-recordings)). Grade `capture`.

The arms that closed are in the settled register ([battle](re-settled-threads/battle.md#threads)) and on the [cast module](../subsystems/cast-module.md#summon-creature-directors) page.

Kemaro's bite (PROT 0918) parts by one pass. On the `0x90` film (retail vsync `2303`, engine tick `2204`, `.977`) the frame that first shows the bite's ring and cross still holds the spear in retail, on its way out of the right edge, and the port's spear is gone; the frame before it, retail's spear stands at rest and the port's has started (`.988`). The arm's close stands at `.999`. Arm 19 is the film's other low run (`.973`). Grade `capture`.

**Next step.** A primitive read of Zenoir's arm 7 against a RAM image. For Kemaro, a `--retail-parts` recording of arm 13: which pass first adds to the spear's node, against the port's first step of it ([where a film leaves retail's words](../tooling/cast-sequence-oracle.md#where-a-plain-film-leaves-retails-words)).

### The party arts' frame cost

**Known.** What is left of the party arts' films (`scripts/ci/film-sets/arts.txt`) is the frame step, and of the step a handful of passes whose price sits within a few hblanks of the `0x2D1` rung, the cost at which a frame takes one more vsync. The terms read off the PCSX-Redux recordings are the polygon base, the close shot's base, the shout's own pass, a voice line's span in passes, where a shout's polls end, an effect's ring builds and a weapon trail's sweep. The census and the span law price them, both on by default (`WorldToggles::battle_poly_frame_cost`, `battle_frame_span_law`), with the arts shout's seek timing (`World::time_arts_voice_seek`). The paragraphs below state each term and what a trial of the alternatives reads.

**Where the films stand.** On the recording's own steps (`--retail-steps`) the arts set reads `.9944` against `.9835` plain, so the step is worth about `.011` of the set's image. The census on retail's trajectory (`film-step-model.py`) reads retail's step on `.988` of the census-priced passes once retail's raw entries over `0x2BC` are scored (`.998` with them left out, which hid the `0x2D1` rung), the grounded table on `.994`. A plain run reads it on `.980` of frames (`film-step-model.py --plain`), and every cue of the set lands, Tri-Somersault's `0x019` and Super Ironhead's `18` included.

Of the `45` plain passes off retail's step, `13` are frames retail runs over `0x2D0` that the census prices under it (Heaven's Drop, Tri-Somersault's one pass at `713`, the Chains' `0x1F` at `719`, the first loaded pass of a seeking shout), `30` are frames retail runs at `676..719` that the census prices `721..750` (Heaven's Drop, the Flying Knees, the Chains' and Tri-Somersault's `0x20`, Dragon Fangs' lone ghost), and two sit on the `0x1FF` rung in the Done band. The over-priced thirty are the HUD an arts frame shows and the fight's own offset.

Two runs of clamped frames are work the census's flat units do not carry; each is priced by a term of its own, on by default. Frost Breath's eight `0x20` passes carry two texture-`1` ring builds at `38928` cycles each, `36` hblanks ([the ring builds](../subsystems/battle-stage-camera.md#the-ring-builds)); Tri-Somersault's slow-motion `0x1E` passes carry Vahn's sixteen-step weapon-trail sweep, sixteen keyframe decodes a frame, `81` to `106` hblanks where the unit priced `43` ([a weapon trail's sweep](../subsystems/battle-stage-camera.md#a-weapon-trails-sweep)). Without the two terms the arts read `.9862`, a plain run's step on `.979` of frames and `56` passes off; with the HUD and the list walk beside them, `.9912`, `.988` and `33`.

Heaven's Drop keeps `16` of them (`13` with the opt-ins): its late `0x20` frames price `20` to `35` over retail's `687..716` through the dead target's sink with the counts and the walk's own cost matching the interpreter's, the leaves' triangle prices over their leaves' ([what the fitted prices trade](../subsystems/battle-stage-camera.md#what-the-fitted-prices-trade)).

The over-priced eight are the HUD an arts frame shows, two plaques where the leaves' intercept holds a strike's: priced, with the actor render's list walk, the arts read `.9878`, a plain run's step agrees on `.985` of frames and `41` passes stay off, but two strike films fall past `.01`, so both terms stay opt-in ([the HUD a frame shows](../subsystems/battle-stage-camera.md#the-hud-a-frame-shows)).

Neither fall is a term priced wrong: Frog's strike sits on the `0x1FF` rung under the second blank's interrupt and agrees with retail's step on more passes with the terms than without, and Neo Grude's frames price over retail's before either term ([the second blank's gap](../subsystems/battle-stage-camera.md#the-second-blanks-gap)). What would let them on is the strikes' per-fight offset, not another term.

No draw term stands behind the worst rows: on the recording's steps Dragon Fangs reads `.997` with its return state at `.995` or over, so neither a separation push (`FUN_80050BB8`) nor a missing effect parts its return from retail's: a plain run's one pass off retail's step is the lone-ghost pass ([the knife edge](../subsystems/battle-stage-camera.md#the-knife-edge-on-retails-own-code)), `716` on retail and `745` on the leaves (`738` with the opt-in terms), on a stretch the fight prices `13` to `22` over retail either side of it, and the clip runs a game tick ahead from there to the Done band; the lowest parts left on those steps are the opening pairs of films that begin inside a shout (Flying Knee's `0x1F`, `.923` over `23` pairs). Grade `capture`.

**The Super Arts' return.** The return state `0x20` of a Super Art opens in slow motion with the ground grid's gate closed and the backdrop pair fading, and a share charged on the backdrop pair's flag charges those frames the grid's walk: `--cd-trace` recordings read them at `2.78` times the leaves' work where every frame that draws the grid reads `3.11`. The share follows the grid's gate ([the backdrop share is the grid's walk](../subsystems/battle-stage-camera.md#the-backdrop-share-is-the-grids-walk)), and Dragon Fangs' return runs its polled passes on retail's lengths: `.939` against `.923`, Heaven's Drop `.987` against `.973`, Super Ironhead `.996` against `.985`. Grade `disassembly` for the gate, `capture` for the ratios and films.

**The base under a close shot.** `battle_jou_party_gala_super_ironhead_super_open` stands with one Theeder alive and costs `442` hblanks a bare `0x1E` frame, where the action-state table's full-party row is `622`. The census counts what the shot links, so it holds this case: the film's frames are off retail's step on `2` of `223`, both within `25` hblanks of an edge.

**An arts shout's own pass.** The commit that issues the shout costs over `0x2D0` itself (Tri-Somersault's `--cd-trace` recording issues `SeekL` inside frames `1509` and `1539`), and the seek timing loads it ([an arts shout's seek](../subsystems/battle-stage-camera.md#an-arts-shouts-read)). On Slash Kick and Sonic Javelin the shout's first polled frame runs `6` and `7` vsyncs on both sides and the next `8`, but on step `3` where retail's runs `4`: retail's commit frame costs over `0x2D0` (Sonic Javelin's `737` on a `--cd-trace` recording, its `CdlSetloc` / `CdlSeekL` interrupts `8` hblanks of it) and the port's `714`. Adding the three interrupts to the cue pass seats retail's step on Sonic Javelin and the film falls `.9664` to `.9506`, so it is not ported. Grade `capture`.

**A polled frame's length.** On retail's trajectory (`--cd-trace` recordings, each engine pass on the recording's step) a fully polled frame that draws the grid costs `3.11` times the leaves' work at the median, `3.08` to `3.16` film by film, and `2.90` times its own cost less the CD interrupt spans on every film. Over those `356` frames the span lands on retail's vsync count for `.86` at a ratio of `3.1` and `.77` at `3.2` (`frame_clock::ARTS_SHOUT_CENSUS_RATIO_MILLI`). A plain run still reads better at `3.2`: with `3.11` the set's mean reads `.9821` (Tornado Flame `-.0196`, Dragon Fangs `-.0104`), so the default stays ([an arts shout's window](../subsystems/battle-stage-camera.md#an-arts-shouts-window)). Grade `capture`.

Each loaded pass is a knife edge at either ratio: Super Ironhead's first shout prices three frames `1565..1581` where `1558` parts six vsyncs from seven, and a frame a vsync long moves every later pass boundary under the line.

**Where a shout's polls end.** The stop watch pauses the drive `13.7` vsyncs and `12` a thousand of the span past the clip's span, counted from its `CdlReadS` (twenty-six shouts of the arts films' `--cd-trace` recordings, spans `44` to `366`), and the read goes out `3.20` vsyncs after the seek on a seeking shout. The port's window ends there, to the hblank, and the pass the `Pause` lands in runs its remaining work at full speed. The image channel pairs on the game clock and does not move (`.9835` against `.9834`); over the films' `65` strike-state segments the port's ticks stand `52` vsyncs from retail's summed film by film, against `123`, and `8936` in all against retail's `8938`. Grade `capture`.

A module line's polled frames take the same share of the CPU as an arts shout's: the polls' share is one law, and the lines differ in the census's work ([the polls' share is one law](../subsystems/battle-stage-camera.md#the-polls-share-is-one-law)).

**What the census missed under the lines.** With the effect nodes' ring builds and the far-arm parts priced, `3.2` times the leaves' work reads the enemy lines' fully polled spans on retail's count for `.634` of `6200` frames against `.432` ([the ring builds](../subsystems/battle-stage-camera.md#the-ring-builds)). Filmed, the builds and far-arm terms move the four sets by `-.0056` summed over `226` films, and with the polled-leaf price Call Wave's arm 3 falls (`-.046` lone target), its image following the pass the line ends on: the line's end to the pass is what the terms wait on. Grade `capture`.

**The base is the polygons a shot links.** On the arts and strike films retail's unloaded frames read `35 + .181` a linked polygon (rms `39` hblanks, the step right on `.93` of frames held out by film) against the table's rms `84` and `.76`, and the enemy casts' Done-band settles run from `300` to `688` on a full party along the same line. Body triangles, their on-screen share and the ground grid's drawn cells, the counts the world holds, do not predict the linked count held out by film ([the step agreement table](../tooling/cast-sequence-oracle.md#the-step-agreement-table)).

The polygon pricing is the [census](../subsystems/battle-stage-camera.md#the-census), on by default on both hosts.

**A voice line's span in passes.** A frame under the polls runs `6` to `9` vsyncs on the recordings and `5` with the span law off, so with it off Tornado Flame's `357`-vsync line covers about `50` of retail's passes and `70` of the port's: its return state `0x20` runs on under the polls and reads `.795`, and the *HYPER ARTS!!* banner, timed on vsyncs, outlasts retail's against the action. The [span law](../subsystems/battle-stage-camera.md#a-frames-span) prices the span and is on by default.

Counting the span in passes off the table's work (each loaded pass draining the line by the vsyncs retail's frame would run) reads the enemy sample's step agreement `.860` against `.817` without it, and its films `.9388` against `.9417`: the table's work is too far from a frame's own, and Aluru Cannon's `0x2B`, loaded through all of retail's `317` vsyncs, runs out of line early. What holds is the narrow case: the same count read only at the Done band ([a spent voice line loads no Done-band frame](../subsystems/battle-stage-camera.md#a-voice-line-loads-no-done-band-frame)).

Tri-Somersault's cue `0x019` stands between cursors `186` and `192` of the Somersault clip, a `6`-tick window that retail reaches one pass after the first lone ghost because the frame after that ghost runs step `3` (cursor `+18`, not `+24`). The port runs that frame on step `3` and the film plays all `28` cues. Grade `capture`.

**Next step.** The HUD an arts frame shows and the actor render's list walk are priced and opt-in, because two strike films fall with them on; what would let them on is the strikes' [per-fight offset](#the-frame-steps-per-fight-offset), not another term. The passes left after that are knife edges with no term of their own.

### The ME reader's rate on a console's timing

**Known.** The battle frame clock prices an art commit's `"ME"` decode (`FUN_8002B28C`) by the battle CD timing (`frame_clock::me_decode_steps_work`). On PCSX-Redux's it is `2.275` cycles an instruction, the retail interpreter's clock over every `readef.DAT` entry and within `2%` of seven breakpoint-traced calls in the battle-end films. On a console's and Mednafen's it is `1.165` (`ME_DECODE_CONSOLE_CYCLES_PER_STEP_MILLI`), and the results sequencer's two heavy-pass terms are not priced there.

The two emulators part on the CPU, not on the CD, the DMA or the interrupts. PCSX-Redux's interpreter charges two cycles an instruction and one a data access whatever the region. Mednafen (`1.29.0`, `psx/cpu.cpp`, `psx/psx.cpp`) runs code out of the R3000's 4 KiB instruction cache at one cycle an issued instruction, charges a line fill on a miss, overlaps a main-RAM load with the instructions after it until one reads its register, and charges nothing for a scratchpad load or a store. The reader's loop fits in the cache and its codec works out of the scratchpad, so it runs near one cycle an instruction there.

The retail interpreter's console clock (`psx_retail_exec::console_clock`) follows that model; over every `readef.DAT` entry it reads the reader at `1.153` to `1.186` cycles an instruction (`retail-exec`'s `the_archive_reader_costs_its_console_cycles`).

The Mednafen recordings of the victory load-hold measurement (`evil_medallion_rage_battle` and `player_steal_skeleton_pre` played to the battle's end, the frame-cost ring per frame) show a decode pass as the commit frame's cost over the steady frames around it:

| Recording, vsync | Stream | Instructions | Commit / around | Over | At `1.165` |
|---|---|---|---|---|---|
| Rage, `9098` | `0x22` | `171779` | `716` / `612` | `104` | `93` |
| steal, `128936` | `0x19` | `115377` | `484` / `410` | `73` | `62` |
| steal, `129047` | `0x19` | `115377` | `496` / `402` | `94` | `62` |
| steal, `128967` | `0x27` | `111462` | `541` / `431` | `110` | `60` |
| steal, `129078` | `0x27` | `111462` | `543` / `445` | `98` | `60` |

Every pass sits over the modelled decode, by `11` to `50` hblanks, and the decode is not what parts them. Seated in the interpreter, Rage's commit pass costs `709` hblanks on the console clock with its interrupts in, against the `716` recorded: the longer pass reaches one more vertical blank, eighteen hblanks on Mednafen. The steal's first `0x19` commit issues a shout and costs `441` there against the `484` recorded, the clip's polls opening inside it; its first `0x27` runs under those polls whole, `411` against `541` ([the console's clock](../subsystems/battle-stage-camera.md#the-consoles-clock)). Grade `capture` for the passes, the emulator's source for the model.

A shout's commands load its own pass from its seek's end, and the port times them there ([the console's clock](../subsystems/battle-stage-camera.md#the-consoles-clock)). What stays open is a real console's rate.

**Next step.** A real console's commit pass, as for [its frame cost](#a-real-consoles-frame-cost).

### A summon's opening on Mednafen

**Known.** Priced on a seeking drive, the side-band stage drops `-1` to `5` vsyncs past the module's arm 1 on Orb, Theeder, Nighto and Swordie, where retail drops it `-1` to `9` past ([the side-band token](../subsystems/cast-module.md#the-side-band-token)). What is left is the frame step of state `0x34`, off by one rung in opposite directions on `theeder_summon_mid_cast` and `nighto_summon_mid_cast`, so no one scale of the price fixes both. Grade `capture`.

**Next step.** Seat a frame of each recording's `0x34` in the retail interpreter (`retail-exec battle-cost --frame-image --console-clock`, [a Mednafen frame in the interpreter](../tooling/retail-frame-cost.md#a-mednafen-frame-in-the-interpreter)) and set its parts against the engine's census of the same frame.

### The battle opening's rand order

**Known.** Three parts of the order come from the disassembly, and the engine runs them (`WorldToggles::battle_opening_rand_order`, on):

- the stage loader `FUN_800513F0` runs on the frame driver's first pass at entry counter `0x84` or more (`sltiu v0,a0,0x84` at `0x80046F04`, `jal 0x800513f0` at `0x80046F74`), behind that pass's discarded draw (`0x80046D2C`), so the idle phases and the formation roll take the words after every opening pass's discard;
- the initiative seeder `FUN_801DA780` runs from the flow's round start (state `0x14`, `jal 0x801da780` at `0x801D0ED8`), behind the sweep and the name hold, not at battle entry;
- a back attack's round starts on the pass its intro timer expires (state `0x0B`'s `ctx[+0x290] == 1` arm, `0x801D0E78..0x801D0E8C`), where a plain open stores `0x14` and seeds a pass later.

How many discards precede the loader is the step of the sweep's first pass: `5` on a step of `1`, `4` on `2`, `2` on `4` (`entry_stage_load_pass`). That step is the one the intro's completion frame leaves in `0x1F800393`. The intro tick stores mode `0x14` on that frame and, for a sound set of `0` or more, attaches the bundle its phase 2 read (`FUN_8001E54C(5, ..)` and `FUN_80026478`, `0x801CF8FC..0x801CF930`); the game-mode transition `FUN_80016230` then zeroes the cost ring and leaves the step byte alone. The attach walks the bundle's chunk chain and copies its header and score chunks a byte at a time (`FUN_8001A8B0`, six instructions and two accesses a byte, `14` PCSX-Redux cycles), and the bodies go to the SPU by DMA.
On the retail interpreter (`crates/retail-exec`, resumed from `noaru_field_card_walk` on its walked pad), the completion frame of the `noaru` random fight reads `224` hblanks: `126.9` in the completion arm, `117.2` of them the copies of bundle `0x36F`'s `17964` header and score bytes, and the rest the intro's own work, as its last whole frame reads `108`. PCSX-Redux reads `233` and `110`. Grade `disassembly` + `capture`.

The tile shatter's own work on that frame is its records. Every frame the tile tick `FUN_801D0D24` walks all `256` records through `FUN_801D0E54`, which returns at once for a record whose progress `+0x00` has reached `0x1000` (`slti v0,v0,0x1000` at `0x801D0E84`) and otherwise builds a ten-primitive object and hands it to the dispatcher `FUN_80043390`.
On the retail interpreter (the walked `noaru` fight) a drawn record costs `2343..2350` PCSX-Redux cycles on every step-`1` frame (`1013` the build, `1336` the dispatch) and a retired one `48`; every step-`1` intro frame less its records reads `53.7..54.9` hblanks.
Which records still draw is the seeder's delays: a record starts on the first clock past `delay / 60` and retires `64` clock units later, and the completion arm runs on the first frame whose clock is past `DAT_801D2458` (`slt` at `0x801CF8C8`), clock `133` on the shatter's step-`1` tail.
Replayed off the seeder's stream word (`0xF811322C`), the kernel's walk draws `35` records at clock `133`, the interpreter's count, and on retail's own clock sequence its last dozen frames' counts match as well. Grade `disassembly` + `capture`.

The engine prices the frame as the attach (`frame_clock::battle_bundle_attach_cost`, the copied bytes of each battle bundle pinned against the disc) plus the intro's own work: for the shatter its base, its records at the emitter's cost and the vblank interrupt the frame spans (`frame_clock::shatter_completion_work`, the drawn count from `battle_intro_tiles::shatter_live_at_completion` off `BattleState::intro_rand_state`), for the spin-up a capture constant (`frame_clock::intro_completion_work`). It opens the sweep on the step the frame reads (`World::seat_opening_first_step`):

| Entry | Intro style | Bundle | Retail frame | Engine price | First step |
|---|---|---|---|---|---|
| `rim_elm_queen_bee_battle` | tile shatter, sub-style `2` (`96` records) | `0x36F + 4` | `437` | `394` | `2` |
| `vozz_genesis_tree_songi` | spin-up | `0x370` | the clamp | `753` | `4` |
| `noaru_field_card_walk` (random fight) | tile shatter, sub-style `0` (`35` records) | `0x36F` | `233` | `236` | `1` |
| `karisto_fight` (random fight) | tile shatter | `0x36F` | `237`, `238` | by its records | `1` |
| a `map01` random fight | tile shatter | `0x36F` | `239` | by its records | `1` |

With the step and the three parts in, the Queen Bee's `--rand-callers` recording draws site for site from the species order (vsync `233`) through the round start (`545`) and its first round's picks to vsync `615` (`167` draws, `9` with the parts lowered), where a later, unrelated draw parts; the walk film's rand ratchet reads `8` of `10` (`4`). The `noaru` fight deals its five discards, the loader's five words and the round start's three initiative rolls to retail's sites, in retail's order. The opening's passes are priced by `World::stage_pass_frame_cost`, and the passes from the loader to the round start match retail's count on all three. Grade `disassembly` + `capture`.

**Residuals.**

- The Queen Bee's completion frame reads `43` hblanks over its price (`437` against `394`), and most of it is one interrupt. A PCSX-Redux profile (`autorun_field_frame_profile.lua` on `FUN_801CF5BC`, `FUN_801D0D24`, `FUN_8001E54C` and `FUN_80026478`) puts `39.8` hblanks of that frame in the exception handler, `37.3` of them in one vblank: the first after the attach, whose sequencer tick plays the new score's opening events, where an ordinary vblank takes `12` and a shatter frame under `263` takes none. The attach itself is `223.7` of its own work against `220` priced, and the shatter `163` beside `9` for the frame around it. The step holds either way: `394` and `437` both read `2`. Grade `capture`.
- The spin-up's work is measured, not priced: `575` (Songi alone, whose frame clamps). So are the scatter's (`464`, `512` and `589` by sub-style), the curtain's (`202`) and the swirl's (the ring's clamp), on one walked `map03` fight whose init was handed another first monster: they open the fight on steps `3`, `2` and `4`. Grade `capture` (poked input).
- A shatter fight whose records keep the frame past the `0xF0` rung opens on step `2`, as retail's would: sub-style `0`'s delays run to `rand() % 5000`, so a fight with many late-starting records draws more than the walked fights' `35`. Sub-style `1` (`rand() % 4000`) retires every record by clock `131` and prices `71` with the attach beside it.
- The Queen Bee's sound set is `4`: its ambush record, `town0c` `P1[21]`, runs `35 04 00 07` (op `0x35` sub-op `7`, the set's only script writer, `0x801E01DC..0x801E0208`) and then `50 00` and `3E FF 03`, and the intro's phase 2 reads the set after it. The library's in-battle `battle_town01_queen_bee_strike` holds `0` because it is another path to the same monsters: a `town01` region row the battle harvest forced (`autorun_battle_harvest.lua` `LEGAIA_WANT`), on which no record ran after the scene entry zeroed the set (`0x8003B4F8`). Grade `disassembly`.
- `vozz_genesis_tree_songi` draws site for site from the trigger through its round start: an op-`3E` entry stores mode `8` on the frame after its arm, as a walked roll does, since the arm only points the SYSTEM entity at the row and the entity SM's state-`1` arm stores the mode (`0x801DA724`), and the field walks its lists on that frame (the Genesis tree's ambient emitter draws its `84` words at vsync `1852..1854`). The engine takes that lead for an op-`3E` entry and runs the field's lists through it (`EncounterState::scripted_store_lead`, `World::battle_intro_owns_frame`). Grade `disassembly` + `capture`.
- With the load pauses kept the fight stands on the battle load as retail's does, `37` vsyncs ahead of the first pass and `95` to `125` inside the stage loader's ([the battle load](../subsystems/battle-stage-camera.md#the-battle-load)), within `5` vsyncs of six filmed entries. The party's assembly is a count of its members, not a decode of their own files. Grade `capture`.

**Next step.** A PCSX-Redux profile of Songi's spin-up emitter `FUN_801D0370` (`autorun_field_frame_profile.lua`), to price its frame from its particles.

Answered questions: [settled battle / arts / level-up](re-settled-threads/battle.md), [settled rendering / camera](re-settled-threads/rendering-camera.md), [settled world map](re-settled-threads/world-map.md); falsified readings: [battle](re-do-not-re-walk.md#battle--arts--level-up), [rendering / camera](re-do-not-re-walk.md#rendering--camera).

## Audio / BGM

| Thread | Status | What is known | What would close it |
|---|---|---|---|
| Why does Theeder's score not subtract out of its recording? | open (narrowed) | One held note of the score is keyed a vsync late against the notes keyed before and after it. Lost sequencer calcs cannot do that: a loss holds every later event alike, so it never shortens the gap between two notes. Grade `disassembly` + `capture`. | What holds one key-on a vsync with the score's clock unchanged, since neither a lost calc nor an accumulator writer known to run off the lock can: a mednafen state ahead of the cast, run with that voice's KON and KOFF bits watched ([write-up](#why-does-theeders-score-not-subtract-out-of-its-recording)). |

Answered questions: [settled audio](re-settled-threads/audio.md); falsified readings: [audio / sound driver](re-do-not-re-walk.md#audio--sound-driver).

### Why does Theeder's score not subtract out of its recording?

**Known.** `theeder_summon_mid_cast` reads `0.71` on the [cast channel](../subsystems/audio.md#the-cast-channel)
with the state's [Monaural](../subsystems/audio.md#the-monaural-states) seated and its cast offset free
to a frame step. What is left is the score's held notes, not its keying and not its sound:

- The score keys alike from its top: `seq-differential` on track `2013` reads `3354` of `3354`
  key-ons with `key 0`.
- Band by band (30 Hz to 22 kHz, octaves) the track render's level is the recording's within `1` dB
  over the first four seconds, so no part of the spectrum is missing.
- Split note by note (`audio-note-fit.py`), every note keyed after the state fits at offset `0`, and
  the gain of each falls from `1.0` to `0.55` from `2.1` to `2.9` s - the duck's `161 / 215` through
  the square taper. Two notes held from before the state, on tone `0x8008`, are what the whole-mix
  correlation loses: re-phasing those two alone lifts the first four seconds from `0.61` to `0.88`.
- At the state's own instant the port's voice for one of them (pitch `0x3AB`) stands six ADPCM blocks
  past the state's - one vsync at its pitch, `91` vsyncs after its key-on - while two others on the
  same tone keyed `151` and `69` vsyncs back stand where retail's do.

So retail keyed one note of that score a vsync later than a run from the top does.

**Tried and ruled out.** Standing the held
notes on the state's SPU instead (decoder, pitch counter, envelope, one vsync short of the match for
the port's KON lead) moves the cast row to `0.79` but costs the clean track rows a little, and it is
not kept. Three readings are ruled out. The tone's loop hiding a vsync on the other two: the pad
(`0x8008`, loop at `0x8038`) loops `666` blocks (`18648` samples) and a vsync moves its voices
`75`, `113` and `169` samples at pitches `0x1A2`, `0x272` and `0x3AB`, so a one-vsync shift shows
on every voice (read off the state's SPU RAM and voice registers). The silent history's phase: seated on the state's index,
the keying differential reads no `key` or `voice` row on `2013` and the cast row does not move. A
parked KON: the KON path never defers ([a key-on is never deferred](../subsystems/audio.md#a-key-on-is-never-deferred)).

**The measured mechanism.** Watched over this cast, the calc is not once a vsync: mednafen loses two of `1079`, the vsyncs
whose vblank lands inside the drainer's cue key-on, which holds the calc's lock
([settled](re-settled-threads/audio.md#does-the-scores-calc-run-once-a-vsync-across-a-summon)). A
lost calc delays every later event and the flush of the notes staged the vsync before it, so a
loss between that note's key-on and its flush keys it a vsync late, as measured. What does not
fit yet is the note keyed `151` vsyncs back standing on time, which a loss after it would put a
vsync early against the render's alignment on the state's wait. The duck's re-volume is ruled
out (`seq-differential --duck` keys `2013` alike under any ramp), and so is cue contention for
the voices (the seated `--cues` run keys `2013` alike). A PCSX-Redux Theeder cast (`0x82` from
`party_basic_attack_vs_gobu_gobu`, `cast-sequence.py --calc-clock`) enters `FUN_80062F98` once a
vsync across `1451` vsyncs, which the lock does not contradict: a locked call is entered and returns
at its first branch.

On PCSX-Redux's clock the cast loses no calc. `theeder_pre_cast_vs_gobu_gobu` (that cast, saved
`248` vsyncs before it begins) run under `--calc-clock`, which reads the lock word and the flush
index at every calc entry, enters all `1451` calcs with the lock clear and steps the flush index
once a calc. Its `22` cue key-ons hold the lock `1628` to `5421` cycles each, and the nearest one
lets it go `41606` cycles (about `19` hblanks) before a vblank. So which drains straddle is the
emulated machine's frame cost to within a few hblanks: two of nine on mednafen, none on the
emulator whose cost scale the frame-cost model takes. The port's calc never skips, which is what
that scale measures; a model of the straddle would have to place each drain inside its frame
finer than any frame-cost model does. Grade `capture`.

**A lost calc is not what moved that note.** The calc flushes at its head, before any score
event (`jal 0x80065bac` at `0x80062FDC`), and each sequence's wait moves by a fixed tick a call
(`FUN_800639A0`, `+0x90` against `+0x54`), so a skipped calc is never made up: it holds the flush it
skipped and every later event by one vsync alike. Losses therefore only ever lengthen the time between
two notes of the score, whatever the render's alignment. The three notes on tone `0x8008` were keyed
`151`, `91` and `69` vsyncs before the state by the render. In the state the gap between the first two
reads `61` vsyncs and the gap between the last two `21`. One loss between the first two explains the
`61`, but no loss shortens `22` to `21`. The middle note was keyed late on its own, and the score's
clock did not move with it. The release path is not the race either: `FUN_800653C8` takes the calc's
lock (`0x800653D4..0x800653F0`) around its key-off `FUN_80067480`, whose read-modify-write of the
key-on accumulator (`0x80067504..0x80067544`) would otherwise put a flushed note back for the next
flush. Grade `disassembly` for the clock, `capture` for the gaps.

**No writer races the flush in a battle.** Every routine that read-modify-writes the key-on
accumulator `0x801CDB48` runs under the calc's lock or inside the calc: the cue key-on `FUN_80065034`
(holding it from `0x800650A4`) and its two calls, `FUN_80066F4C` and the note-on `FUN_80067550`; the
release `FUN_800653C8`; and the sequencer's note-on `FUN_80066308` and the key-offs it reaches through
`FUN_8006688C` and `FUN_800684CC`, all called from `FUN_80062F98`. The two that take no lock from the
main loop are `SsSeqClose` (`FUN_80061D18`, which keys off through `FUN_800684CC`) and the all-voice
reset `FUN_80064BD0` (from the executable reload `FUN_80017714` and the field overlays' dialogue
paths), and neither runs across a cast whose score plays on. `FUN_8006688C` has two more callers that
no static call reaches: the note callback `FUN_80061B24` (installed at `_DAT_801CD220` by
`FUN_80026234`) and the selector-`0x21` key-off `FUN_80066AC4`; neither is shown to run off the lock.
So no writer known to run off the lock can put the flushed note back. Grade `disassembly`.

**Next step.** A state from the mednafen battle that leads into `theeder_summon_mid_cast`, run with
that voice's KON and KOFF bits and its envelope watched per vsync: whether its note keyed once a vsync
late or keyed on time and keyed again (a re-key looks the same at the state). The library holds no
state of that fight before the cast.

## Title / boot / overlays

No open threads. Answered questions: [settled title / boot / overlays](re-settled-threads/title-boot-overlays.md); falsified readings: [title / boot / overlays](re-do-not-re-walk.md#title--boot--overlays), [no overlay function lives below `0x801CE818`](re-do-not-re-walk.md#no-overlay-function-lives-below-0x801ce818).

## Containers / data blobs

No open threads. Answered questions: [settled measurement + corpus](re-settled-threads/measurement-corpus.md), [settled animation](re-settled-threads/animation.md); falsified readings: [containers / placeholder slots](re-do-not-re-walk.md#containers--placeholder-slots).

## Measurement + tooling

One live hunt, and it is about the instruments rather than the game: a capture-graded
claim is only as good as the save state it was measured on.

| Thread | Status | What is known | What would close it |
|---|---|---|---|
| Which save-state library entries still hold a patched executable? | open (narrowed) - audited and tagged; the rest need human play | A state made on a patched disc keeps that build's `SCUS_942.54` in RAM forever. `patch_taint_audit.py` tags each state's `resident_patch`; the S1..S5 anchors, `first_town_interactive` and `teien_field_run` are re-shot retail ([taint](../tooling/pcsx-redux-automation.md#patched-disc-taint)). Grade `capture`. | Re-shooting the [family table](../tooling/pcsx-redux-automation.md#resident-patch-families-in-the-save-state-library)'s states on an unpatched image closes it: `rikuroa_*`, `dolk2_market_noa`, `minigame_*_pcsx`, `cort_evolved_*`, `battle_gaza2_*` with `gaza2_pre_neo_star_slash`, and mednafen's `overworld_battle_bg_angle_*`. |

Answered questions: [settled measurement + corpus](re-settled-threads/measurement-corpus.md); falsified readings: [measurement readings](re-do-not-re-walk.md#measurement-readings).

## Adding a thread

A thread belongs here when:

1. There is something *specific* that would close it - a probe to run, a dump to read, a function to port. "Generally understand X better" is not closable; skip.
2. The next step is non-obvious from the code or git log. If `grep` would surface it, no row needed.
3. The detail lives elsewhere (a docs page, a disassembly dump). The row is the pointer, not the analysis.

A row states three things plainly: the question, what is known with the grade of the evidence behind it, and the next step. A row with no next step is not a live hunt; a measurement with no question belongs on the page of the subsystem it measures.

When the thread closes, move its answer to the matching area of [`re-settled-threads.md`](re-settled-threads.md) with an evidence grade, move any reading it disproved to [`re-do-not-re-walk.md`](re-do-not-re-walk.md) with its reasoning, and delete the row here. Do not leave a "closed here" note behind: this page lists live hunts only.

## Related pages

- [`re-settled-threads.md`](re-settled-threads.md) - the answered questions, each with an evidence grade. Check here before opening a hunt.
- [`re-do-not-re-walk.md`](re-do-not-re-walk.md) - the falsified hypotheses, reasoning intact.
- [`docs/tooling/port-catalog.md`](../tooling/port-catalog.md) - per-function dumped x documented x ported x ignored axes. `port-catalog.py --missing-ports` is the function-level companion to this page's question-level index.
- [`docs/reference/functions.md`](functions.md) - canonical function directory; the place to learn what a `FUN_<addr>` mentioned in a row does.
- [`scripts/ci/port-catalog-ignore.toml`](../../scripts/ci/port-catalog-ignore.toml) - addresses explicitly *not* worth investigating (statically-linked PsyQ infra). Disjoint from this page.
- [`docs/tooling/worklist-classification.md`](../tooling/worklist-classification.md) - classifies each `--missing-ports` row by whether it is a portable function entry at all. `INTERIOR`, `SHARED_TAIL`, `DUPLICATE` and `VA_ALIASED` rows are not work.
- [`docs/tooling/call-target-integrity.md`](../tooling/call-target-integrity.md) - why a decoded `jal` target is a property of the bytes, not the load base, and the one dump window whose targets are therefore untrustworthy.
- [`docs/subsystems/vm-inventory.md`](../subsystems/vm-inventory.md) - every VM-shaped subsystem with its op space, port status and whether anything live calls the port.
- [`docs/tooling/ghidra.md` § decompiler artifacts](../tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims) - the C-rendering artifacts that have each put a false claim into these docs.
