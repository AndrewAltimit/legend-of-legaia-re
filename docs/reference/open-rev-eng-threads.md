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

- **A cutscene's cut frame was short on its length, not its price.** `conc2`
  `P2[12]`'s camera cut read as a view priced ten hblanks low in its decoration
  and ground passes. Those passes price to retail's; the frame is `522` hblanks
  from the `VSync` return, past the vblank `526` hblanks into its vsync pair, so
  it runs three vsyncs. `uru`'s "ten-body actor pass" went the same way: every
  pass is a little short, under an anchor saved on another emulator core
  ([settled](re-settled-threads/field/camera-render.md#threads)).
- **A script swaps the party leader with no press.** The swap controller
  `FUN_801D27E0` read as a Square-edge machine alone; its state-0 arm also fires
  on the leader's presence flag under a stepping script
  (`0x801D294C..0x801D2990`), which is how `nilboa`'s tunnel ends and its Delilas
  intro hand control on
  ([the leader's flag](../subsystems/cutscene/script-helpers.md#a-script-hands-control-on-by-raising-the-leaders-flag)).
- **The dance hall's top band was draw order, not beam edges.** The open
  reading took the beams' error over the stage sign as which pass draws them.
  Set packet by packet against the displayed pass's table, the engine's beams
  stand on its corners; the table links them nearer than the sign's letters
  and draws them over it, where the port's per-pixel depth cut them at the sign.
  The hall goes through the field's per-prim leaves (`FUN_80043390`), so PSX
  mode links it per primitive (its floor records at their farthest corner) and
  `minigame_dance_retail_go_out` reads `1.000`
  ([settled](re-settled-threads/rendering-camera.md#threads)).
- **The pad exchange is half a blank's interrupt, not a small part of it.**
  The interpreter's notes read the SIO exchange it skips as small beside the
  rest of the vertical blank's interrupt. A PCSX-Redux profile of the handler
  `FUN_8006D030` (which the kernel runs when the verifier `FUN_8006CFC8`
  returns `1`) reads `12658` cycles a blank, flat, against the handler's own
  `12700`: `5.9` hblanks a blank that no interpreter run had carried
  ([a pass's window](../tooling/retail-frame-cost.md#a-passs-window-and-its-interrupts)).
- **A semi-transparent quad links at its four corners' mean, not at each
  triangle's centroid.** The blend pass read the centroid as "the GTE avg-Z the
  table bins on"; the quad leaf `FUN_80043C6C` runs `AVSZ4` over all four
  saturated `SZ` (`0x80043D58`), so a split quad's halves share one key. On
  Mystic Shield's degenerate fan quads the centroid sorted the pit over the smoke
  ([renderer port](../subsystems/renderer-port/link-order.md#the-battle-sorts-by-each-primitives-link)).
- **Zenoir's creature cannot step over its victim.** The step-over reading took
  the range window as the victim's size alone (`14 * 16`, 448 across) against a
  510-unit stride. `FUN_8004E2F0(7, victim)` also sums the creature's size, read
  off its cast record through `0x801C9348[4]` (`30` for Zenoir), so the window is
  `(30 + 14) * 3 / 5 * 16 = 416` either side, and arm 8 exits on every walk
  ([settled battle](re-settled-threads/battle.md)).
- **The member who finished the fight strikes the victory pose, not the leader.**
  The action SM's victory arm writes the acting slot `ctx[+0x13]` last:
  `FUN_801E295C`'s `s5` is `ctx + 0x11` (`0x801E2994`), so its `sb v1,0x2(s5)`
  stores (`0x801E66EC`, `0x801E6740`, `0x801E6760`) are `ctx[+0x13]` stores. A
  search for `0x13(` offsets missed them and read the leader as the poser
  ([settled](re-settled-threads/battle/actions.md#battle-end---the-results-sequencers-timeline-and-who-strikes-the-pose)).
- **Worn gear teaches a summon, and the port never ran it.** The stat aggregator's
  grant and revoke scans were documented and tagged, but no code wrote the spell
  list: a Talisman taught nothing and a final-form Ra-Seru no Meta, Terra or Ozma.
  Running `FUN_80042558` off the disc against the port showed it, and the same
  instrument showed level-ups never rolling their stat spread
  ([method](../tooling/retail-kernel-differential.md)).

## Field / locomotion

| Thread | Status | What is known | What would close it |
|---|---|---|---|
| What parts the long cutscenes from retail's clock? | open (narrowed to a few films' frame cost) | Of `63` filmed beats `62` end within `4` vsyncs of retail and the camera differs on `1.0%` of the set's vsyncs ([cutscene films](../tooling/walk-film.md#cutscene-films)). What is left is frame cost on a rung's edge: `korb3` `P2[2]` runs `8` vsyncs late from its first boxes, and `uru` `P2[32]` / `P2[34]` hold another camera through their emitter beat. Grade `capture`. | `korb3`'s frames from vsync `495` priced against retail's on the film's own anchor, then `uru`'s emitter beat ([write-up](#the-cutscene-films-that-end-off-retail)). |

### The cutscene films that end off retail

**Known.** [`cutscene-films.py`](../../scripts/ci/cutscene-films.py) plays a beat on both sides and reads the engine's lag at every stop of the record's program counter ([cutscene films](../tooling/walk-film.md#cutscene-films)). A negative lag is the engine ahead. Over the set the summed last-op lag reads `12` vsyncs, the summed widest `47`, and the camera is off on `1901` of `194607` vsyncs. Every field cost term is on by default ([the terms together](../subsystems/engine/frame-cost-terms.md#the-field-cost-terms-together)). The films that still part:

| Film | Last op | Widest | Camera off | Where it parts |
|---|---|---|---|---|
| `korb3` `P2[2]` | `+8` | `10` | `481` of `5500` | `+4` at `+0x1CD` (vsync `495`), then by ones to `+10` at `+0xC46`; yaw and pitch from vsync `545` |
| `uru` `P2[32]` | `-1` | `2` | `592` of `2169` | pitch from vsync `468` (`+0x2E0`), `-2` from `+0x2E3` |
| `uru` `P2[34]` | `-1` | `2` | `549` of `2336` | pitch and eye from vsync `718` (`+0x425`), `-1` from `+0x434` |
| `deroa` `P2[9]` | `0` | `12` | `92` of `7999` | `+12` between `+0xA54` and `+0xA63` |
| `noaru` `P2[29]` | `0` | `0` | `80` of `3060` | focus `z` alone, from vsync `31` |
| `bubu2` `P2[2]` | `+1` | `1` | `3` of `7999` | `+1` at `+0x173B` (vsync `7668`), the last frames `3` hblanks over the `0x2D0` rung on the anchor's level |
| `kor5` `P2[3]` | `+1` | `1` | `52` of `6685` | `+1` at `+0x5A3`, the jumper's landing |
| `uru` `P2[30]` | `0` | `1` | `27` of `2199` | eye `y` from vsync `822` |

Grade `capture`.

Two of the set's anchors stand over their films. `uru_field_run` and `korb3_field_walk` were saved on PCSX-Redux's interpreter core, and a profile of the same frames on that core (`autorun_field_frame_profile.lua`) reads `453..455` and `436..438` hblanks where the recompiler's films read `446..448` and `430..432` ([a frame's interrupts](../subsystems/engine/frame-cost-terms.md#a-frames-interrupts)).
So the model, anchored on the state's ring, starts each of those films about `7` hblanks dear. On the films' own opening level (`cutscene-films.py --film-anchor`) `korb3` `P2[2]`'s camera is off on `302` vsyncs and `uru` `P2[32]`'s on `487`, while `uru` `P2[30]` and `P2[34]` rise ([the film anchor](../tooling/walk-film.md)). Grade `capture`.

On that level the model prices `uru`'s emitter beat (vsyncs `718..810` of `P2[34]`) `10..13` hblanks under retail, which the anchor's `7` hides. `retail-exec frame-cost` on states of the beat (`captures/film-retail/_w81-s3/uru_p2_34_states`, vsync `790`) puts the shortfall in every pass a little: the tick passes `46` against `51` hblanks (the parts' ticks and an emitter's spawning tick, `3515` cycles against `838` idle), the actor pass `380` against `384`, the decoration `112` against `114`, the ground `162` against `163.5`, the work outside the passes `4` against `6`.
Against that, a frame across two vblanks reads `19.5..20` hblanks over its interrupt-free work in these films where the model charges `22.6`. Grade `capture`.

The rows that stand a vsync off are that anchor's. `P2[34]`'s frame at vsync `434` opens on a four-note vblank and prices `503` on the anchor: anything that raises it `4` hblanks (a spawned child's `3.6`, [the derived model](../subsystems/engine/derived-frame-cost.md)) runs it three vsyncs where retail's `504` runs two, and on the films' own level the same frame prices `499` and holds.
On that level with the parts' ticks and spawns priced the film keeps retail's frames to vsync `716`, where it reads `509` against the `515` the second vblank needs, and its two-vblank frames read `528` against `538..542`: the passes' class means are `8` hblanks short between them. So a term that is right moves these films off as often as on while the anchor stands `7` over.
`P2[32]`'s early ops from vsync `512` to `761`, its spike frame at `699` among them, follow from the rung it crosses a frame early at `470` on the anchor (`511` against `506`). Grade `capture`.

On the default anchor three frames decide the `uru` films: `P2[34]`'s frame at vsync `716` prices `514` against retail's `528`, one hblank short of its second vblank; `P2[32]` crosses the `0x1FE` rung a frame early at vsync `470` (`511` against `506`); `P2[30]` runs its emitter beat's lighter frames at step `3` (`715`) where retail's pass the `0x2D0` rung on every frame. Grade `capture`.

`P2[34]`'s frame at vsync `716` is the recording core's, not the model's. `retail-exec frame-cost --interrupts` resumed on the film's own states (`captures/film-retail/_w81-s3/uru_p2_34_states`, recorded on PCSX-Redux's recompiler) prices the beat's frames from vsync `701` at `454`, `451`, `475`, `492`, `515`, `565`, `580`, `576`, `600`, `596`, where the port prices `455`, `455`, `474`, `494`, `514`, `562`, `581`, `581`, `601`, `601` and the recompiler's ring reads `457`, `454`, `477`, `500`, `528`, `573`, `587`, `585`, `608`, `610`.
On the interpreter the frame from `715` costs `515` and runs its two vsyncs (`525.9` hblanks with the waits), as the port's `514` does; the recompiler's `528` runs three. So the port stands within `5` hblanks of the interpreter through the beat, and the film's last op `-1` is the recompiler charging the heavier frames `8..14` hblanks over the interpreter. Grade `capture`.

`kor5` `P2[3]`'s `+1` is the wait on the jumper behind `C3 17 0A`. Both sides land on the arc's eleventh frame, but retail's frame from vsync `1452` runs three vsyncs at step `2`, so its landing is a vsync later than the port's count of the same frames. Grade `capture`.

`noaru` `P2[29]`'s focus `z` lands on `-10112` (`0x2780`) on the poke frame while focus `x` stands: the edge clamp `FUN_801DAA50` run against the record's first op, `46 24 F8 F5 08 30`, with focus `x` unmoved. Op `0x46` (`0x801DF2AC..0x801DF350`) only writes the window bytes, so the clamp is a later caller's on the same frame; the port's follow tick does not run under the spawned record from that frame on. Grade `disassembly` + `capture`.

The pre-Songi box frames (`garmel_songi`, states `_w80-s1/songi_box`) read `250..254` hblanks of work on the interpreter against the port's `250`, and the interpreter's ring `252..261` sits `3.1..3.9` over its work (the pacer's measure); the port's passes stand `1.8` hblanks under (decoration `-1.7`, actor pass `-1.1`, fog walk `-1.0`, tick pass `+2.1`) and its work outside the passes `2` under. The fog walk links the same `34` quads on both sides. With the outside work at its measured `5.5` the same three cutscene films still leave retail's steps (`bubu2` `P2[2]` camera `3` to `115`, `conc2` `P2[12]` `0` to `40`, `uru` `P2[32]` `592` to `604`). Grade `capture`.

One clip law is unread. An `A2` poke runs the clip tick `FUN_800204F8` at the op (`jal` at `0x801DEAB4`) and the actor's own tick `FUN_8003BC08` runs it again (`0x8003BDC4`), so a poked clip takes two steps on its bind frame, which `2740` of `2803` paired binds over the films read. Clips `9` and `16` behind a `B1 <id> 18` (the party-bank bit rising) read one step on `19` of `32` binds. Skipping the actor's own step on every bind is not the law: it moves the films' summed last op several-fold. Grade `disassembly` + `capture`.

What the films closed is in the settled register ([scripts](re-settled-threads/field/scripts.md), [camera and drawing](re-settled-threads/field/camera-render.md)), and the readings they overturned in the falsified one ([field scripts](re-do-not-re-walk/field-scripts.md), [measurement](re-do-not-re-walk/measurement.md)).

**Next step.** `korb3` `P2[2]` first, since it is the one film past `4` vsyncs: price its frames from vsync `495` (`retail-exec frame-cost` on a state inside the first box run) against the model on the film's own anchor, to tell the boxed frames' price from the anchor's `7` hblanks. Then `uru`'s emitter beat: the parts' ticks and the spawning tick, which are the largest of the per-pass shortfalls. Then which `A2` binds skip the actor's own clip step (a list-order or party-bank read of `FUN_8003BC08`'s callers), and the single stretch of `deroa` `P2[9]` (`+0xA54`).

Answered questions: [settled field / locomotion](re-settled-threads/field.md), [settled text / dialog](re-settled-threads/text-dialog.md); falsified readings: [field / locomotion](re-do-not-re-walk.md#field--locomotion), [menus / UI](re-do-not-re-walk.md#menus--ui).

## Battle / rendering

Most live hunts in this area are about pacing rather than law: the port's battle frames carry retail's poses, and what parts a film from its recording is which vsync a pass lands on. That is the frame step, the count of vsyncs a battle frame takes, which follows from the frame's own cost. A row's write-up below the table holds the measurements.

| Thread | Status | What is known | What would close it |
|---|---|---|---|
| Why do a few strikes and casts fall under the measured frame step? | open (measured) | On the step's edge the residue is a per-fight offset in the frame's price that no census count reads: the fitted prices stand over retail's on triangles and under on quads. Grade `capture`. | A per-unit price that holds on a fight off the average mix, read on the step-edge strikes and Koru's arm-4 line ([write-up](#the-frame-steps-per-fight-offset)). |
| What holds the party arts' films under retail's? | open (narrowed to knife edges on the `0x2D1` rung) | The step agrees with retail's on `.983` of the arts films' frames and every cue lands; `45` passes of `2698` are off, most within `25` hblanks of the edge, and `33` with the HUD and list-walk opt-ins. Grade `capture`. | The strikes' per-fight offset, which keeps the two opt-in terms off ([write-up](#the-party-arts-frame-cost)). |
| What does a full party cost a summon arm? | open (narrowed to pricing: the unit is named) | The hidden members still tick: one battle anim tick a body and a facial animator a party member, `8` to `9` hblanks of work a frame, which a voiced arm's CD stop watch stretches about threefold. Grade `capture`. | Per-frame costs in the summon arm tables, so the engine has a base to add the bodies' work to at the arm's stretch ([write-up](#a-full-partys-cost-on-a-summon-arm)). |
| What does a real console's frame cost read? | partial (measured) | The GPU half is modelled with no free constant and the CD half is PCSX-Redux's response time; on Mednafen's CPU model with the GTE's latency in, a battle pass costs `.93` of PCSX-Redux's cycles. Grade `capture`. | A real console's frame ring in a full party's strike and a cast's voice ([write-up](#a-real-consoles-frame-cost)). |
| What is left of the battle camera against retail? | open (narrowed to sub-unit rows) | On retail's steps and words the strike and arts films hold `0.00` and `0.01` px, the enemy casts `0.001` and the Seru `0.021`; no film is over `0.4` px. Plain runs part on pacing. Grade `disassembly` + `capture`. | `s86`'s focus, `4` units, against a RAM read of the pass ([write-up](#the-battle-camera-against-retail)). |
| What holds Seru arms low on every film seat? | open (narrowed) | Ozma's arms 8 and 9, Theeder's first sweep frame and Viguro's arm 12 hold retail's objects in retail's places, and what is left is ribbon and ray edges or the frame pairing. Zenoir's arm-7 rays and arm-8 focus are settled. Freed's arms 8 and 9 are settled (the ring nodes' scale goes over their shards). Slippery's arm 10 is the recording emulator's line rasteriser. Kemaro's spear leaves its jaws a pass before retail's. Grade `disassembly` + `capture`. | A part recording of Kemaro's arm 13 ([write-up](#seru-arms-low-on-retails-steps)). |
| What step do a summon's opening states run on Mednafen? | open (narrowed to Theeder's close-up tail) | The interpreter reads Mednafen's `0x34` CPU words to a few hblanks, and the census links retail's counts under the flash once the state's place in `0x34` is read off the caster's clip. Census-priced on the console clock (the default), the opening runs retail's steps on Nighto and Swordie; Theeder's flash falls to step `2` thirty vsyncs early, its close-up tail short by the `summon.dat` read's sectors and the slot's last pass. Grade `capture`. | What the slot's last pass costs retail, which differs between the two slots ([write-up](#a-summons-opening-on-mednafen)). |
| What does the `"ME"` reader cost on a console's timing? | partial (rate modelled) | On PCSX-Redux the reader runs `2.275` cycles an instruction; on a console's and Mednafen's timing it runs out of the instruction cache at `1.165`, the retail interpreter's console clock (Mednafen's cache and load model) over every `readef.DAT` entry. A commit pass over that decode is one more blank, or its own shout's polls. Grade `capture`. | A real console's commit pass ([write-up](#the-me-readers-rate-on-a-consoles-timing)). |
| Which floors place most battle effects' corners? | partial (the read-back closed; a camera-relative node's packets unread) | The node chain's `RTPT` pixels are retail's for the sprite arm's quads and for the ring builder's rings near and far: `443` of `448` ray corners in a RAM image of Theeder's arm 9 stand on them. The window hands the stage those eye points, and the float read now lands on the same pixels, so no film parts on the read-back. Grade `disassembly` + `capture`. | A RAM image of a camera-relative (`0x780`) node against the chain's partial rotation and `0x6000` scale ([write-up](#the-floors-of-a-battle-effects-corners)). |

### The frame step's per-fight offset

**Known.** Medusa's strike, Windhash, Spoon's Hyper Heal and Moldy Worm's strike read lower once the ring feeds ordinary frames: on Medusa a party member mid-fade near the lens moves the replay's gate, on Moldy Worm and Devil Pump a bearing unit. Death Trigger parks in `0x19` under the capture's seats.

On the step's edge (Neo Grude, King Frog, Mush Mush) the residue is a per-fight offset that no count reads: on the census's pricing it is the price ([a fight's offset](../subsystems/battle-stage-camera/frame-cost-leaves.md#a-fights-offset-is-the-price)), the fit's triangles priced over their leaves and its quads under ([what the fitted prices trade](../subsystems/battle-stage-camera/frame-cost-leaves.md#what-the-fitted-prices-trade)). Grade `capture`.

On retail's trajectory, with retail's raw `701..0x2CF` entries scored (`film-step-model.py`, which had kept retail's entry for every frame at or over `0x2BC` and read `1.0` on Neo Grude's and the Mage's strikes), the strike and arts sets read retail's step on `.988` of their census-priced passes on the line, `.989` on the derived pricing and `.992` on the grounded table: `67`, `66` and `42` passes off. The Mage's plain miss is that rung: its `0x1F` and `0x20` frames cost retail `706..715`, and the line prices two of them `721` and `727`.
The interrupts are not the offset: with the pad exchange charged the interpreter's run of a pass stands `1` to `6` hblanks under its recording, interrupts and all ([settled battle](re-settled-threads/battle.md)), and on Gobu Gobu's state every routine is the recording's to `10` cycles, the ring's last `2` hblanks the counter's reading ([the pad exchange](../tooling/retail-frame-cost.md#the-pad-exchange)). Grade `capture`.

Filmed plain, the grounded table reads higher on every set that moves (arts `+.679` over `71` films, strikes `+.478` over `170`, enemy casts `+.493` over `163`, items `+.018`, the Seru casts unmoved) with every cue landing, and twelve films fall past `.01`, two of them losing identical frames ([the table](../subsystems/battle-stage-camera/frame-cost-grounded.md#the-grounded-table)). Pass by pass on the recordings' steps its decodes, walker and grid are the retail runner's to a fraction of a hblank, and the interrupts' level that moved between fights is the GPU DMA's, which the table counts ([the three strikes against the runner](../subsystems/battle-stage-camera/frame-cost-grounded.md#the-three-strikes-against-the-runner)). Grade `capture`.

The battle-end films meet the same edge on a full party. On `garmel_levelup_vahn` retail runs Vahn's `0x20` frames from vsync `385` at step `3` on entries `689..719`; the line prices the same passes `722..730` from the state's sixteenth pass on and runs them at `4`. On `ropeway_noa_javelin_kill` retail's exit fade (`0xE3`) costs `496..509`, so its ring falls to step `2` fourteen frames in and the fade lasts `65` vsyncs; the line prices it `517..522`, holds `3` and lasts `66`. On `rugi_flee` retail's run band `0x65` costs `456..494` and enters `0x66` at step `2`; the line prices its last passes `512..523` and enters at `3`. The grounded table prices all three `483..715`, on retail's side of each rung. Grade `capture`.

Filmed with the grounded table (`--engine-env LEGAIA_BATTLE_GROUNDED_FRAME_COST=1`), both garmel films read `.999` against `.986`, every hold `1.000`, and Vahn's `0x20` steps are retail's frame for frame; `ropeway_noa_javelin_kill` reads `.992` against `.990` with the table pricing the end's read starts and the results sequencer's passes ([the end's reads](../subsystems/battle-stage-camera/frame-cost-grounded.md#a-battle-ends-reads-and-its-results-frame)), its results hold two vsyncs long (`257` against `255`). Grade `capture`.

The ropeway's stream hold then runs retail's `30` vsyncs and deals retail's pose, and what is left is its exit fade: entered on step `2`, it lasts `66` vsyncs for retail's `65`. The exit fade's length is the step alone: its phase counter steps by the frame step to `67`, retail's from `5` at three a frame until its ring falls to `2`, and a fade that fell on retail's frame would end on retail's vsync. Grade `capture`.

The census is not what the line misses. Held leaf by leaf and fate by fate against the retail runner on states recorded inside the films (`LEGAIA_RAM_AT`, then `retail-exec battle-cost --mode parts`), the census counts each leaf's primitives within a few per cent on the ropeway exit fade, Garmel's `0x20` sixteenth pass, Gobu's results and `rugi_flee`'s run band, and the dispatcher objects exactly.
Priced on the runner's own counts, the leaf fit reads `10` to `20` hblanks over the recorded entries on each full party (ropeway's exit fade `518` against `505`), and its classes miss in opposite directions: the shadows' packets at `.438` an hblank cost `.15` on the runner (`FUN_80028158`, `10.8` hblanks for three bodies against `31.5`),
the grid's share runs `16` to `22` over (`FUN_801D02C0`), a winding-rejected triangle (`68` to `92` cycles a pass) is priced at `105`, and the objects' dispatch, draw and decode run `13` to `30` under. On Garmel's sixteenth pass the walker adds a few more (four sweeps against the runner's three, `65` child steps against `46`). Gobu's lone Vahn reads the other way, `18` under, the party shortfall taking off more than its results frames lack. Grade `capture`.

Re-fitted on the interpreter's own frames, the same terms hold together (`frame_clock::regrounded_leaf_frame_work`, opt-in as `WorldToggles::battle_leaf_regrounded`): the grid at its walk's cycles, a shadow packet at its builder's `.15`, and each drawn body's draw, decode and tick as a term of its own (`12.1` hblanks), the rest fitted by least squares on `619` frames of `194` fights (library battle states and states recorded inside films, no live effect child, outside the summon and capture bands) against the ring entry with its interrupts and the party shortfall added back.
On the half of the fights held out the fitted line reads `+4.2` over at rms `15.8`, the regrounded price `-0.8` at `14.3`. Filmed, Garmel's battle end takes retail's steps (`garmel_levelup_vahn` `.980` to `.992`), but the ropeway's Done band, stream hold and results hold then price `505..516` where retail's ring keeps step `3` on entries of `512..541` the interpreter's frames do not carry (the early Done band reads `10` to `25` over the runner and its blanks' interrupts), and at step `2` the frame span law (`FRAME_END_HBLANKS`) gives a `506..510` frame three vsyncs where retail's exit fade runs such frames in two: the film falls `.990` to `.942`, its results hold `60` vsyncs long. `jou_gala_ironhead_kill` re-deals its end words (`.9885` to `.9827`). Grade `capture`.

The span half is settled ([the frame step](../subsystems/battle-stage-camera/frame-step.md)): at an end of `6` hblanks the ropeway's results hold and exit fade run retail's `258` and `66` under the regrounded price. The ring's half is the drive. A `--cd-trace` recording of the ropeway film (`--gpu-cost` beside it) holds every frame CPU-bound, and from the Done band through the results a data read starts every `24` vsyncs (`Setloc`, `Setmode 0xA0`, `ReadN`, each `CdControl` waiting in `CdSync` on its acknowledge interrupt): the frames that start one cost `7` to `44` hblanks over their neighbours,
 `22` on the mean over ten, and they are the `512..541` entries that hold retail's step at `3`. The port prices no such read, so under the regrounded price its Done band falls to `2`, the stream hold ends two vsyncs early and the pose pick draws another word (`0x13` against `0x12`, `.854`). Grade `capture`.
The reads go through the queue `FUN_8003E800`, and marks on it (`LEGAIA_CD_MARKS`) in the garmel, gimard and ropeway battle ends name the same passes on all three: the Done band's first (the side-band read, from `0x80055A4C`), the stream request's raise and its drop, `17` vsyncs past the drop (from `0x8001FD18`), the results frame (the teardown staging, PROT 0978, from `0x8003ECE8`) and five reads of the staging's streamer `FUN_801F6B24` (from `0x801F7060` .. `0x801F72A0`) `29..30`, `51..54`, `73..78`, `95..102` and `121..132` vsyncs past it.
Priced on those passes under the regrounded price (`frame_clock::battle_end_read_starts`, `END_READ_START_WORK`), the ropeway's pose is retail's again and its stream hold `30`: both garmel films read `.990` against `.980`, the ropeway `.982` against `.990`, `jou_gala_ironhead_kill` `.983` against `.9885`, and the battle end's `rand()` and length rows still part on the garmel and ropeway films. Grade `capture`.

Vsync by vsync against the recordings, the battle end's rows that part under the regrounded price come from three places, none of them a read seat.
Garmel's two films: the price stands `20..30` hblanks over retail through the load and results holds (`465` against `437..449`, `480..484` against `448..462`), so the results hold's first pass, dear on both sides (retail `493`, the price `517` with its read), crosses `0x1FF`, and sixteen passes run at step `3` where retail's run `2`: the hold ends a vsync long and the exit fade draws other words.
The ropeway: the Done band prices `506..510` flat where retail's entries scatter `498..532` around the same mean, and the ring's maximum of sixteen keeps retail's step at `3` while the price's falls to `2` sixty-three vsyncs in. The scatter is not a read (the `--cd-trace` recording starts none between the band's first pass and the stream request), and the retail interpreter, GPU DMA timed (`--mode dma`), prices the same frames `488..496` from a state inside them.
`jou_gala_ironhead_kill`: the shout's polled frames (`p_kind` loaded) take their span from the census work under the polls, and `11` hblanks less closes one a vsync early (tick `417` against `418`), which moves every later `rand()` draw by a vsync. `gaza2_s81_kill`'s results hold reads a vsync short with the price off as well. Grade `capture`.
That row is the recording's, not the span law's. The hold's second pass, the results frame, costs the port `1034` hblanks and runs four vsyncs at the span law's end of `6` (five at `20`). On the cached recording retail's runs five (its ring stores the clamp `0x2BC`), the hold `256`; on a fresh `--cd-trace` recording of the same film (`captures/film-retail/_w75-s2b/gaza2-cd`) the same frame ends its work at `844.6` hblanks, runs four, and the hold reads `255`, the port's. Grade `capture`.

A module line's frames carry the same offset. `nilboa_koru_pre_gigaton_press` reads `.981` plain and `.988` on retail's steps, every cue in place and `0x6E` at `1.000`; what is left is arm 4 under the module's line, `349` retail vsyncs against `297` engine ticks, the line's frames short by the census's per-fight offset times the poll share ([a line's frames](../subsystems/battle-stage-camera/frame-cost-hud.md#a-lines-frames-carry-the-offset)).
Every counted term in, the polled-leaf price runs it `318` and Call Wave's arm 2 long ([the ring builds](../subsystems/battle-stage-camera/frame-cost-cd.md#the-ring-builds)). The `koru_pre_*` stills read `1.000` seated on the backdrop weight their screen drew and the held pass's walker task ([the walker tasks](../tooling/retail-compare/displayed-frame.md#the-walker-tasks-name-the-root)), so the arm's span is the film's one residual. Grade `capture`.

Measured as the engine's default across the battle rows, the regrounded price helps the cast audio
rows and costs the films. `evil_medallion_rage_battle`'s `cast` reads `0.9533` from `0.8493`: its two
one-ghost `0x1F` frames price `712` and `715` where the fitted line's `726` crossed the step-`4` edge
over Mednafen's `708` and `709`, on a census that matches the interpreter's leaf by leaf on the
recording's images. The steal's `cast_core` reads `0.9040` from `0.8967`. No other of the 45 cast states'
rows moves by `0.0005`, and none of the `609` battle stills' channels moves at all: they stand on
seeded steps. Of the gate film set, `jou_noa_chain_mid`'s image falls `.9996` to `.9648` and
`noaru_barra_v2_pre_multi_cutter__65`'s `.9994` to `.9877`, cues unchanged. The battle-end set loses
eighteen rows (the ropeway's load hold `.986` to `.947` and exit fade `.997` to `.966`, Garmel's results
holds a vsync long, three films' end `rand()` words). It stays off. Grade `capture`.

**Next step.** A price that holds on a fight off the average mix. Neither grounded primitive price is that on its own: priced at the interpreter's class means or leaf by leaf, the films' per-fight offsets read wider than on the fitted prices, because the fit's terms stand in for each other. The terms would have to be re-grounded together, each against the interpreter's own part of the same frame (`retail-exec battle-cost --mode parts`), and the offsets of Neo Grude, King Frog and Mush Mush, and Koru's arm-4 line, read on the result.

### A full party's cost on a summon arm

**Known.** Six full-party recordings set against the lone caster's read the same on every clamped arm and `14`..`25` hblanks dearer on some arms under the clamp, `29`..`135` on four (Barra's arms 3 and 4 in both fights, Gimard's arm 6, Iota's arm 3) ([the arm step table](../subsystems/battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is)). An arm a longer fight runs past the lone recording's length also runs its tail on the closing frame's row (Gimard's arm 12). Grade `capture`.

The unit is the bodies' own ticks. Priced by the retail runner on states from inside Barra's arm 3 (`retail-exec battle-cost --mode parts` / `spans`, the lone caster's and Gala's on `battle_kor_spoon_strike`), the two frames call every routine and link every primitive alike except the battle anim tick `FUN_80047430`, once a body (`2` against `5`), and inside a party member's the facial animator `FUN_8004C7B4` with its MoveImages (`1` against `3`): `8` to `9` hblanks of interrupt-free work.
A `--cd-trace` recording of each cast reads the clip's stop watch at `.64` to `.67` of every frame of arms 3 to 6 on both sides, so that work is about a third of what the frame costs: arm 4's work `84` / `95` hblanks (lone / full), its cost `235` / `277`. Arm 3's dear first frames carry the fight's stage besides. Hiding the members draws nothing, but it does not stop their ticks ([the arm table](../subsystems/battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is)). Grade `capture`.

**Next step.** The engine holds the counts, but its summon arm tables carry rungs, not costs. Tables that carry each frame's lone cost (`cast-arm-cost-rows.py` reads it off the same recordings) give the term a base: the bodies' work over the arm's poll share, checked on the full-party Barra and Gimard films before it goes on by default.

### A real console's frame cost

**Known.** The frame's entry is `max(cpu, dma + draw of the previous pass's table)` from one vsync. The GPU half is modelled on the v2 GPU's measured costs with no free constant, which reads mednafen's waits to `8` hblanks at the median ([what a real console's frame costs](../subsystems/battle-stage-camera/frame-cost-console.md#what-a-real-consoles-frame-costs)). The CD half is PCSX-Redux's response time ([the CD stop watch](../subsystems/battle-stage-camera/frame-cost-cd.md#the-cd-stop-watch)). The instruction cost is two cycles an instruction on PCSX-Redux and the R3000's cache, load and GTE timing on Mednafen. What is left is whether hardware runs at Mednafen's. Grade `capture`.

The retail interpreter's console clock prices the GTE as Mednafen does (a command runs its latency beside the CPU, the next GTE access waits it out): a battle pass's CPU window reads `.93` of its PCSX-Redux cycles (sd `.02`, `1740` passes of the strike and arts states), `.85` without the latency ([a pass's window](../tooling/retail-frame-cost.md#a-passs-window-and-its-interrupts)).

The ratio is each routine's own, `.64` for the ground grid to `1.39` for a culled primitive, and a Mednafen film's frames seated in the interpreter read Mednafen's CPU word on that clock to about a hblank, with eighteen hblanks of interrupts a blank ([a Mednafen frame in the interpreter](../tooling/retail-frame-cost.md#a-mednafen-frame-in-the-interpreter)). The engine prices both timings on it ([the console's clock](../subsystems/battle-stage-camera/frame-cost-console.md#the-consoles-clock)), so Mednafen's side is closed. Grade `capture`.

The GPU half counts what retail links. On `player_steal_skeleton_pre` (a Mednafen film, `frame-cost-film.py --ram-out`) the `0x1E` frames after Vahn's first shout are the GPU's: the CPU ends at `495`, `495` and `416` hblanks and the entries read `546`, `520` and `516`, the wait on Mednafen's rules over a table of `2368..2378` polygons reading `511..512`.
Retail's table links the bodies' faces whose `NCLIP` is zero (`172` of `1042` body packets on one frame; the leaves cull a negative area only, [the dispatch table](../subsystems/renderer.md#per-prim-dispatch-table-fun_80043390)), which the host's drawn meshes leave out, so the wait is priced on the census's linked packets ([the GPU wait on the census's packets](../subsystems/battle-stage-camera/frame-cost-gpu.md#the-gpu-wait-on-the-censuss-packets)). Grade `capture`.

The steal's ring cues are closed on Mednafen's timing. A cue keys on the first blank after its drain, and the art commit's pass carries the commit's own work beside its `"ME"` decode, so it runs three vsyncs at step `2` as retail's does: every ring cue of the steal keys on retail's vsync on the port's own clock, and its `cast` reads `.986` ([the steal's frames](../subsystems/audio/pcm-drive.md#the-steals-frames-stand-on-a-rung), [settled](re-settled-threads/battle/timing.md#threads)). Grade `capture` + `disassembly`.

**Next step.** A real console's ring (`0x80084098`) with `gp+0x3A8` / `gp+0x3AC`, logged through a full party's strike and a cast's voice, decides both halves. The bodies' share is now priced on the census's linked packets ([the GPU wait on the census's packets](../subsystems/battle-stage-camera/frame-cost-gpu.md#the-gpu-wait-on-the-censuss-packets)); the stage, grid and effects are still the host's draws.

### The battle camera against retail

**Known.** Ranked by `cast-camera-rank.py` over the strike, arts, Seru and enemy film sets, the residue is pacing, not framing law: where the worst films part, the engine holds retail's pose of the pass before or after to the unit (`kor_shade_pre_fatal_decision`'s `0x6E` chase). What sets the pass is the frame step ([a heavy fight's hit frames](../subsystems/battle-stage-camera/frame-cost-gpu.md#a-heavy-fights-hit-frames)) and, in the harness, where a film opens. The player summons, filmed per arm on retail's steps, hold no sustained error over `5` px: what is left there is the exit band's pass a vsync apart ([the image table](../tooling/cast-sequence-oracle/image-table.md#a-plain-films-low-arm-can-be-the-recordings)). Grade `capture`.

Ranked again over the strike set (`65` films) the mean sustained error is `0.24` px, every film but `retona_king_frog_strike` (`2.9`) and `jou_nova_v3_strike` (`2.4`) under `1.5`; over the arts set (`22` films) it is `0.74`, Dragon Fangs' super open (`7.3`) and Heaven's Drop at `h6` (`4.9`) the two over `1`, both parting late in a string the step paces. Grade `capture`.

Ranked over every film of the four sets (`cast-sequence.py --camera-only`, no frame read), the plain sustained error reads `0.29` px over the strikes (`170` films), `1.7` over the arts (`71`), `2.6` over the enemy casts (`163`) and `18` over the Seru (`29`), and the same films on retail's steps and words read `0.000`, `0.011`, `0.001` and under `1`. Grade `capture`.

The top of each plain list is one of three things. A fast orbit amplifies one pass: `s8B`'s arm 16 turns some `1250` units a pass, the port leaves step `3` a pass before retail at its `216`th vsync and the rest of the cast stands `1254` units round (`330` px). A `rand()` word deals another cast: `retockin`'s Evil Shadow kills its victim on the port's stream (arm 11) where retail's survives (arm 12), and `s8D`'s arm 12 parts on equal steps, a film whose strict run holds `0.25` px.

And a price stands across a rung from retail's entry: of ten census-priced first partings (Biron Rage `539` against the line's `509`, Power Slash, Fire Tackle, Neo Static Raising, Swordie's, Neo Grude's and Mush Mush's strikes, Theeder's Thunderbolt), the grounded table's price stands on retail's side of the rung on eight, King Frog's strike (`721` for `719`) and Zenoir's Fire Claw the two it misses. Grade `capture`.

A heal's clip is its own case. Retail's frames under the funnel's clip run `8` and `9` vsyncs on a full party (`5` and `6` on the lightest), the port's polled price `6` and `7`: the clamp ends within four vsyncs of retail's on both, with the port's cast `11` to `43` vsyncs further on, so its `0x40` runs step `4` where retail's has fallen to `3`. One ratio does not carry it: at `3.4` (`LEGAIA_BATTLE_MODULE_LINE_RATIO=3400`) Orb's heal on the ropeway gains `.021` and Spoon's in `bubu2` loses `.012`. Grade `capture`.

Filmed on retail's own steps and `rand()` words (the strict films), the step is out of the camera and what is left is law. The strike set (`108` films) holds a mean sustained `0.000` px and the arts set (`53`) `0.007`. The enemy casts (`163`) read `0.011` and the Seru (`29`) `0.027`; before the fixes below they read `0.019` and `0.129`. Grade `capture`.

Each fix was a framing order inside a cast module, read from its disassembly:

- PROT 0941's Steal calls case 6 before each arm turns the thief, so a pass frames the heading the pass before left; its `0xFF` arm frames nothing ([its notes](../subsystems/cast-module/routine-catalogue-bodies.md#fourteen-trampoline-arm-bodies)).
- A pass whose last gate returns `0` spends its drift for the whole pass, in the capture band's `0x70` and the summon band's `0x36` (Glare, Dark Typhoon, Big Wave, Lapis Wave, Iota).
- PROT 0917's climb gates on the TR y global, which the walker that lands arm 0's cut has already reset.
- PROT 0903's `0xFF` arm frames case 8 once more.
- Spoon's arm 6 and Nighto's arm 5 build their passing tween over the whole pass's drift.

On those films the strict score gains up to `.052` (`retona_hells_rat_steal` `.933` to `.985`), and none falls. Grade `disassembly` + `capture`.

What is left over `0.1` px is `s86`'s focus (`4` units), `0.31` px. Grade `capture`.

`s9F`'s arm `0xC` row height was when the row is read, not how.
PROT 0933's arm `0xC` reads the row on the pass that cuts to it, between the gate and the cut: the loop sums `-(+0x3E)` over the living monsters (`lh v0,0x3e(v0)` at `0x801F7CC4`, `subu s3,s3,v0` at `0x801F7CD0`), shifts it by two and divides by their count (`0x801F7D50..0x801F7D7C`), and stores the quotient straight into the cut's TR y (`sh v1,0x2a(sp)` in the delay slot of `jal 0x801D829C` at `0x801F7DA0`).
PROT 0931's arm 26 has the same shape (`0x801F80C8..0x801F812C`). The port kept the mean in the arm's writes, behind the director, so the cut framed the row a tick behind: `-1043` where the arm's pass holds `-1044`, TR y `4172` for retail's `4176`.
Kept ahead of the director on those two arms, `s9F`'s camera equals retail's on every vsync (`291` rows off before), as `s9D`'s does; the recording ends at vsync `3297`, ahead of the cut, so neither film's pixels move (`.9984`, `.9976`). Grade `disassembly` + `capture`.

Two films closed. Fatal Decision's arm 11 stages the victim's reaction and frames it before the victim's anim tick commits the clip, so case 8 reads an idle victim ([its notes](../subsystems/cast-module/notes-enemy-casts-late.md#prot-0954-fatal-decision)): a `--watch` recording holds the victim's `+0x1D9` at `0` through the arm's pass, and the port, which committed the clip at once, framed over the flinch (TR y target `745` for retail's `640`).
Staged, `jou_nightmare_forced_fatal_decision` reads `0.00` px from `1.73` (strict `.9985` to `.9996`).
`s84`'s yaw ladder was the step of the pass Gizam's release ends ([its notes](../subsystems/cast-module/notes-seru.md#prot-0906-gizam)): priced under arm 5's key, the first arm-6 pass ran step `4` for retail's `3`, the counter drifted one unit over, and the Done band's case-6 tween stepped `136` a frame for `135`.
Re-priced on arm 6, every camera row of the film equals retail's (strict `.9720` to `.9846`). Grade `disassembly` + `capture`.

**Next step.** The row left is sub-unit: `s86`'s focus against a RAM read of the pass.

### Seru arms low on retail's steps

**Known.** Read arm by arm on retail's steps, a few arms of the player Seru set stay low. Ozma's bolt arms 7 to 9 read about `.98` with the `rand()` stream intact.
The bolts of arms 8 and 9 are retail's packet for packet: RAM images of arm 8 (vsyncs `1450`, `1460`, `1480`) read against the engine's primitive census (`LEGAIA_DIAG_BATTLE_PRIMS_TICKS`) pair all `36..39` of each table's bolt packets with none moved on the ticks that table was built on (record 1 of `1460` with ticks `1004..1006`, record 0 with `1008..1010`), so what holds those arms is which pass's ring the paired frame shows, not the ring.
Zenoir's arm 7 was its rays' seat, not their edges. A RAM image inside the arm (`captures/film-retail/_w81-s5d/s86_arm7_ram`, retail vsync `1101`) holds the two live ray groups with the engine's own words on the same clip cursor: each ray's radii, spin and phase are equal (`(45, 549)` at `371`, phase `256`), so the `rand()` draws are retail's. The groups' positions were not: retail's stand at `(278, -334, -2540)` and `(278, -338, -2546)`, the port's at `(278, -336, -2542)` and `(278, -339, -2546)`.
The stager seats them on the creature's display trio `+0x3C..+0x40`, which only the draw's pose decode `FUN_8004998C` stores, and the call runs in a part's tick ahead of that pass's draw: retail's point is the centroid of the clip cursor one pass back (`-334` at cursor `544`, the port read `560`'s `-336`). Seated on the trio the pass before drew with, the arm reads `.994` and the film `.9953`, where a pass ahead costs the arm `.06`; Gizam's stager arms 4 and 5 read the same point (`s84` `.9905`). Grade `disassembly` + `capture`.
A module arm's own spawn on the body point (`SpawnAnchor::CreatureBody`, `CreatureBodyFacing`) does not owe that pass: seated on the trio the pass before drew with, Mule's arms 14 and 15 (PROT 0929) fall `.13` and `.37` a pair and Viguro's arm-7 spawns `.017`, while Gizam's arm 7 and Kemaro's films do not move, so those anchors keep the live trio. Grade `capture`.
The arm's last frame and arm 8's six pairs were the camera's focus, which arm 7 cuts to the creature's body pair: the creature's last frame blends toward the clip queued behind it ([the HP word](../subsystems/cast-module/damage-draws.md#the-creatures-hp-word-opens-its-last-frames-blend)), and the film reads `.9984`. Grade `disassembly` + `capture`.
Freed's assembly (`0x8A` arms 8 and 9) was the order of two steps, not the shatter. A RAM image of arm 8 (`captures/film-retail/_w81-s5g/s8A_arm8_ram`, vsync `869`) draws, through `ot-soft`, the frame retail shows at `879` to the pixel, and its packets name what parted: `422` semi-transparent `GT3` shards (page `0xA8`, CLUT `0x7A00`) from fourteen ring nodes on one seat, deformation row `0`, `+0x7A` at `640` rising `64` a pass, render scale `+0x72` at `0xE00` falling `0x100` a pass.
The port built each ring already scaled and shattered that, so every corner rounded once more ahead of a push of six centroids, and `288` of the `422` shards stood a pixel off. Shattered in the build's halfwords and scaled after ([the shatter port](../subsystems/renderer/shatter.md#port)), `398` stand on retail's corners, the paired frame differs in `12` pixels of one step, arm 8 reads `.9997` and arm 9 `.9962`. The creature's own re-forming body (`536` `FT3`, page `0x17`) takes its shards on the GTE's eye points. Grade `capture`.
Slippery's arm 10 (`.977`) holds retail's `rand()` words, damage and camera; the recording lacks the rain streaks that lean one way, which is PCSX-Redux's shaded-line routine and not the game's ([its notes](../subsystems/cast-module/notes-summon-holds.md#prot-0920-slippery)).
Viguro's arm-12 bolts, the same ribbon call, land stroke for stroke on retail's, pass for pass, leaving one-pixel fringes along each segment. A RAM image of its lowest frame (vsync `1289`) pairs every bolt packet and all `172` of the green streak packets with the census of the paired tick (`1356`) at a median offset under a pixel, none moved, so the arm's residual is below the packet: the rasteriser's edges, not the geometry.
Theeder's first sweep frame, where retail holds a screen-wide wedge ([its notes](../subsystems/cast-module/notes-seru.md#prot-0904-theeder)). The engine's census on the paired tick (`1193` of the `0x82` film) holds arm 11's exit packet, the core alone from the root `(181, 130)` to the rest tip, which stands behind the eye and saturates to `(-1024, 1023)`; its first fan pair comes a tick later (`1194`) and projects through arm 12's framing (root `(162, 98)`). Retail's frame holds that pair through arm 11's view, so the first sweep pass's packet is both a pass early and a view late against the port's.
The disassembly settles which pass draws what. Arm 11's exit pass arms the instant cut to arm 12's framing (`FUN_801D829C`, frame count `1`, at `0x801F7814`) and then calls the fan routine on the rest tip (`0x801F792C`), which finds the count arm 10 zeroed (`0x801F7760`) and draws the core alone; the pass stores the next arm (`0x801F7F04`) and returns, so nothing of arm 12 runs on it. Arm 12's first pass draws the one pair. Both project through `FUN_800195A8`'s `RotTrans` on whatever matrix the GTE holds.
The recording's frames show what that order makes of the cut: the last charge pass (`244`) is on screen at vsyncs `1141` / `1143` in arm 11's close shot, and the next two shots already hold arm 12's scene with the pair; the exit pass's core-alone frame is never captured. Read so, the cut a module arms shows on the following pass's scene, whose packets project through the view the exit pass drew: retail's paired frame is the first sweep pass, the engine's tick (`1193`) the exit pass, whose scene already shows the cut.
Landing Theeder's module shots a pass late in the engine (a trial over every shot of `0x82`) dropped the film `.998` to `.988`, since every other frame of the film pairs on the cut as the engine lands it; the residual is the pairing of that one frame, not the module. Grade `disassembly` + `capture`.
An arm low on the plain seat alone is the recording's pacing, not the director ([the image table](../tooling/cast-sequence-oracle/image-table.md#a-plain-films-low-arm-can-be-the-recordings)). Grade `capture`.

The arms that closed are in the settled register ([battle](re-settled-threads/battle.md)) and on the [cast module](../subsystems/cast-module/notes-summon-creatures.md) page.

Freed's arm 4 (`0x8A` film, `.906` at its lowest, retail vsync `653`, engine tick `677`) was the scoring instrument, not the arm. Under the PCSX-Redux instrument (`LEGAIA_PSX_CAPTURE_RASTER=pcsx-redux`) the engine drew one-pixel dark and bright lines along the crystals' quad seams that neither the recording nor the engine's console-rule frame shows (`(2, 2, 2)` in 5-bit where retail reads `(24, 31, 31)`).
The crystals are a raised node's far-arm mesh, which retail links as two `GT3` packets fanned on `v0`-`v3`. Emitted as a fan on shared corners, the primitive plan read each pair as one `GT4` in packet order, the instrument took the quad as folded, and its widening margins pointed inward ([the fan's record](../subsystems/renderer-port/gpu-rules.md#a-far-arm-fan-is-two-triangles)).
Drawn as two triangles under the instrument, the seams close; the `0x8A` film reads `.9643` to `.9660`, the `0x90` film, whose creature and floor slab take the same arm, `.9676` to `.9831`, and the enemy set's `teien_berserker_pre_stone_circle__B9` `.9747` to `.9910`. No film and no battle still falls. Grade `disassembly` + `capture`.

Kemaro's bite (PROT 0918) parts by one pass. On the `0x90` film (retail vsync `2303`, engine tick `2204`, `.977`) the frame that first shows the bite's ring and cross still holds the spear in retail, on its way out of the right edge, and the port's spear is gone; the frame before it, retail's spear stands at rest and the port's has started (`.988`). The arm's close stands at `.999`. Arm 19 is the film's other low run (`.973`). Grade `capture`.

The `0x90` film's lowest run was not an arm. The Done band's close-up under the magic-level banner (state `0x51`, retail vsyncs `2611..2647`) read `.75` a pair with the camera equal on every channel the film compares, the pixels parting only on the near floor below row `141`. The band eases the focus height back to `0` from where the cast left it, and retail's floor stands at the focus height, which the port's stood under ([the grid follows the focus](../subsystems/battle-stage-camera/background.md#the-grid-follows-the-focus)).
With the floor lifted the run reads `1.000` and the film `.9636` to `.9676` on retail's steps and words; Rogue Thunder's capture arm `0x6A` band (`.806` over `53` passes) was the same floor, and its film reads `.9740` to `.9911`. No other film of the Seru and enemy sets moves. Grade `disassembly` + `capture`.

`s84`'s Done band (`.66` a pair over `28` passes) was the [camera's](#the-battle-camera-against-retail) yaw ladder, the pass Gizam's release ends priced on the wrong arm; re-priced, the band reads `.99` and up and the film `.9720` to `.9846`. Grade `disassembly` + `capture`.

Ozma's body close-up (`sA0` arms 7 and 8, `.82` a pair) was the creature's quads cut along the wrong diagonal. The creature's node raises `+0x42`, which sends its objects through the table renderer, and that renderer fans each quad from its first corner as two `GT3`s on `v0`-`v3`, each in its own bucket ([a raised actor's quads](../subsystems/renderer/mesh-leaf.md#what-a-raised-0x42-draws)); the port drew them as the dispatcher's `GT4`, cut on `v1`-`v2`.
A RAM image of the arm, drawn by `ot-soft`, reproduces retail's frame to the pixel and holds `169` of the creature's quads as such pairs, and a `--watch` on one packet finds the fan's stores (`0x80027CD8`, `0x80027E68`).
Re-cut on both hosts, every Seru film whose creature raises `+0x42` rises and no film falls: `sA0` `.9735` to `.9967`, `s9E` `.9840` to `.9977`, `s8D` `.9846` to `.9960`, `s8B` `.9910` to `.9957`, `s99` `.9876` to `.9909`, Thunder Needle `.9760` to `.9837`. Grade `disassembly` + `capture`.

**Next step.** For Kemaro, a `--retail-parts` recording of arm 13: which pass first adds to the spear's node, against the port's first step of it ([where a film leaves retail's words](../tooling/cast-sequence-oracle/seru-set.md#where-a-plain-film-leaves-retails-words)).

### The party arts' frame cost

**Known.** What is left of the party arts' films (`scripts/ci/film-sets/arts.txt`) is the frame step, and of the step a handful of passes whose price sits within a few hblanks of the `0x2D1` rung, the cost at which a frame takes one more vsync. The terms read off the PCSX-Redux recordings are the polygon base, the close shot's base, the shout's own pass, a voice line's span in passes, where a shout's polls end, an effect's ring builds and a weapon trail's sweep. The census and the span law price them, both on by default (`WorldToggles::battle_poly_frame_cost`, `battle_frame_span_law`), with the arts shout's seek timing (`World::time_arts_voice_seek`). The paragraphs below state each term and what a trial of the alternatives reads.

**Where the films stand.** On the recording's own steps (`--retail-steps`) the arts set reads `.9944` against `.9835` plain, so the step is worth about `.011` of the set's image. The census on retail's trajectory (`film-step-model.py`) reads retail's step on `.988` of the census-priced passes once retail's raw entries over `0x2BC` are scored (`.998` with them left out, which hid the `0x2D1` rung), the grounded table on `.994`. A plain run reads it on `.980` of frames (`film-step-model.py --plain`), and every cue of the set lands, Tri-Somersault's `0x019` and Super Ironhead's `18` included.

Of the `45` plain passes off retail's step, `13` are frames retail runs over `0x2D0` that the census prices under it (Heaven's Drop, Tri-Somersault's one pass at `713`, the Chains' `0x1F` at `719`, the first loaded pass of a seeking shout), `30` are frames retail runs at `676..719` that the census prices `721..750` (Heaven's Drop, the Flying Knees, the Chains' and Tri-Somersault's `0x20`, Dragon Fangs' lone ghost), and two sit on the `0x1FF` rung in the Done band. The over-priced thirty are the HUD an arts frame shows and the fight's own offset.

Two runs of clamped frames are work the census's flat units do not carry; each is priced by a term of its own, on by default. Frost Breath's eight `0x20` passes carry two texture-`1` ring builds at `38928` cycles each, `36` hblanks ([the ring builds](../subsystems/battle-stage-camera/frame-cost-cd.md#the-ring-builds)); Tri-Somersault's slow-motion `0x1E` passes carry Vahn's sixteen-step weapon-trail sweep, sixteen keyframe decodes a frame, `81` to `106` hblanks where the unit priced `43` ([a weapon trail's sweep](../subsystems/battle-stage-camera/frame-cost-hud.md#a-weapon-trails-sweep)). Without the two terms the arts read `.9862`, a plain run's step on `.979` of frames and `56` passes off; with the HUD and the list walk beside them, `.9912`, `.988` and `33`.

Heaven's Drop keeps `16` of them (`13` with the opt-ins): its late `0x20` frames price `20` to `35` over retail's `687..716` through the dead target's sink with the counts and the walk's own cost matching the interpreter's, the leaves' triangle prices over their leaves' ([what the fitted prices trade](../subsystems/battle-stage-camera/frame-cost-leaves.md#what-the-fitted-prices-trade)).

The over-priced eight are the HUD an arts frame shows, two plaques where the leaves' intercept holds a strike's: priced, with the actor render's list walk, the arts read `.9878`, a plain run's step agrees on `.985` of frames and `41` passes stay off, but two strike films fall past `.01`, so both terms stay opt-in ([the HUD a frame shows](../subsystems/battle-stage-camera/frame-cost-hud.md#the-hud-a-frame-shows)).

Neither fall is a term priced wrong: Frog's strike sits on the `0x1FF` rung under the second blank's interrupt and agrees with retail's step on more passes with the terms than without, and Neo Grude's frames price over retail's before either term ([the second blank's gap](../subsystems/battle-stage-camera/frame-cost-leaves.md#the-second-blanks-gap)). What would let them on is the strikes' per-fight offset, not another term.

No draw term stands behind the worst rows: on the recording's steps Dragon Fangs reads `.997` with its return state at `.995` or over, so neither a separation push (`FUN_80050BB8`) nor a missing effect parts its return from retail's: a plain run's one pass off retail's step is the lone-ghost pass ([the knife edge](../subsystems/battle-stage-camera/frame-cost-hud.md#the-knife-edge-on-retails-own-code)), `716` on retail and `745` on the leaves (`738` with the opt-in terms), on a stretch the fight prices `13` to `22` over retail either side of it, and the clip runs a game tick ahead from there to the Done band; the lowest parts left on those steps are the opening pairs of films that begin inside a shout (Flying Knee's `0x1F`, `.923` over `23` pairs). Grade `capture`.

**The Super Arts' return.** The return state `0x20` of a Super Art opens in slow motion with the ground grid's gate closed and the backdrop pair fading, and a share charged on the backdrop pair's flag charges those frames the grid's walk: `--cd-trace` recordings read them at `2.78` times the leaves' work where every frame that draws the grid reads `3.11`. The share follows the grid's gate ([the backdrop share is the grid's walk](../subsystems/battle-stage-camera/frame-cost-leaves.md#the-backdrop-share-is-the-grids-walk)), and Dragon Fangs' return runs its polled passes on retail's lengths: `.939` against `.923`, Heaven's Drop `.987` against `.973`, Super Ironhead `.996` against `.985`. Grade `disassembly` for the gate, `capture` for the ratios and films.

**The base under a close shot.** `battle_jou_party_gala_super_ironhead_super_open` stands with one Theeder alive and costs `442` hblanks a bare `0x1E` frame, where the action-state table's full-party row is `622`. The census counts what the shot links, so it holds this case: the film's frames are off retail's step on `2` of `223`, both within `25` hblanks of an edge.

**An arts shout's own pass.** The commit that issues the shout costs over `0x2D0` itself (Tri-Somersault's `--cd-trace` recording issues `SeekL` inside frames `1509` and `1539`), and the seek timing loads it ([an arts shout's seek](../subsystems/battle-stage-camera/frame-cost-cd.md#an-arts-shouts-read)). On Slash Kick and Sonic Javelin the shout's first polled frame runs `6` and `7` vsyncs on both sides and the next `8`, but on step `3` where retail's runs `4`: retail's commit frame costs over `0x2D0` (Sonic Javelin's `737` on a `--cd-trace` recording, its `CdlSetloc` / `CdlSeekL` interrupts `8` hblanks of it) and the port's `714`. Adding the three interrupts to the cue pass seats retail's step on Sonic Javelin and the film falls `.9664` to `.9506`, so it is not ported. Grade `capture`.

**A polled frame's length.** On retail's trajectory (`--cd-trace` recordings, each engine pass on the recording's step) a fully polled frame that draws the grid costs `3.11` times the leaves' work at the median, `3.08` to `3.16` film by film, and `2.90` times its own cost less the CD interrupt spans on every film. Over those `356` frames the span lands on retail's vsync count for `.86` at a ratio of `3.1` and `.77` at `3.2` (`frame_clock::ARTS_SHOUT_CENSUS_RATIO_MILLI`). A plain run still reads better at `3.2`: with `3.11` the set's mean reads `.9821` (Tornado Flame `-.0196`, Dragon Fangs `-.0104`), so the default stays ([an arts shout's window](../subsystems/battle-stage-camera/frame-cost-cd.md#an-arts-shouts-window)). Grade `capture`.

Each loaded pass is a knife edge at either ratio: Super Ironhead's first shout prices three frames `1565..1581` where `1558` parts six vsyncs from seven, and a frame a vsync long moves every later pass boundary under the line.

**Where a shout's polls end.** The stop watch pauses the drive `13.7` vsyncs and `12` a thousand of the span past the clip's span, counted from its `CdlReadS` (twenty-six shouts of the arts films' `--cd-trace` recordings, spans `44` to `366`), and the read goes out `3.20` vsyncs after the seek on a seeking shout. The port's window ends there, to the hblank, and the pass the `Pause` lands in runs its remaining work at full speed. The image channel pairs on the game clock and does not move (`.9835` against `.9834`); over the films' `65` strike-state segments the port's ticks stand `52` vsyncs from retail's summed film by film, against `123`, and `8936` in all against retail's `8938`. Grade `capture`.

A module line's polled frames take the same share of the CPU as an arts shout's: the polls' share is one law, and the lines differ in the census's work ([the polls' share is one law](../subsystems/battle-stage-camera/frame-cost-cd.md#the-polls-share-is-one-law)).

**What the census missed under the lines.** With the effect nodes' ring builds and the far-arm parts priced, `3.2` times the leaves' work reads the enemy lines' fully polled spans on retail's count for `.634` of `6200` frames against `.432` ([the ring builds](../subsystems/battle-stage-camera/frame-cost-cd.md#the-ring-builds)). Filmed, the builds and far-arm terms move the four sets by `-.0056` summed over `226` films, and with the polled-leaf price Call Wave's arm 3 falls (`-.046` lone target), its image following the pass the line ends on: the line's end to the pass is what the terms wait on. Grade `capture`.

**The base is the polygons a shot links.** On the arts and strike films retail's unloaded frames read `35 + .181` a linked polygon (rms `39` hblanks, the step right on `.93` of frames held out by film) against the table's rms `84` and `.76`, and the enemy casts' Done-band settles run from `300` to `688` on a full party along the same line. Body triangles, their on-screen share and the ground grid's drawn cells, the counts the world holds, do not predict the linked count held out by film ([the step agreement table](../tooling/cast-sequence-oracle.md#the-step-agreement-table)).

The polygon pricing is the [census](../subsystems/battle-stage-camera/frame-cost-census.md#the-census), on by default on both hosts.

**A voice line's span in passes.** A frame under the polls runs `6` to `9` vsyncs on the recordings and `5` with the span law off, so with it off Tornado Flame's `357`-vsync line covers about `50` of retail's passes and `70` of the port's: its return state `0x20` runs on under the polls and reads `.795`, and the *HYPER ARTS!!* banner, timed on vsyncs, outlasts retail's against the action. The [span law](../subsystems/battle-stage-camera/frame-step.md#a-frames-span) prices the span and is on by default.

Counting the span in passes off the table's work (each loaded pass draining the line by the vsyncs retail's frame would run) reads the enemy sample's step agreement `.860` against `.817` without it, and its films `.9388` against `.9417`: the table's work is too far from a frame's own, and Aluru Cannon's `0x2B`, loaded through all of retail's `317` vsyncs, runs out of line early. What holds is the narrow case: the same count read only at the Done band ([a spent voice line loads no Done-band frame](../subsystems/battle-stage-camera/frame-cost-gpu.md#a-voice-line-loads-no-done-band-frame)).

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

Every pass sits over the modelled decode, by `11` to `50` hblanks, and the decode is not what parts them. Seated in the interpreter, Rage's commit pass costs `709` hblanks on the console clock with its interrupts in, against the `716` recorded: the longer pass reaches one more vertical blank, eighteen hblanks on Mednafen. The steal's first `0x19` commit issues a shout and costs `441` there against the `484` recorded, the clip's polls opening inside it; its first `0x27` runs under those polls whole, `411` against `541` ([the console's clock](../subsystems/battle-stage-camera/frame-cost-console.md#the-consoles-clock)). Grade `capture` for the passes, the emulator's source for the model.

A shout's commands load its own pass from its seek's end, and the port times them there ([the console's clock](../subsystems/battle-stage-camera/frame-cost-console.md#the-consoles-clock)). What stays open is a real console's rate.

**Next step.** A real console's commit pass, as for [its frame cost](#a-real-consoles-frame-cost).

### A summon's opening on Mednafen

**Known.** Priced on a seeking drive, the side-band stage drops `-1` to `5` vsyncs past the module's arm 1 on Orb, Theeder, Nighto and Swordie, where retail drops it `-1` to `9` past ([the side-band token](../subsystems/cast-module/cast-voice.md#the-side-band-token)). Grade `capture`.

The flash's frames are retail's ring law over frames the interpreter reproduces. Frame-stepped Mednafen recordings of both states (`frame-cost-film.py --ram-out`, `captures/film-retail/_w76-s4c/mednafen-0x34/`),
each frame's image seated in the retail interpreter (`battle-cost --frame-image --console-clock --mode irq`), read Mednafen's CPU word `gp+0x3A8` through `0x34` to within `5` hblanks on one-blank frames and `20` under on two-blank ones, the eighteen hblanks a blank Mednafen adds ([a Mednafen frame](../tooling/retail-frame-cost.md#a-mednafen-frame-in-the-interpreter)). Theeder's flash costs `371` falling to `149`, Nighto's `202` falling to `86`. Theeder's ring holds step `3` sixteen passes past the close-up's last `531`, then `2`; Nighto's opens on `3` for a pass, runs `2`, and ends on `1`. Grade `capture`.

The port's opposite steps were the still harness's, not its price. The retail-compare child seats the capture's step (`LEGAIA_BATTLE_FRAME_STEP='3,51'` on Theeder, `'3,52'` on Nighto) with the party cost step off, which is where `2` and `3` came from. Run plain on Mednafen's drive (`LEGAIA_BATTLE_CD_TIMING=mednafen`, the cast-sequence recorder `LEGAIA_DIAG_CAST_SEQ`), the port prices both close-ups `505` then `460` and both flashes a flat `460..462` (`measured_frame_cost`'s full-party row, read off PCSX-Redux's steps): Theeder's flash runs `3` four passes then `2`, Nighto's `2` throughout. Grade `capture`.

The census links what retail links under the flash. The Mednafen state is saved about `22` vsyncs into `0x34`, not on its first pass: the caster's cast clip loops on cursors `128..136` and leaves the loop `20` vsyncs before `0x35` on Mednafen, the port and PCSX-Redux alike, and `0x34` runs `60` vsyncs on the port and on PCSX-Redux's Nighto film (`_w69-seru/films/s85`). Held at that place, the port's census reads `506`, `505`, `498`, `462`, `449`, `437` and `422` where retail's table links `507`, `471`, `461`, `444`, `428` and `398`; both drop to the backdrop's `40` / `41` on the same pass, when the caster's body leaves the draw tick (`FUN_8001ADA4` stops calling the body draw `FUN_80048A08`; seated in the interpreter, `--mode groups`), and both fall to `24` / `25` by `0x35`.
Before that place the port's `1031` packets are three bodies the close-up still frames, which the recording holds no frame of. From it on retail draws the caster's body alone: every other body keeps its lit word (`0x20080200` until `0x35`'s hide), and the draw tick leaves it out, as the port's draw plan does a pass or two later. Grade `capture`.

Priced on the census on the console clock (`WorldToggles::battle_summon_opening_census`, on by default, `LEGAIA_BATTLE_SUMMON_OPENING_CENSUS=0` lowers it), the per-vsync step through `0x33..0x35` against the four Mednafen recordings (`_w73-s21/mednafen-summons`, aligned on `0x35`'s entry) reads `.797` on Nighto against `.464` on the band's row, `.895` on Swordie against `.737`, `.688` on Theeder against `.645`, and `.942` on Orb either way. Nighto's flash runs `3` to `33` vsyncs before `0x35` (retail `34`), then `2`, and enters `0x35` at `1`; Swordie's falls to `1` `13` vsyncs before (retail `16`). Grade `capture`.

Theeder's does not. Retail's close-up tail climbs `488`, `499`, `505`, `506` and `531` on its ring, which holds step `3` sixteen passes past the `531` to `16` vsyncs before `0x35`; the census prices the same passes `476..489` on the console clock (`501..509` on PCSX-Redux's), and its last dear pass is the close-up's first, so the flash falls to `2` `44` vsyncs before. The linked counts agree there (`1574` and `1351` against retail's `1591` and `1350`), so the tail's excess is work the census does not count. Grade `capture`.

Most of that excess is the `summon.dat` read. A frame-stepped recording of the tail with its RAM images (`captures/film-retail/_w76-s4d/mednafen-theeder-tail/`), each frame's image seated in the interpreter (`battle-cost --frame-image --console-clock --mode irq --pad-exchange`), reads Mednafen's word to `-7..+0` hblanks on the passes with the drive paused or seeking (`2911`, `2912`, `2916`, `2922`) and `13`, `15`, `19` and `14` hblanks short on passes while the drive streams the slot's sectors (`DriveStatus 5`, `2.5` sectors a vsync): about `1.9` hblanks a sector, which the interpreter, with no drive, does not run.
The pass the first slot's last sector lands on (`2910`, `CdlPause` issued behind it) reads `37` short, the second slot's (`2921`) `8`. The census's console price stands about `10` hblanks under the interpreter on the tail (`476..480` against `486..493`). Grade `capture`.

A sector term alone would not move the step: it lifts the port's tail to about `495`, under the `512` rung, and the pass that crosses it on retail is the slot's last, whose excess differs between the two slots. Neither is priced.

The default ladder seed reads the same with the census pricing the opening and without it: part C reaches `35` of `35` milestones on its first attempt with no reload either way, part B `140` of `140`. The stream re-deals from the Caruban fight on, so the frames differ (the credits at `17598124` against `18041330`). Grade `capture`.

The `CdlPause`'s completion is not that pass's work. The same recording carries Mednafen's pending command each frame (`frame-cost-film.py`'s `cmd`, `cmd_phase`, `cmd_left`: the drive's `PendingCommand`, its phase and its counter): on the row the pause is issued (`23843`, frame `2910`) the command is already `9` in phase `2` with `1215878` cycles to its second response, and the counter runs out `2.15` vsyncs on (`649756`, `83631`, `0` on the next three rows), inside frame `2911`, whose word the interpreter reads to `-7..+0`. The first response stands ahead of the issue row, so what frame `2910` runs past the interpreter is the issue side: the last sector's interrupt and the poller's `CdControl` up to the first response. Grade `capture`.

Mednafen's completion time is its own estimate, not a console's: `Command_Pause` (`src/psx/cdc.cpp`) writes the first response and returns the delay to the second as `1124584` cycles, plus `CurSector * 42596 / 4500` for the head's place on the disc, plus a random `0..100000` (`PSX_GetRandU32`), doubled at single speed and marked in the source as an approximation. A completion read off a Mednafen recording can therefore move by up to `100000` cycles (`0.18` vsyncs) between two runs of one frame, and only the console can price it. Grade `docs`.

**Next step.** What the first slot's last pass costs retail (`37` hblanks over the interpreter, the second slot's `8`): the cycle the poller issues `CdlPause` at and the cycle its first response lands, against the pass's end of frame, for both slots, to name whether a wait on the first response is the difference.

Answered questions: [settled battle / arts / level-up](re-settled-threads/battle.md), [settled rendering / camera](re-settled-threads/rendering-camera.md), [settled world map](re-settled-threads/world-map.md); falsified readings: [battle](re-do-not-re-walk.md#battle--arts--level-up), [rendering / camera](re-do-not-re-walk.md#rendering--camera).

### The floors of a battle effect's corners

**Known.** Every draw-kind-4 arm falls into one model draw (case 4 at `0x8001B128..0x8001B160` into `0x8001B160`), which loads the camera times the node's scaled rotation with the translation the dispatcher's `MVMVA` stored (`0x8001B240..0x8001B408`) ahead of the leaf's `RTPT`. `ActorGtePlace::node` ports that chain, and it is retail's for the plain nodes read so far:

- The sprite arm's unsplit quads (`FUN_8002A5A4`): Death Game's cards stand on retail's columns, placed there by default (`taiku_puera_death_game` `.9942`; [renderer port](../subsystems/renderer-port/posed-bodies.md#what-else-a-battle-places)).
- The ring builder's far rings (`FUN_80028158`): `s91`'s arm-8 ground discs gain on the chain's pixels (the arm's mean `.9901` to `.9911`, its worst pair `.9213` to `.9297`).
- The ring builder's near fans: a RAM image inside Theeder's arm 9 (`captures/film-retail/_w81-s5d/s82_arm9_ram`, retail vsync `975`) holds `112` ray packets, and `443` of their `448` corners stand on the pixel the chain's divide writes. Read through the primitive census with the rings on their pixels' middles, each corner sits half a pixel past retail's `SX` / `SY` on one plane in screen position (a `0.19%` scale, the host camera's own float read), within `0.07` px; a corner on another pixel would stand a whole pixel off that plane. The five left are one ray's tip.

Grade `disassembly` + `capture`.

What parted the films under the earlier probes was the port's read-back, not the law: the vertex stage reads a placed corner back through the camera's `f32` rows floored to q3.12 and floors the eye point. Both halves of that are closed on the native window.
A PSX-mode battle hands the stage every GTE-placed kind as the eye points the chain holds, under the camera's projection alone, so the stage only divides (`effect_draws::eye_placed`, [what else a battle places](../subsystems/renderer-port/posed-bodies.md#what-else-a-battle-places)); and with the view translation folded as `MVMVA` folds it (`psx_camera::gte_view_translation`) the float read lands on the eye points' pixels.
Filmed strict on retail's steps and words, `s82`, `s87`, `s8F` and `s91` read the same with every kind back on the float read (`LEGAIA_DIAG_FX_EYE=0`) as by default, to the fifth place, identical frames and all. Grade `capture`.

The pixel probes are the float read's alone. `LEGAIA_DIAG_FX_PIXELS` moves a battle kind only once `LEGAIA_DIAG_FX_EYE` has taken it off the eye points, so by default `LEGAIA_DIAG_FX_PIXELS=ring` films those four films identical to the default, and the page, which reads no environment and has no eye path, draws on the float read with the sprite arm's quads on their pixels. On the float read the rings on their pixels' middles still cost `s82` (`.99709` to `.99552`), and every kind on its units (`all,mid`) reads the default to the fifth place: the unit placement no longer buys a film anything. Grade `capture`.

Zenoir's arm-7 rays are camera-relative rings (`+0x52 = 0x380`, the `FUN_8001CF50` arm). Their residual was where they were seated, not their floors ([Seru arms](#seru-arms-low-on-retails-steps)).

**Next step.** The camera-relative arm's own packet read: a RAM image of a `0x780` node against the chain's partial rotation and `0x6000` scale. The enemy sets and the battle stills have not been filmed with every kind back on the float read; that run would say whether the page's float read parts anywhere the window's eye points do not.

## Audio / BGM

| Thread | Status | What is known | What would close it |
|---|---|---|---|
| Why does Theeder's score not subtract out of its recording? | open (narrowed) | One held note of the score is keyed a vsync late against the notes keyed before and after it. Lost sequencer calcs cannot do that: a loss holds every later event alike, so it never shortens the gap between two notes. Grade `disassembly` + `capture`. | What holds one key-on a vsync with the score's clock unchanged, since neither a lost calc nor an accumulator writer can (every one runs inside the calc or under its lock): a mednafen state ahead of the cast, run with that voice's KON and KOFF bits watched ([write-up](#why-does-theeders-score-not-subtract-out-of-its-recording)). |

Answered questions: [settled audio](re-settled-threads/audio.md); falsified readings: [audio / sound driver](re-do-not-re-walk.md#audio--sound-driver).

### Why does Theeder's score not subtract out of its recording?

**Known.** `theeder_summon_mid_cast` reads `0.71` on the [cast channel](../subsystems/audio/pcm.md#the-cast-channel)
with the state's [Monaural](../subsystems/audio/pcm-cast.md#the-monaural-states) seated and its cast offset free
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
parked KON: the KON path never defers ([a key-on is never deferred](../subsystems/audio/trace-oracle.md#a-key-on-is-never-deferred)).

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
paths), and neither runs across a cast whose score plays on. `FUN_8006688C`'s two callers that no
`jal` reaches are inside the calc or nowhere. The note callback `FUN_80061B24` is stored at
`_DAT_801CD220` by `FUN_80026234` (`0x80026238..0x80026240`, the only reference to it in the
executable or any PROT entry), and that slot is read only by the event reader `FUN_80063CEC`
(`0x80063E54`, `0x80063F98`) into its `jalr` at `0x80063FA0`, under the calc's
`0x80063068` into `FUN_80063974`, `FUN_800639A0` and `0x80063A58`. The selector-`0x21` key-off
`FUN_80066AC4` has no reference at all: no `jal`, `j`, branch, address word or `lui` pair names it
in the executable or in any of the `1234` images of the PROT sweep
(`find-address-word-refs.py --prot`). So no writer runs off the lock to put the flushed note
back. Grade `disassembly`.

**The score keys on time outside the fight.** Retail playing `2013` from a mednafen field state (`audio-pcm-tracks.py`, the track word stored into `mei_house_inside`) keys every flush of its first `42` s on the render's vsync: the note fit reads `0` of `379` flushes a vsync off, and the state's bars (event `443`) lie inside them. So the late note is not the score's or libsnd's at those bars on that emulator; it is something the fight does. Grade `capture`.

**Next step.** A state from the mednafen battle that leads into `theeder_summon_mid_cast`, run with
that voice's KON and KOFF bits and its envelope watched per vsync: whether its note keyed once a vsync
late or keyed on time and keyed again (a re-key looks the same at the state). The library holds no
state of that fight before the cast, and neither do the emulator's own slots and their backups (none
is on `jouind` with the state's party and Gilium HP); a new mednafen Theeder cast filmed from its fight's start is the way left.

## Title / boot / overlays

No open threads. Answered questions: [settled title / boot / overlays](re-settled-threads/title-boot-overlays.md); falsified readings: [title / boot / overlays](re-do-not-re-walk.md#title--boot--overlays), [no overlay function lives below `0x801CE818`](re-do-not-re-walk.md#no-overlay-function-lives-below-0x801ce818).

## Containers / data blobs

No open threads. Answered questions: [settled measurement + corpus](re-settled-threads/measurement-corpus.md), [settled animation](re-settled-threads/animation.md); falsified readings: [containers / placeholder slots](re-do-not-re-walk.md#containers--placeholder-slots).

## Measurement + tooling

One live hunt, and it is about the instruments rather than the game: a capture-graded
claim is only as good as the save state it was measured on.

| Thread | Status | What is known | What would close it |
|---|---|---|---|
| Which save-state library entries still hold a patched executable? | open (narrowed) - audited and tagged; the rest need human play | A state made on a patched disc keeps that build's `SCUS_942.54` in RAM forever. `patch_taint_audit.py` tags each state's `resident_patch`; the S1..S5 anchors, `first_town_interactive` and `teien_field_run` are re-shot retail ([taint](../tooling/pcsx-redux-automation.md#patched-disc-taint)). Grade `capture`. | Re-shooting the [family table](../tooling/pcsx-redux-automation/patched-disc.md#resident-patch-families-in-the-save-state-library)'s states on an unpatched image closes it: `rikuroa_*`, `dolk2_market_noa`, `minigame_*_pcsx`, `cort_evolved_*`, `battle_gaza2_*` with `gaza2_pre_neo_star_slash`, and mednafen's `overworld_battle_bg_angle_*`. |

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
