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
| Does a placed object take a press from the person its box covers? | open (disassembly read, no capture) | Read plainly, the button probe posts the touch to the last actor its point boxes, so a solid object later in the list takes it from a person; the port answers with the person. Grade `disassembly`, no capture. | A walked retail press whose probe point boxes a touch-class person and a solid, awake object of the other class ([write-up](#the-press-and-the-object-behind-it)). |

Answered questions: [settled field / locomotion](re-settled-threads/field.md), [settled text / dialog](re-settled-threads/text-dialog.md); falsified readings: [field / locomotion](re-do-not-re-walk.md#field--locomotion), [menus / UI](re-do-not-re-walk.md#menus--ui).

### The press and the object behind it

**Known.** The button probe `FUN_801CF9F4` stores every actor its point boxes in the player's `+0x98`, whatever the actor's class (`0x801CFB40`), and returns bit `1` when any boxed actor is of the touch class (`+0x10 & 0x40020000`). Its caller posts the touch on bit `1`, to the link (`0x801D085C..0x801D086C`). Read plainly, a solid placed object standing later in the list than a person takes the post from them when one probe point boxes both. The port answers with the person. Grade `disassembly`.

**Tried and ruled out.** No capture shows it happen, and three places that looked like cases are not. A walk of every scene's placements finds three people a solid object shadows from every standing spot: `jagaroom` `P1[17]` and `koin3` `P1[6]` / `P1[10]`, each on an object's own footprint. On retail the `koin3` pair are the dance hall's podium dancers, their podiums solid, awake and of the other class in the actor list (`0x08008880` at `(6400, 12800)` and `(5888, 12800)`), and fenced.
A pad-only walk toward `P1[6]` from the south stops at `(6438, 12974)`, short of any spot whose probe point reaches the dancer's box.
`jagaroom` `P1[17]` stands in a part of the scene the `jagaroom_field_door_hop` entry does not connect to. The Gold Card guard `koin3` `P1[2]`, whom the entrance door's box covers from the south-east, answers a walked press at `(6126, 12134)` facing Z-; the door there is open and carries the exempt bit (`0x08008881`), so the probe passes it over and the press says nothing about the rule.

**Next step.** A press, walked and not poked (a poked player leaves every actor asleep behind the cull bit), at a spot where the probe point is inside both a talk placement's box and the box of an object whose `+0x10 & 3` is clear: `autorun_walk_route.lua` with `LEGAIA_PRESS_LOG=1` logs the link and the linked actor's words every vsync. `balden` `P1[53]` and `taiku` `P1[10]` are the candidates the placement walk names.

## Battle / rendering

Most live hunts in this area are about pacing rather than law: the port's battle frames carry retail's poses, and what parts a film from its recording is which vsync a pass lands on. That is the frame step, the count of vsyncs a battle frame takes, which follows from the frame's own cost. A row's write-up below the table holds the measurements.

| Thread | Status | What is known | What would close it |
|---|---|---|---|
| Why do a few strikes and casts fall under the measured frame step? | open (measured) | On the step's edge the residue is a per-fight offset in the frame's price that no census count reads: the fitted prices stand over retail's on triangles and under on quads. Grade `capture`. | A per-unit price that holds on a fight off the average mix ([write-up](#the-frame-steps-per-fight-offset)). |
| What holds the party arts' films under retail's? | open (narrowed to knife edges on the `0x2D1` rung) | The step agrees with retail's on `.983` of the arts films' frames and every cue lands; `45` passes of `2698` are off, most within `25` hblanks of the edge, and `33` with the HUD and list-walk opt-ins. Grade `capture`. | The strikes' per-fight offset, which keeps the two opt-in terms off ([write-up](#the-party-arts-frame-cost)). |
| What does a party member's clip morph blend? | open (measured) | A party art's entry names clip-morph lanes as a monster's does (Noa's chain entry two lanes of `130` vertices; Gala's Chain, Super Ironhead and Heaven's Drop one of `38`); the engine parses lanes out of the monster archive alone, so it neither draws nor prices a party member's. Grade `disassembly` + `capture`. | The lanes' source in the player battle files, parsed and drawn ([write-up](#a-party-members-clip-morph)). |
| What sets the interrupt time a battle frame takes? | open (measured) | A ring entry runs over the interpreter's interrupt-free work by a level and a step at each vertical blank (`252` and `514` hblanks in, eleven and thirteen wide), and the level moves by fight; the frames that sit on a rung are decided inside that spread. Grade `capture`. | The blank handler's own cycles per exception, traced through a strike ([write-up](#a-battle-frames-interrupt-time)). |
| What does a full party cost a summon arm? | open (narrowed) | Full-party recordings read some arms under the clamp `14`..`135` hblanks dearer than the lone caster's and others the same; the term is not priced. Grade `capture`. | The unit that tells the dearer arms apart, read off a full-party state of one ([write-up](#a-full-partys-cost-on-a-summon-arm)). |
| What does a real console's frame cost read? | partial (measured) | The GPU half is modelled with no free constant and the CD half is PCSX-Redux's response time; the instruction cost differs between the two emulators. Grade `capture`. | A real console's frame ring in a full party's strike and a cast's voice ([write-up](#a-real-consoles-frame-cost)). |
| What is left of `minigame_dance_retail_go_out`'s `.988`? | open (narrowed to the beams' geometry) | The beams' clip cursors agree with retail's on every game frame, so the residue on their edges is not the sweep's phase. Grade `capture`. | The beams' vertices against a rasterised retail beam ([write-up](#the-dance-halls-988)). |
| What is left of Koru's Gigaton Press film? | open (narrowed to the frame span) | Every cue is in place and `0x6E` reads `1.000`; arm 4 under the module's line runs `297` engine ticks against `349` retail vsyncs. Grade `capture`. | The per-fight offset of the first row, which the line's frames carry ([write-up](#koru-gigaton-presss-arm-4)). |
| What is left of the battle camera against retail? | open (measured) | The residue is pacing, not framing law: where the worst films part, the engine holds retail's pose of the pass before or after to the unit. Grade `capture`. | The frame-cost rows above; no director is open ([write-up](#the-battle-camera-against-retail)). |
| What holds Seru arms low on every film seat? | open (narrowed) | Three arms read low on retail's steps: Terra's arm 10, Ozma's arms 7 to 9 and Theeder's first sweep frame. Grade `capture`. | A part-for-part read of each arm against a `--retail-parts` recording ([write-up](#seru-arms-low-on-retails-steps)). |
| Where do the near-camera ghosts of two overworld strikes stand? | open (narrowed) | The walked-back yaw is settled; on Lip Kid and Death Wings the near ghost's placement is off by the eye's position, not its yaw. Grade `capture`. | The displayed pass's eye, read off a film from a pre-strike state of the same fight ([write-up](#a-walked-back-pose-about-twenty-units-of-yaw-off)). |

### The frame step's per-fight offset

**Known.** Medusa's strike, Windhash, Spoon's Hyper Heal and Moldy Worm's strike read lower once the ring feeds ordinary frames: on Medusa a party member mid-fade near the lens moves the replay's gate, on Moldy Worm and Devil Pump a bearing unit. Death Trigger parks in `0x19` under the capture's seats.

On the step's edge (Neo Grude, King Frog, Mush Mush) the residue is a per-fight offset that no count reads: on the census's pricing it is the price ([a fight's offset](../subsystems/battle-stage-camera.md#a-fights-offset-is-the-price)), the fit's triangles priced over their leaves and its quads under ([what the fitted prices trade](../subsystems/battle-stage-camera.md#what-the-fitted-prices-trade)). Grade `capture`.

**Next step.** A price that holds on a fight off the average mix. Neither grounded primitive price is that on its own: priced at the interpreter's class means or leaf by leaf, the films' per-fight offsets read wider than on the fitted prices, because the fit's terms stand in for each other. The terms would have to be re-grounded together, each against the interpreter's own part of the same frame (`retail-exec battle-cost --mode parts`), and the offsets of Neo Grude, King Frog and Mush Mush read on the result.

### A party member's clip morph

**Known.** The per-actor draw runs the morph's blend and restore over a party member's lanes as it does over a monster's (`retail-exec battle-cost --mode drawctx`, the `mlanes` / `mverts` columns on seats under `3`): Noa's chain entry two lanes of `130` vertices, Gala's Chain, Super Ironhead and Heaven's Drop one of `38`. The engine parses the lanes out of the monster archive alone, so a party member's are neither drawn nor priced: `10.8` hblanks of Noa's frames and `3.3` of Gala's on [the grounded table](../subsystems/battle-stage-camera.md#the-grounded-table). Grade `disassembly` + `capture`.

**Next step.** Find the lanes' source in the player battle files, parse and draw them, and count them in the census.

### A battle frame's interrupt time

**Known.** A ring entry runs over the retail interpreter's interrupt-free work by a level and a step at each vertical blank, `252` and `514` hblanks in, eleven and thirteen wide. The level moves: `18` on Frog's fight, `20` to `24` on the arts and casts, `28` through a Done band's side-band read, and inside a strike one frame in four or five takes `13` to `18` more ([the grounded table](../subsystems/battle-stage-camera.md#the-grounded-table)). The frames that sit on a rung (Frog's on the second blank, Neo Grude's and King Frog's on `0x2D0`) are decided inside that spread, which is what keeps the grounded table opt-in. Grade `capture`.

**Next step.** Trace the blank handler's cycles per exception through a strike and name what each level carries.

### A full party's cost on a summon arm

**Known.** Six full-party recordings set against the lone caster's read the same on every clamped arm and `14`..`25` hblanks dearer on some arms under the clamp, `29`..`135` on four (Barra's arms 3 and 4 in both fights, Gimard's arm 6, Iota's arm 3), nothing on others (Zenoir's edge arm 7) ([the arm step table](../subsystems/battle-stage-camera.md#what-the-arm-step-table-is)). The engine hides all three members through the band, so the members it draws do not tell the arms apart; the term is not priced. An arm a longer fight runs past the lone recording's length also runs its tail on the closing frame's row (Gimard's arm 12). Grade `capture`.

**Next step.** Run one of the four dear arms from a full-party state and from the lone caster's (`retail-exec battle-cost --mode parts`) and name the unit whose count differs.

### A real console's frame cost

**Known.** The frame's entry is `max(cpu, dma + draw of the previous pass's table)` from one vsync. The GPU half is modelled on the v2 GPU's measured costs with no free constant, which reads mednafen's waits to `8` hblanks at the median ([what a real console's frame costs](../subsystems/battle-stage-camera.md#what-a-real-consoles-frame-costs)). The CD half is PCSX-Redux's response time ([the CD stop watch](../subsystems/battle-stage-camera.md#the-cd-stop-watch)). What is left is the instruction cost: two cycles an instruction on PCSX-Redux and about `.8` of that on mednafen. Grade `capture`.

**Next step.** A real console's ring (`0x80084098`) with `gp+0x3A8` / `gp+0x3AC`, logged through a full party's strike and a cast's voice, decides both halves.

### The dance hall's `.988`

**Known.** The beams, shadows, clip phase and camera are retail's ([dance](../subsystems/minigame-dance.md#the-halls-animated-props)). A [film](../tooling/minigame-film.md#what-the-dance-film-pins) of the lamp beams' clip cursors agrees with retail's on every game frame, and the still's seat peaks on the display lag's two passes (`0` / `1` / `2` / `3` / `4` passes back read `.878` / `.916` / `.988` / `.966` / `.904`), so the edges are not the sweep's phase. The rest sits on the beams' edges (mean luma offset `0.6`) and the dancers' outlines ([top band](../tooling/retail-compare.md#the-dance-halls-top-band)). Grade `capture`.

**Next step.** The beams' vertices against a rasterised retail beam.

### Koru Gigaton Press's arm 4

**Known.** `nilboa_koru_pre_gigaton_press` reads `.981` plain and `.988` on retail's steps, every cue in place; `0x6E` reads `1.000`. What is left is arm 4 under the module's line: `349` retail vsyncs against `297` engine ticks, the line's frames short by the census's per-fight offset times the poll share ([a line's frames](../subsystems/battle-stage-camera.md#a-lines-frames-carry-the-offset)). Every counted term in, the polled-leaf price runs it `318` and Call Wave's arm 2 long ([the ring builds](../subsystems/battle-stage-camera.md#the-ring-builds)). The gold ellipse in the `koru_*_mid_cast` stills is not part of this residue: it is the walk's [floor rings](../tooling/retail-compare.md#a-turning-effect-parts-banks-are-a-clock). Grade `capture`.

**Next step.** None of its own: it closes with the [per-fight offset](#the-frame-steps-per-fight-offset).

### The battle camera against retail

**Known.** Ranked by `cast-camera-rank.py` over the strike, arts, Seru and enemy film sets, the residue is pacing, not framing law: where the worst films part, the engine holds retail's pose of the pass before or after to the unit (`kor_shade_pre_fatal_decision`'s `0x6E` chase). What sets the pass is the frame step ([a heavy fight's hit frames](../subsystems/battle-stage-camera.md#a-heavy-fights-hit-frames)) and, in the harness, where a film opens. The player summons, filmed per arm on retail's steps, hold no sustained error over `5` px: what is left there is the exit band's pass a vsync apart ([the image table](../tooling/cast-sequence-oracle.md#a-plain-films-low-arm-can-be-the-recordings)). Grade `capture`.

**Next step.** The frame-cost model, through the rows above; no camera director is open.

### Seru arms low on retail's steps

**Known.** Read arm by arm on retail's steps, three arms of the player Seru set stay low. Terra's arm-10 whirl (`.976`), whose camera matches the recording's to the unit through the arm. Ozma's bolt arms 7 to 9 (`.97`, the `rand()` stream intact); on arm 8's first pass retail draws none of the eight bolts where the port draws seven.
Viguro's arm-12 bolts, the same ribbon call, land stroke for stroke on retail's, pass for pass, leaving one-pixel fringes along each segment.
Mule's arm 17 seats its five records on the camera focus at the TR z global as the scale (`0x801F8548..0x801F85D4`), which a `--retail-parts` recording holds part for part; seated so, the sphere record draws about three times retail's size, so the port keeps the origin at unit scale until the camera-relative draw's scale is read.
Theeder's first sweep frame, where retail holds a screen-wide wedge the port's projection does not reproduce ([its notes](../subsystems/cast-module.md#prot-0904-theeder)). An arm low on the plain seat alone is the recording's pacing, not the director ([the image table](../tooling/cast-sequence-oracle.md#a-plain-films-low-arm-can-be-the-recordings)). Grade `capture`.

The arms that closed are in the settled register ([battle](re-settled-threads/battle.md#threads)) and on the [cast module](../subsystems/cast-module.md#summon-creature-directors) page.

**Next step.** For each arm, a `--retail-parts` or `--watch` recording read part for part against the engine's: `parts.csv` on both sides names the record whose position, angle trio or level differs, and the arm's spawn call or handle block then says which word retail reads ([where a film leaves retail's words](../tooling/cast-sequence-oracle.md#where-a-plain-film-leaves-retails-words)).

### A walked-back pose about twenty units of yaw off

**Known.** The yaw half is settled ([settled](re-settled-threads/battle.md#a-walked-back-pose-about-twenty-units-of-yaw-off)): `battle_map01_gomboo_steal_mid_cast`'s `3610` is the walk back's own, recordings confirm the re-arm law the walk back inverts, yaw and focus alike, and the captures that law seats are listed there. What is left is where the near-camera ghosts of two overworld strikes stand, and the ambient base a dimmed frame was drawn on.

Three strike children peak on their walk back already: `battle_map02_poisonous_worm_strike` (`3328`; focus `+-20` reads no better), `battle_noaru_gilium_lv2_strike` (`652`, on the idle's cursor `0`, which a sweep of `0..40` confirms) and `battle_korb2_medusa_strike`.
Poisonous Worm's residue is a translucent body where retail has none: monster seat `4`, ghosted (`+0x08 = 0x83000000`), which the `3328` camera seats at the frame's centre (root `SX` about `182`, `SZ` about `1939`, far from every GTE limit) and the older of retail's two ordering tables (OT `0x800F4B08`, CLUT row `485`) holds at the right edge, `x = 262..339`.
That table is not the displayed frame's: its ground-grid packets (`POLY_GT4`, CLUT `0x77C0`) fit a camera between yaw `2880` and `3050` (the lattice fit has more than one minimum), the newer table's (`0x800F099C`) the RAM's own `2551` to under a pixel, and the VRAM buffer at `y = 4` shows that framing while the displayed one at `y = 244` shows the `3328` the walk back gives. So it is the frame between the displayed one and the RAM's, and the displayed frame's packets are no longer in RAM; the ghost's position on screen has to be read off the image.
Read off the image, the walk back holds: a focus sweep of `+-120` round `(-298, 331)` at yaw `3328` peaks on it (`.867`, the next best `.863`), and the yaw is the chase law's (`2551` back two passes of `ceil(gap / 12)` a vsync at step `3`, `2882` then `3323`; the older table's grid fits `2883`).
What the three map02 strikes share instead is the sky. On every `map01` / `map02` / `map03` battle state the engine's top rows read about `+7` per channel over retail's (an offset, not a gain: `e = 0.99 r + 7.3` on red), where every other stage reads within `2`, bright ones included (`town01`, `noaru`, `stone`).
Under the block tolerance that is harmless on its own, and it puts the near-camera ghosts over the sky past it: taking the offset off the upper frame lifts `battle_map02_poisonous_worm_strike` `.867` to `.912`, `lip_kid` to `.876`, `death_wings` to `.887`. The offset was the backdrop's depth cue: the dispatcher cues a backdrop at `IR0 = weight | 1` and the `DPCS` floors, so its `0x80` words reach the GPU as `0x7F`, a 5-bit step under the texel ([battle-stage-camera](../subsystems/battle-stage-camera.md#the-grids-near-colour-and-cue-depth)). Cued that way the sky offset is gone and the three states read `.949`, `.890` and `.888`; what is left on Lip Kid and Death Wings is the near-camera ghosts' placement. Grade `disassembly` + `capture`.
The same cue costs 27 non-overworld captures one block each (`battle_jou_vera_v3_heal_mid_cast` `.954` to `.949` the most): every such block already read `10` to `20` darker in the engine before the cue moved it a unit, and the darkness is not one draw. On `jou_vera_v3_heal` it is the floor grid: retail's newer table's `POLY_GT4` packets predict the buffer at `y = 4` to under half a 5-bit step, and the displayed buffer at `y = 244` reads `1.6` steps brighter, so the frame on screen was drawn on a higher ambient base than the RAM's floor `0x20`.
`displayed_ambient_base` keeps a floored base as read, and the backdrop weight (`576`, three step-`3` passes of the latch) bounds the base's start from above only, so the displayed base needs the dim's starting value, which no word keeps. On the `bylon` / `kor` / `taiku` captures the blocks sit on the slot-1 horizon mist band's edges. Grade `capture`.
It is a placement residue, not a near-lens draw rule: the near body sits about `500` world units from the eye, where a small error in the eye's position moves it several times as far as it moves Noa or the worm. A yaw near `3100` with the same focus puts it at the edge but moves the rest of the frame (`image` `.84` to `.53`), so the eye's position, not its yaw alone, is what is off. Grade `capture`.

**Next step.** For the ghosts, the displayed pass's eye: a harvest of the Lip Kid or Death Wings formation with `LEGAIA_SAVE_PRE`, filmed from the pre-strike state to the strike, reads the eye the frame on screen stood on, as it does for the settled Caruban and Xain stills. For the ambient base, a film from a state ahead of the dim reads the dim's starting value, which no word of the capture keeps.

### The party arts' frame cost

**Known.** What is left of the party arts' films (`scripts/ci/film-sets/arts.txt`) is the frame step, and of the step a handful of passes whose price sits within a few hblanks of the `0x2D1` rung, the cost at which a frame takes one more vsync. The terms read off the PCSX-Redux recordings are the polygon base, the close shot's base, the shout's own pass, a voice line's span in passes, where a shout's polls end, an effect's ring builds and a weapon trail's sweep. The census and the span law price them, both on by default (`WorldToggles::battle_poly_frame_cost`, `battle_frame_span_law`), with the arts shout's seek timing (`World::time_arts_voice_seek`). The paragraphs below state each term and what a trial of the alternatives reads.

**Where the films stand.** On the recording's own steps (`--retail-steps`) the arts set reads `.9944` against `.9835` plain, so the step is worth about `.011` of the set's image. The census on retail's trajectory (`film-step-model.py`) reads retail's step on `.998` of the census-priced passes. A plain run reads it on `.980` of frames (`film-step-model.py --plain`), and every cue of the set lands, Tri-Somersault's `0x019` and Super Ironhead's `18` included.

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

Answered questions: [settled battle / arts / level-up](re-settled-threads/battle.md), [settled rendering / camera](re-settled-threads/rendering-camera.md), [settled world map](re-settled-threads/world-map.md); falsified readings: [battle](re-do-not-re-walk.md#battle--arts--level-up), [rendering / camera](re-do-not-re-walk.md#rendering--camera).

## Audio / BGM

| Thread | Status | What is known | What would close it |
|---|---|---|---|
| Why does Theeder's score not subtract out of its recording? | open (narrowed) | One held note of the score is keyed a vsync later in the state than a run from the top keys it; on mednafen a lost sequencer calc is the measured mechanism, and PCSX-Redux loses none over the same cast. Grade `capture`. | A mednafen state ahead of the cast, run with the flush index and that voice watched, and a console's frame cost ([write-up](#why-does-theeders-score-not-subtract-out-of-its-recording)). |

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

**Next step.** A state from the mednafen battle that leads
into `theeder_summon_mid_cast`, run under mednafen's clock with the flush index and that voice's
pitch and KON bits watched, to tie the late note to a measured loss; and a console's frame cost to
say whether retail loses calcs at all. The library holds no state of that fight before the cast.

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
