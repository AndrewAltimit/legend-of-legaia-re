# Open reverse-engineering threads

This page lists the open reverse-engineering **questions** about Legaia's
runtime: what is known about each, what remains, and what evidence would close
it. It is the first page of a three-page register. Most questions about the retail game are already answered and are on the settled and falsified pages.

<a id="what-this-page-is-for"></a>

## How the register is organised

Look here before starting work on a question. If it is not on this page, it is
probably already answered or disproved, and is on one of the other two pages below.

| Page | Holds | Read it when |
|---|---|---|
| This page | Open questions: `open`, `partial`, `mostly resolved` | You are picking up work, or want to know whether a question is still contested. |
| [`re-settled-threads.md`](re-settled-threads.md) | Answered questions, each with an evidence grade | You need the answer to something, or you are about to build on a claim and want to know how strong its evidence is. |
| [`re-do-not-re-walk.md`](re-do-not-re-walk.md) | Falsified hypotheses, with the reasoning | A reading of the bytes looks obvious and you want to check nobody has already disproved it. |

A closed thread leaves this page: its answer moves to the settled register, and
a reading it disproved moves to the falsified register with its reasoning.
Nothing on any of the three pages counts ports, tests, or coverage. Captures
and disassembly dumps are in the linked docs and under `ghidra/scripts/funcs/`.

## What an evidence grade means

Every settled row has one of four grades, which names the kind of evidence it cites:

| Grade | The row cites |
|---|---|
| `disassembly` | Instructions, addresses, opcode encodings, branch or store sequences. The strongest grade. |
| `capture` | A runtime capture, save state, probe, firehose, or disc-derived oracle. |
| `decompiled-C` | Ghidra's C output, a `FUN_x(...)` call signature, a Ghidra label or plate comment, or a claim about store order / store count / a boolean operator with no instruction behind it. |
| `inference` | Reasoning from surrounding facts, corpus absence, or analogy, with no direct evidence cited. |

`decompiled-C` marks a claim **nobody has confirmed against instructions**; it does not mean the
claim is known to be wrong. The decompiled C is approximate: dropped register arguments, `||`
printed as nested `if`s, reordered or omitted stores, and hand-written Ghidra annotations read as
fact have each put a wrong statement on these pages. The catalogue of those rendering artifacts,
which is also the grading rubric, is [`ghidra.md` § decompiler
artifacts](../tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims). Before
building on a `decompiled-C` row, derive it again from the disassembly.

## Status conventions

| Status | Meaning |
|---|---|
| **open** | Under investigation. A concrete next step exists; the row names it. |
| **partial** | The main result is known; a smaller question remains. |
| **mostly resolved** | The mechanism is known; one part is unconfirmed. |

A row may qualify the status in parentheses - `partial (transcode closed)`,
`open (narrowed)` - to say how far it got.

## How a thread is laid out

Each area below holds a table of one-line rows with four cells: the question,
its status, what is known with its evidence grade, and the concrete next step
that would close it. The recordings, scores and trials behind a row are on the
subsystem page its last cell links to, which also lists the explanations that
were ruled out. An area with no open question says so and links to the settled
and falsified pages for that area.

Scores are per film, with `1.000` meaning every compared frame is identical to
retail's. A vertical sync (*vsync*) is one sixtieth of a second, and a *hblank*
is one scanline, `263` to a vsync. The *frame step* is the number of vsyncs a
game frame lasts.

## Which timing a measurement is on

Several threads ask how long a frame takes, and the answer depends on the
machine. The port can run on three timings:

| Timing | Used by | CPU and CD drive |
|---|---|---|
| Console | Play, in the desktop window and in the browser | CPU costs use the R3000's clock as Mednafen models it, in battles and in field scenes, and a field frame also waits for the GPU. The drive answers a command at the average psx-spx gives for hardware, so a voice line slows a battle by about a ninth. |
| PCSX-Redux | The films, the still comparisons and the test harnesses, because the recordings they are scored against come from that emulator | Two cycles an instruction. The drive answers much faster, so the game polls it more often, and a voiced frame costs about three times its own work. |
| Mednafen | Comparisons with a Mednafen capture | The R3000's clock, with that emulator's own drive. |

A score or a step count on this page is on PCSX-Redux's timing unless it names
another. A player does not see those frame lengths: casts and arts with voice lines run faster in play, and so
do the overworld and the heavier field scenes. The two share the port's count of a frame's work, so a fix to
that count reaches both. The console timing agrees with Mednafen's recordings. No recording from real hardware exists yet, which is
[one of the threads](#battle--rendering). The toggles are in [frame-cost
settings](../subsystems/engine/knobs-frame-cost.md), and the machines are
compared in [emulator timing](../tooling/emulator-timing.md).

## Field / locomotion

| Thread | Status | What is known | What would close it |
|---|---|---|---|
| Why do some long cutscenes run at a different speed from retail? | open (narrowed to frames within two hblanks of a threshold) | All `63` filmed scenes end within `4` vsyncs of retail, and the camera differs on `282` of the set's `194607` vsyncs; the long story scenes are off on `5711` of `144697`. On retail's own steps and `rand()` words the two sets are off on only `16` and `286`, so nearly all of it is frames priced on the wrong side of a step threshold. Grade `capture`. | The last `1` or `2` hblanks on the frames near a threshold (`conc3_ceremony` at `797..801`, `korb3` at `672..750`, `genesis_vozz_touch` at `926`), and the loads that end `2` or `3` vsyncs off (`map01` to `garmel`, `juui1` to `rugi`) ([measurements](../subsystems/cutscene/film-pacing-notes.md)). |

Answered questions: [settled field / locomotion](re-settled-threads/field.md), [settled text / dialog](re-settled-threads/text-dialog.md); falsified readings: [field / locomotion](re-do-not-re-walk.md#field--locomotion), [menus / UI](re-do-not-re-walk.md#menus--ui).

## Battle / rendering

Most open questions in this area are about timing. The port's battle frames show retail's poses, and what still differs between a film and its recording is the vsync on which a frame appears. This depends on the frame step, which depends on the cost of the frame. The port computes a *price* for each frame in place of measuring its cost ([frame step](../subsystems/battle-stage-camera/frame-step.md)).

| Thread | Status | What is known | What would close it |
|---|---|---|---|
| Why do some battle frames fall on the wrong side of a frame-step threshold? | open (unit prices and poll shares settled, single passes left) | The optional table built from retail's cycle counts drifts less from the recordings than the default price on every film set: `1.173` vsyncs against `1.561` over `823` films. It stays off, because `38` films drift more with it and four battle ends score below their baseline. Twelve arts films run a vsync or two short under their shout, so a small cost is probably missing there. The others stand within a few hblanks of a threshold. Grade `capture`. | The cost missing under a shout, then the ropeway's kill and the single passes left ([the films](../subsystems/battle-stage-camera/frame-cost-case-notes.md#pace-on-the-film-sets)). |
| How long does a battle frame take on a real console? | partial (both emulators measured, no console) | The GPU half is modelled with no free constant. For the CPU and the CD drive the two emulators differ: on Mednafen's CPU model a battle pass costs `.93` of PCSX-Redux's cycles, and the drive's response differs about tenfold. Play uses the console figures above, which no hardware recording has confirmed, and a summon keeps its recorded steps there: priced on its frames' work, its long voiced arms run up to a step faster than Mednafen's. Grade `capture`. | A real console's ring of frame costs (`0x80084098`) through a full party's strike and a cast's voice ([what a recording would settle](../subsystems/battle-stage-camera/frame-cost-console.md#a-real-consoles-frame-cost)). |
| What is left of the Seru films' scattered pixels? | open (narrowed to 10 frames on three films) | Nine of the twelve films are identical to retail on every compared frame. `s95`, `s9F` and `jou_noa_triple_lizard_open` differ on `2` to `4` compared frames each, by `4` to `288` pixels. Grade `disassembly` + `capture`. | Retail's packet table at those frames, compared with the port's draw order, as was done for Scale Lizard's rocks ([the films](../subsystems/cast-module/notes-seru-films.md#scattered-pixels)). |

Answered questions: [settled battle / arts / level-up](re-settled-threads/battle.md), [settled rendering / camera](re-settled-threads/rendering-camera.md), [settled world map](re-settled-threads/world-map.md); falsified readings: [battle](re-do-not-re-walk.md#battle--arts--level-up), [rendering / camera](re-do-not-re-walk.md#rendering--camera).

## Audio / BGM

Answered questions: [settled audio](re-settled-threads/audio.md); falsified readings: [audio / sound driver](re-do-not-re-walk.md#audio--sound-driver).

No open threads.

## Title / boot / overlays

No open threads. Answered questions: [settled title / boot / overlays](re-settled-threads/title-boot-overlays.md); falsified readings: [title / boot / overlays](re-do-not-re-walk.md#title--boot--overlays), [no overlay function lives below `0x801CE818`](re-do-not-re-walk.md#no-overlay-function-lives-below-0x801ce818).

## Containers / data blobs

No open threads. Answered questions: [settled measurement + corpus](re-settled-threads/measurement-corpus.md), [settled animation](re-settled-threads/animation.md); falsified readings: [containers / placeholder slots](re-do-not-re-walk.md#containers--placeholder-slots).

## Measurement + tooling

No open threads. Answered questions: [settled measurement + corpus](re-settled-threads/measurement-corpus.md); falsified readings: [measurement readings](re-do-not-re-walk.md#measurement-readings).

## Recently corrected

These readings were recently disproved against the disassembly or a capture.
They are listed here because work done on the basis of an old reading may need
checking. Older corrections leave this list and keep their row in the
[settled](re-settled-threads.md) or [falsified](re-do-not-re-walk.md) register.

- Theeder's music: the sequencer misses one update, and no individual note is late. Three held
  notes on one tone had been read as `151`, `91` and `69` vsyncs old, which a missed update cannot
  explain, because it does not shorten the gap between two notes. Those ages were derived from the
  voices' positions in a looped tone. Two of the three notes were keyed together `813` vsyncs
  earlier and had looped. One missed update between them and the next note reproduces the samples
  of all nine held voices in the save state
  ([settled](re-settled-threads/audio.md#what-keyed-theeders-held-notes-apart)).
- Cutscene camera cut in `conc2` `P2[12]`: the port's cost for the decoration and ground passes
  had been read as ten hblanks too low. Those passes cost what retail's do. The frame itself is
  `522` hblanks from the `VSync` return, which passes the vblank `526` hblanks into its vsync
  pair, so it takes three vsyncs. `uru`'s "ten-body actor pass" had a similar cause: every pass is
  slightly short, measured against a save state from another emulator core
  ([settled](re-settled-threads/field/camera-render.md#threads)).
- Party leader swap: a script can swap the leader without a button press. The swap controller
  `FUN_801D27E0` had been read as reacting only to the Square button. Its state-0 case also
  responds to the leader's presence flag while a script is running (`0x801D294C..0x801D2990`), and `nilboa`'s tunnel ending and its Delilas intro change the leader through it ([the leader's
  flag](../subsystems/cutscene/script-helpers.md#a-script-hands-control-on-by-raising-the-leaders-flag)).
- Light beams in the dance hall: the error over the stage sign came from the draw order. The
  earlier reading attributed it to the pass that draws the beams. A packet-by-packet comparison
  shows the engine's beams at retail's corners. Retail's ordering table links them nearer than the
  sign's letters and draws them over it, while the port's per-pixel depth test cut them off at the
  sign. The hall goes through the field's per-prim leaves (`FUN_80043390`), so PSX mode links it
  per primitive (its floor records at their farthest corner) and `minigame_dance_retail_go_out`
  reads `1.000` ([settled](re-settled-threads/rendering-camera.md#threads)).
- Cost of the pad read: the controller exchange takes about half of the vertical blank's interrupt
  time. The notes on the interpreter, which skips the SIO exchange, had described it as small. A
  PCSX-Redux profile of the handler `FUN_8006D030` (which the kernel runs when the verifier
  `FUN_8006CFC8` returns `1`) reads `12658` cycles a blank, flat, against the handler's own
  `12700`. That is `5.9` hblanks a blank that no interpreter run had included ([a pass's
  window](../tooling/retail-frame-cost.md#a-passs-window-and-its-interrupts)).
- Depth of semi-transparent quads: a quad is linked at the mean of its four corners. The port's
  blend pass had used each triangle's centroid, read as "the GTE avg-Z the table bins on"; the
  quad leaf `FUN_80043C6C` runs `AVSZ4` over all four saturated `SZ` (`0x80043D58`), so both halves of a split quad have the same depth. On Mystic Shield's degenerate fan quads, the centroid drew the pit
  over the smoke ([renderer
  port](../subsystems/renderer-port/link-order.md#the-battle-sorts-by-each-primitives-link)).
- Range check in Zenoir's summon: the creature cannot step over its target. The earlier reading
  computed the range window from the target's size alone (`14 * 16`, 448 across) against a
  510-unit stride. `FUN_8004E2F0(7, victim)` also sums the creature's size, read off its cast
  record through `0x801C9348[4]` (`30` for Zenoir), so the window is
  `(30 + 14) * 3 / 5 * 16 = 416` either side, and case 8 exits on every walk ([settled
  battle](re-settled-threads/battle.md)).
- Victory pose: it is played by the party member who finished the fight. The action state
  machine's victory case writes the acting slot `ctx[+0x13]` last: `FUN_801E295C`'s `s5` is
  `ctx + 0x11` (`0x801E2994`), so its `sb v1,0x2(s5)` stores (`0x801E66EC`, `0x801E6740`,
  `0x801E6760`) are `ctx[+0x13]` stores. A search for `0x13(` offsets missed them, which led to
  the reading that the leader poses
  ([settled](re-settled-threads/battle/actions.md#battle-end---the-results-sequencers-timeline-and-who-strikes-the-pose)).
## Adding a thread

A thread belongs here when:

1. There is something *specific* that would close it - a probe to run, a dump to read, a function to port. "Generally understand X better" cannot be closed and does not qualify.
2. The next step is non-obvious from the code or git log. If `grep` finds it, no row is needed.
3. The detail is elsewhere (a docs page, a disassembly dump). The row links to the analysis and does not repeat it.

A row states three things plainly: the question, what is known with the grade of the evidence behind it, and the next step. A question without a next step does not belong here, and a measurement without a question belongs on the page of the subsystem it measures.

When the thread closes, move its answer to the matching area of [`re-settled-threads.md`](re-settled-threads.md) with an evidence grade, move any reading it disproved to [`re-do-not-re-walk.md`](re-do-not-re-walk.md) with its reasoning, and delete the row here. Do not leave a "closed here" note behind: this page lists only open questions.

## Related pages

- [`re-settled-threads.md`](re-settled-threads.md) - the answered questions, each with an evidence grade. Check here before opening a thread.
- [`re-do-not-re-walk.md`](re-do-not-re-walk.md) - the falsified hypotheses, with their reasoning.
- [`docs/tooling/port-catalog.md`](../tooling/port-catalog.md) - per-function dumped x documented x ported x ignored axes. `port-catalog.py --missing-ports` is the function-level companion to this page's question-level index.
- [`docs/reference/functions.md`](functions.md) - canonical function directory; look up here what a `FUN_<addr>` mentioned in a row does.
- [`scripts/ci/port-catalog-ignore.toml`](../../scripts/ci/port-catalog-ignore.toml) - addresses explicitly *not* worth investigating (statically-linked PsyQ infra). None of them is on this page.
- [`docs/tooling/worklist-classification.md`](../tooling/worklist-classification.md) - classifies each `--missing-ports` row by whether it is a portable function entry at all. `INTERIOR`, `SHARED_TAIL`, `DUPLICATE` and `VA_ALIASED` rows are not work.
- [`docs/tooling/call-target-integrity.md`](../tooling/call-target-integrity.md) - why a decoded `jal` target depends on the bytes and not on the load base, and the one dump window whose targets therefore cannot be trusted.
- [`docs/subsystems/vm-inventory.md`](../subsystems/vm-inventory.md) - every VM-shaped subsystem with its op space, port status and whether anything live calls the port.
- [`docs/tooling/ghidra.md` § decompiler artifacts](../tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims) - the C-rendering artifacts that have caused false claims in these docs.
