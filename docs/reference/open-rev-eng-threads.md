# Open reverse-engineering threads

This page lists the open reverse-engineering **questions** about Legaia's
runtime: what is known about each, what remains, and what evidence would close
it. It is the shortest page of a three-page register, because most questions
about the retail game are answered and are on the settled and falsified pages.

<a id="what-this-page-is-for"></a>

## How the register is organised

Look here before starting work on a question. If it is not on this page, it is
probably already answered or disproved, and one of the two companion pages
below holds it.

| Page | Holds | Read it when |
|---|---|---|
| This page | Open questions: `open`, `partial`, `mostly resolved` | You are picking up work, or want to know whether a question is still contested. |
| [`re-settled-threads.md`](re-settled-threads.md) | Answered questions, each carrying an evidence grade | You need the answer to something, or you are about to build on a claim and want to know how firmly it is pinned. |
| [`re-do-not-re-walk.md`](re-do-not-re-walk.md) | Falsified hypotheses, with the reasoning | A reading of the bytes looks obvious and you want to check nobody has already disproved it. |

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
| Console | Play, in the desktop window and in the browser | The CPU is priced on the R3000's clock as Mednafen models it. The drive answers a command at the average psx-spx gives for hardware, so a voice line slows a battle by about a sixteenth. |
| PCSX-Redux | The films, the still comparisons and the test harnesses, because the recordings they are scored against come from that emulator | Two cycles an instruction. The drive answers much faster, so the game polls it more often, and a voiced frame costs about three times its own work. |
| Mednafen | Comparisons with a Mednafen capture | The R3000's clock, with that emulator's own drive. |

A score or a step count on this page is on PCSX-Redux's timing unless it names
another. A player does not see those frame lengths: voiced casts and arts run
quicker in play. The two share the port's count of a frame's work, so a fix to
that count reaches both. No recording from real hardware exists yet, which is
[one of the threads](#battle--rendering). The toggles are in [frame-cost
settings](../subsystems/engine/knobs-frame-cost.md), and the machines are
compared in [emulator timing](../tooling/emulator-timing.md).

## Field / locomotion

| Thread | Status | What is known | What would close it |
|---|---|---|---|
| Why do some long cutscenes run at a different speed from retail? | open (narrowed to a few films' frame cost) | Of `63` filmed scenes, `62` end within `4` vsyncs of retail, and the camera differs on `1.0%` of the set's vsyncs. What differs is in frames whose cost is close to a step threshold, where a few hblanks decide the length. The films are `korb3` `P2[2]` and three of `uru`'s. Grade `capture`. | The `7` hblanks that `korb3`'s effect actors cost over the port's price, then the part ticks in `uru`'s emitter beat ([measurements](../subsystems/cutscene/film-pacing-notes.md)). |

Answered questions: [settled field / locomotion](re-settled-threads/field.md), [settled text / dialog](re-settled-threads/text-dialog.md); falsified readings: [field / locomotion](re-do-not-re-walk.md#field--locomotion), [menus / UI](re-do-not-re-walk.md#menus--ui).

## Battle / rendering

Most open questions in this area are about timing. The port's battle frames show retail's poses, and what still differs between a film and its recording is the vsync on which a frame appears. That follows from the frame step, which follows from the cost of the frame. The port computes a *price* for each frame in place of measuring its cost ([frame step](../subsystems/battle-stage-camera/frame-step.md)).

| Thread | Status | What is known | What would close it |
|---|---|---|---|
| Why do some battle frames fall on the wrong side of a frame-step threshold? | open (measured) | The port's count of a frame's primitives matches retail's. The prices per unit do not: they charge triangles too much and quads too little, so a fight with an unusual mix is priced high or low throughout. It decides the strikes of Neo Grude, King Frog and Mush Mush, most of the arts' missed passes and Koru's voiced arm 4. An opt-in table built from retail's own cycle counts is nearer on every film set, but lowers twelve films. Grade `capture`. | A set of unit prices that holds on a fight off the average mix, checked on the Neo Grude, King Frog and Mush Mush strikes and on Koru's arm 4 ([measurements](../subsystems/battle-stage-camera/frame-cost-fight-offset.md)). |
| How should the port price a full party's bodies on a summon? | mostly resolved (retail's cost is known; the port does not add it) | The summon hides the party but its members still tick: a battle animation tick each and a facial animator for each party member, `8` to `9` hblanks a frame, which a voiced arm stretches about threefold. Grade `capture`. | Summon arm tables that hold costs and not steps, so the bodies' work can be added, checked on the full-party Barra and Gimard films ([measurements](../subsystems/battle-stage-camera/frame-cost-summon-films.md#a-full-partys-cost-on-a-summon-arm)). |
| How long does a battle frame take on a real console? | partial (both emulators measured, no console) | The GPU half is modelled with no free constant. For the CPU and the CD drive the two emulators disagree: on Mednafen's CPU model a battle pass costs `.93` of PCSX-Redux's cycles, and the drive's response differs about tenfold. Play uses the console figures above, which no hardware recording has confirmed. Grade `capture`. | A real console's ring of frame costs (`0x80084098`) through a full party's strike and a cast's voice ([what a recording would settle](../subsystems/battle-stage-camera/frame-cost-console.md#a-real-consoles-frame-cost)). |
| Why do two Seru arms still score about `.99` on retail's steps? | mostly resolved (every lower arm explained) | Replayed on retail's frame steps and random numbers, each arm of the Seru films that scored low has a known cause in the port, the recording emulator or the comparison. Arm 6 of `s9D` (`.990`) and arm 6 of `s85` (`.989`) are the lowest left and have not been looked at. Grade `disassembly` + `capture`. | A RAM image of the pass behind each arm's lowest frame, its packets compared with the port's ([the arms](../subsystems/cast-module/notes-seru-films.md)). |
| Why does the flash of Theeder's summon end early on Mednafen's timing? | mostly resolved (retail's frames accounted for; the port's price is short) | The port runs retail's steps through the opening of Nighto's and Swordie's summons. On Theeder the last close-up passes also carry the sectors of the `summon.dat` read and one more vertical blank, and the port prices neither. Its own price is about ten hblanks low there too. Grade `capture`. | The disc read's sectors and the extra blank priced on the last close-up passes, over a price that matches the interpreter's ([measurements](../subsystems/battle-stage-camera/frame-cost-summon-films.md#a-summons-opening-on-mednafen)). |
| Which frames outlast their step with no voice or data read running? | open (measured on Eye Beam) | `VSync` waits on the step the frame before stored, so a pass whose own cost lifts the step takes a vsync more. Eye Beam's state `0x2B` runs `113` vsyncs on retail and `111` on the port, from two such passes. Grade `disassembly` + `capture`. | A rule that marks Eye Beam's two passes and leaves Genocidal Cannon's two alone ([measurements](../subsystems/battle-stage-camera/frame-cost-summon-films.md#frames-that-outlast-their-step)). |
| Which light does effect-model library entry 2 shade under, and leave behind? | open | Entry 2 of `etmd.dat` is a light-source model (flags `0x12`). `FUN_8001ADA4` loads a light matrix folded with the part's rotation for it, which a later draw of Gala's weapon `0x19` would keep. The port draws the model at the neutral colour. Grade `disassembly`. | A recording of an action that uses move-power record 3 (`0x06`, `0xCC` or `0xEC`), with `autorun_battle_light_matrix.lua` ([lighting](../subsystems/renderer/lighting.md#light-source-rows-in-battle)). |
| Why is Evil Seru Magic's sky one step brighter than retail's on one arm-28 frame? | open (narrowed to one additive layer) | At vsync `4488` retail's sky reads `30` under the white fade and the port's `31`. No stage primitive reaches those rows, and retail's tables link one additive textured quad there from `4486`. Grade `capture`. | The pass on which that quad first draws, in retail and in the port ([the frame](../subsystems/cast-module/notes-enemy-casts-late.md#sky-under-the-white-fade)). |

Answered questions: [settled battle / arts / level-up](re-settled-threads/battle.md), [settled rendering / camera](re-settled-threads/rendering-camera.md), [settled world map](re-settled-threads/world-map.md); falsified readings: [battle](re-do-not-re-walk.md#battle--arts--level-up), [rendering / camera](re-do-not-re-walk.md#rendering--camera).

## Audio / BGM

Answered questions: [settled audio](re-settled-threads/audio.md); falsified readings: [audio / sound driver](re-do-not-re-walk.md#audio--sound-driver).

No open threads.

## Title / boot / overlays

No open threads. Answered questions: [settled title / boot / overlays](re-settled-threads/title-boot-overlays.md); falsified readings: [title / boot / overlays](re-do-not-re-walk.md#title--boot--overlays), [no overlay function lives below `0x801CE818`](re-do-not-re-walk.md#no-overlay-function-lives-below-0x801ce818).

## Containers / data blobs

No open threads. Answered questions: [settled measurement + corpus](re-settled-threads/measurement-corpus.md), [settled animation](re-settled-threads/animation.md); falsified readings: [containers / placeholder slots](re-do-not-re-walk.md#containers--placeholder-slots).

## Measurement + tooling

One question is open. It concerns the save states used for measurement: a claim graded
`capture` depends on the save state it was measured on.

| Thread | Status | What is known | What would close it |
|---|---|---|---|
| Which save-state library entries still hold a patched executable? | open (narrowed) - audited and tagged; the rest need human play | A state made on a patched disc keeps that build's `SCUS_942.54` in RAM forever. `patch_taint_audit.py` tags each state's `resident_patch`; a run over the library finds every labelled tainted state tagged and no tagged state clean ([taint](../tooling/pcsx-redux-automation.md#patched-disc-taint)). Grade `capture`. | Re-shooting the [family table](../tooling/pcsx-redux-automation/patched-disc.md#resident-patch-families-in-the-save-state-library)'s states on an unpatched image closes it: `rikuroa_*`, `dolk2_market_noa`, `minigame_*_pcsx`, `cort_evolved_*`, `battle_gaza2_*` with `gaza2_pre_neo_star_slash`, and mednafen's `overworld_battle_bg_angle_*`. |

Answered questions: [settled measurement + corpus](re-settled-threads/measurement-corpus.md); falsified readings: [measurement readings](re-do-not-re-walk.md#measurement-readings).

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
  responds to the leader's presence flag while a script is running (`0x801D294C..0x801D2990`),
  which is how `nilboa`'s tunnel ending and its Delilas intro change the leader ([the leader's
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
  `12700`: `5.9` hblanks a blank that no interpreter run had carried ([a pass's
  window](../tooling/retail-frame-cost.md#a-passs-window-and-its-interrupts)).
- Depth of semi-transparent quads: a quad is linked at the mean of its four corners. The port's
  blend pass had used each triangle's centroid, read as "the GTE avg-Z the table bins on"; the
  quad leaf `FUN_80043C6C` runs `AVSZ4` over all four saturated `SZ` (`0x80043D58`), so a split
  quad's halves share one key. On Mystic Shield's degenerate fan quads, the centroid drew the pit
  over the smoke ([renderer
  port](../subsystems/renderer-port/link-order.md#the-battle-sorts-by-each-primitives-link)).
- Range check in Zenoir's summon: the creature cannot step over its target. The earlier reading
  computed the range window from the target's size alone (`14 * 16`, 448 across) against a
  510-unit stride. `FUN_8004E2F0(7, victim)` also sums the creature's size, read off its cast
  record through `0x801C9348[4]` (`30` for Zenoir), so the window is
  `(30 + 14) * 3 / 5 * 16 = 416` either side, and arm 8 exits on every walk ([settled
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
2. The next step is non-obvious from the code or git log. If `grep` would surface it, no row needed.
3. The detail lives elsewhere (a docs page, a disassembly dump). The row links to the analysis and does not repeat it.

A row states three things plainly: the question, what is known with the grade of the evidence behind it, and the next step. A question without a next step does not belong here, and a measurement without a question belongs on the page of the subsystem it measures.

When the thread closes, move its answer to the matching area of [`re-settled-threads.md`](re-settled-threads.md) with an evidence grade, move any reading it disproved to [`re-do-not-re-walk.md`](re-do-not-re-walk.md) with its reasoning, and delete the row here. Do not leave a "closed here" note behind: this page lists only open questions.

## Related pages

- [`re-settled-threads.md`](re-settled-threads.md) - the answered questions, each with an evidence grade. Check here before opening a thread.
- [`re-do-not-re-walk.md`](re-do-not-re-walk.md) - the falsified hypotheses, with their reasoning.
- [`docs/tooling/port-catalog.md`](../tooling/port-catalog.md) - per-function dumped x documented x ported x ignored axes. `port-catalog.py --missing-ports` is the function-level companion to this page's question-level index.
- [`docs/reference/functions.md`](functions.md) - canonical function directory; the place to learn what a `FUN_<addr>` mentioned in a row does.
- [`scripts/ci/port-catalog-ignore.toml`](../../scripts/ci/port-catalog-ignore.toml) - addresses explicitly *not* worth investigating (statically-linked PsyQ infra). Disjoint from this page.
- [`docs/tooling/worklist-classification.md`](../tooling/worklist-classification.md) - classifies each `--missing-ports` row by whether it is a portable function entry at all. `INTERIOR`, `SHARED_TAIL`, `DUPLICATE` and `VA_ALIASED` rows are not work.
- [`docs/tooling/call-target-integrity.md`](../tooling/call-target-integrity.md) - why a decoded `jal` target is a property of the bytes, not the load base, and the one dump window whose targets are therefore untrustworthy.
- [`docs/subsystems/vm-inventory.md`](../subsystems/vm-inventory.md) - every VM-shaped subsystem with its op space, port status and whether anything live calls the port.
- [`docs/tooling/ghidra.md` § decompiler artifacts](../tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims) - the C-rendering artifacts that have each put a false claim into these docs.
