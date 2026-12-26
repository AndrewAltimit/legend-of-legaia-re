# The porting method, step by step

This project ports Legend of Legaia by writing a new engine in Rust that loads
the original game's data. The engine contains none of the original's code. Each
behaviour has to be found in the original, written down, written again in Rust,
and compared with the original. This page goes through that work in seven steps.
[Three ways to port a game](decomp-recomp-reimplementation.md) compares this
route with the others.

*Retail* means the original game as it was sold. The user supplies the disc, no
Sony-owned bytes are committed or shipped, and the engine extracts what it needs
when it runs. The
[glossary](https://andrewaltimit.github.io/legend-of-legaia-re/reference/glossary.html)
defines the project's other terms.

The [site
page](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/porting-by-reimplementation.html)
covers the same material with diagrams.

<a id="the-method-at-a-glance"></a>

## Overview

1. **[1. Document the disc](#step-1-document-the-disc-and-parse-its-formats)**:
   data and machine code, as bytes with a known layout.
2. **[2. Port the functions](#step-2-port-functions-from-the-disassembly)**:
   from the instructions of each routine.
3. **[3. Connect the ports](#step-3-connect-ports-to-the-engine)**: so that the
   running game calls them.
4. **[4. Replace the libraries](#step-4-replace-the-toolchain-under-the-game)**:
   sound, graphics, disc and memory card.
5. **[5. Play the whole game](#step-5-play-the-whole-game-on-pad-input)**: on
   button presses alone.
6. **[6. Measure against retail](#step-6-measure-against-retail)**: picture,
   camera, sound, timing.
7. **[7. Keep iteration quick](#step-7-keep-iteration-quick)**: so that the
   checks are run often.
8. **[Next question](#returning-to-an-earlier-step)**: what a difference points
   to.

Steps 1 to 4 make code from the original. Steps 5 and 6 test it, and step 7
keeps the tests fast.

The steps are listed in the order in which each first becomes possible. They are
not done once each. A part of the game goes through steps 1 to 4 many times, and
steps 5 and 6 keep sending work back.

<a id="layout"></a>

Each step below says what is done, what comes out of it, and which check keeps
the result from getting worse, and gives an example from this repository. Most
of the checks compare a number with a *baseline*, the best value so far, which
is committed to the repository and may only improve ([ratchet
integrity](tooling/ratchet-integrity.md)). A check that passes shows only what
it measures.

## Step 1: document the disc and parse its formats

Everything starts from a disc image that the user supplies. The tools read it
from the sectors inward: the files, the archive that holds nearly all of the
game's data, the entries in that archive, and the models, sounds, scripts and
code inside them ([how the layers stack](overview.md#how-the-layers-stack)).
Every format is traced in Ghidra, a disassembler, to the routine that reads it.
It is then described byte by byte on its own page and given a parser, which can
also write the format where a tool needs that. Each format has a [confidence
level](formats/overview.md): Confirmed, Inferred or Unknown.

### Output

[Format pages](formats/overview.md), one parser per format, the [extraction
pipeline](tooling/extraction.md), viewers, and the disc patcher, which uses the
same parsers. All of this is useful before any engine exists.

### Check

Progress that is counted over the work already started always looks good.
Coverage is therefore counted against everything on the disc:

A count over finished work can read as nearly complete while the same work
covers less than half of what is on the disc.

Two counts have a baseline:

- [Disc coverage](tooling/disc-coverage.md) counts, for the executable and each
  overlay, the code bytes inside functions that have been
  [dumped](https://andrewaltimit.github.io/legend-of-legaia-re/reference/glossary.html#t-dump)
  (written out of Ghidra to a file). It lists the largest uncovered runs first.
  It also counts the archive entries with a known format.
- [Byte accounting](tooling/byte-accounting.md) counts, for each archive entry,
  the bytes that a parser reads. An undocumented format appears as a large
  remainder at the top of a list.

The patcher's disc-gated tests (tests that need the user's disc and skip without
it) patch a scratch copy of the disc and decode it again from the patched image.
Any check that needs the disc is skipped where there is none.

### Example

The bytes `0x01059B84` at the start of a scene's texture entry look like a
format's magic number, and were once read as a third pack format. They are a
DATA_FIELD chunk header, `(TIM_LIST << 24) | payload_len`, around an ordinary
pack. [The field-pack page](formats/field-pack.md) describes this and how the
wrong reading came about. Similarly, an LZS stream that decompresses without an
error is not necessarily LZS data, since the ring buffer starts as zeros and
most inputs decode to something plausible ([LZS](formats/lzs.md)).

## Step 2: port functions from the disassembly

The example in this step is `FUN_80019B28`. It works out the direction from one
point on the ground to another, and battle code calls it whenever a character
turns to face someone. [Worked examples](porting-by-reimplementation-example.md)
shows it in full.

### Reading the instructions

Ghidra turns the machine code into a list of instructions, the *disassembly*.
One of the first instructions of the example routine is four bytes on the disc:

1. Bytes at 0x80019B2C: **`23 30 C4 00`**
2. Word, low byte first: **`0x00C43023`**
3. Instruction: **`subu a2,a2,a0`**
4. Meaning here: **`dz = p2z - p1z`**

Four readings of one instruction. The first three are mechanical. The last is an
interpretation: it depends on knowing what the caller put in `a0` and `a2`.

<a id="decompiler-failures"></a>

Ghidra also offers a version of each routine in C. It is useful for finding the
right place, but it is wrong in repeatable ways, so ports and pages follow the
instructions ([decompiler
artifacts](tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims)):

- register arguments are missing from calls
- stores are reordered or dropped
- labels inside a large function appear as calls
- a module imported at the wrong base shows every address shifted by a constant
- a note that someone typed into the database reads like evidence

### Writing the rule

What the instructions do is written on a page before or with the code. For the
example: *the routine returns a direction in 4096ths of a turn, 0 towards +Z and
`0x400` towards +X, from a table of arctangents, rounding towards zero.* The
page also gives the address of the routine it was read from and an [evidence
grade](#evidence-for-each-claim), so that a later reader can judge the claim.

### Writing the Rust function

The rule becomes a new Rust function, called a
[*port*](https://andrewaltimit.github.io/legend-of-legaia-re/reference/glossary.html#t-port)
of the routine. A comment, `// PORT: FUN_80019B28`, ties it to the original.
Where possible it is a
[*kernel*](https://andrewaltimit.github.io/legend-of-legaia-re/reference/glossary.html#t-kernel):
a function of its inputs, with no access to `World`, the engine's whole game
state, so that a test can call it directly.

### Output

Each ported routine gives a Rust function, a citation in the docs, and a row in
the [port catalog](tooling/port-catalog.md). The catalog works out each
function's status from the source tree on every run, so it does not go out of
date.

### Check

Three checks answer three questions:

| Question | Check |
|---|---|
| What is ported? | `port-catalog.py --check` fails when the count falls. [Worklist classification](tooling/worklist-classification.md) removes addresses that are not real function entries |
| Does the tag name the right routine? | [Port provenance](tooling/port-provenance.md) ranks suspicious tags. `check-port-provenance.py --check` fails a commit that adds a finding without a waiver, and each waiver records what the bytes showed |
| Does the Rust compute the same thing? | The [retail kernel differential](tooling/retail-kernel-differential.md) runs both on the same inputs, as shown below |

The test calls both sides on the same generated inputs, in the shapes the game
reaches, with limits and empty cases. The original routine runs in an
interpreter for the console's processor, loaded from the user's disc, and the
port is the Rust function whose `// PORT:` comment names that address. The test
compares whole regions of memory instead of chosen fields. Both sides also draw
the same scripted random numbers.

In the example, this test showed that the port's first arctangent table was
rounded, where retail's is truncated. The two disagreed on about half of the
inputs, by one 4096th of a turn, which nobody would have seen in a picture. The
test does not show whether the engine calls the function at the right moment, or
with the right values. That needs the whole game running. [Checking a port
against the
original](tooling/retail-oracle-method.md#run-the-originals-routines-beside-their-ports)
describes this test in more detail, and how to count which branches of a routine
it reached.

### Example: a search that missed a writer

A search for code that writes `_DAT_8007B8C2` looked for the absolute `lui` +
offset form and found nothing. That was taken to mean that the start-up clearing
of memory (BSS) sets the value, and then that retail runs with the flag at 0.
The second reading is the opposite of the flag's documented meaning.

The writer is `0x80015F08 sh v0,0x5aa(gp)`, a store relative to the [global
pointer](https://andrewaltimit.github.io/legend-of-legaia-re/reference/glossary.html#t-gp),
which that search did not look for, and the executable's header clears no BSS at
all. The full account is in [decompiler
artifacts](tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims).
A claim that nothing writes a value needs the same evidence as any other claim:
a search over the raw bytes, in every encoding an address can take ([address
reference scan](tooling/address-reference-scan.md)).

<a id="step-3-wire-them"></a>

## Step 3: connect ports to the engine

Each port needs a caller that a host can reach. A
[*host*](https://andrewaltimit.github.io/legend-of-legaia-re/reference/glossary.html#t-host)
is a program the engine runs inside: the native window, the browser play page or
the minigames page. A port without such a caller compiles and passes its own
unit tests, but does nothing for a player. A port that has one is called
*wired*.

1. **Dumped**: its instructions are on file.
2. **Documented**: a page cites it.
3. **Ported**: Rust exists and its tests pass; no effect in the game yet.
4. **Wired**: a host can reach it.
5. **Entered**: a replay ran it.

The five states of a routine. The catalog tracks each one separately, so a
ported routine with no caller does not count as done.

### Output

Ports that a host reaches. For the others, the source says why not: `// NOT
WIRED:` names what has to exist first, and `// REPLACED-BY:` names the different
mechanism that does the routine's job.

### Check

Two measurements, one from the source and one at runtime:

- `port-catalog.py --live` builds a call graph from the hosts' entry points.
  When a call is ambiguous it is counted as reachable, so everything that
  `--not-live` lists really cannot run. [Live-audit
  triage](tooling/live-audit-triage.md) gives each row a verdict: `WIRE`,
  `DISCLOSE`, `DELETE`, `REPLACE` or `FALSE INERT` (an error in the audit, fixed
  there).
- The [runtime
  denominator](tooling/port-catalog.md#the-runtime-denominator-replay-port-coveragepy)
  records what a replay entered, and [reach triage](tooling/reach-triage.md)
  keeps the verdicts.

Two more lists start from retail. [Playthrough
coverage](tooling/playthrough-coverage.md) plays a scripted segment of retail
with a breakpoint on every dumped function that no page explains. The [field-op
census](tooling/field-op-census.md) shows whether any scene on the disc uses a
given opcode arm.

<a id="hosts"></a>

Three hosts run one engine, so the [host drift](tooling/host-drift.md) checks
look for features that are connected in only one of them. Those checks read
source code. The [host pair run](tooling/host-drift.md#the-host-pair-run) plays
one pad script in the native window and the browser page, and compares picture
and state for each world frame. It is the only check that covers the page's
JavaScript and GL state.

### Example

Three field effect handlers are never entered in any coverage run. A longer test
run would not reach them either. No path in the game code constructs an actor on
any of the three, so a constructor is missing ([measurement
readings](reference/re-do-not-re-walk.md#measurement-readings)). The opposite
case is a port tagged `NOT WIRED` that a passing test did execute. It has the
highest priority, because that test may be approving behaviour that nothing
implements.

## Step 4: replace the toolchain under the game

The game's own logic is kept and ported. The PlayStation toolchain it was built
on is replaced with new libraries. Sony's PsyQ libraries are statically linked
into `SCUS_942.54`, where they form recognisable address clusters. The game's
own logic lies above them. Most of it is in
[*overlays*](https://andrewaltimit.github.io/legend-of-legaia-re/reference/glossary.html#t-overlay),
code that the game loads from the disc while it runs, so a routine with no
caller in the executable may still be called from an overlay.

- **Ported.** Retail: **Game logic**: damage rules, script opcodes, culling
  choices. The port: **The same decisions in new Rust**: functions tagged with
  the retail address.
- **Modelled.** Retail: **Hardware behaviour a player can notice**: sound voices
  and reverb, GTE limits, dither. The port: **A model of it**: an SPU model, a
  GTE model, and PSX mode behind a toggle.
- **Replaced.** Retail: **Toolchain and devices**: libsnd, libspu, libcd, memory
  card, GPU interface. The port: **New foundations**: sequencer, `Vfs`, save
  writer, wgpu and WebGL2.

Each layer is ported, modelled or replaced, depending on whether a player could
notice a difference. The table below names the replacements.

| Retail | The port |
|---|---|
| libsnd / SsAPI sequencer | `Sequencer` in [`engine-audio`](subsystems/audio.md) |
| libspu and the SPU hardware | `spu::Spu`, with `AudioOut` (cpal) and `WebAudioOut` |
| GTE and GPU | The GTE model in `render-kernels`; [`engine-render`](subsystems/renderer-port.md) on wgpu natively, WebGL2 in the browser |
| CD streaming | The `Vfs` backends and CD streaming host traits in `engine-scene` |
| Memory card | The card flow in `engine-menus`, the writer in `engine-menu-runtime`, `legaia_save` |
| MDEC movies | [`mdec`](../crates/mdec/README.md), with XA audio in sync |

<a id="the-line"></a>

What is ported and what is replaced depends on what a player can notice:

- **Game decisions are ported, even next to the hardware.** The visible-tile
  crop, the actor cull and the per-primitive rejects are retail's choices, so
  the port makes the same ones ([renderer](subsystems/renderer.md)).
- **Hardware behaviour that a player can notice is modelled.** Voices, ADSR, the
  Gaussian resampler and reverb are all in the SPU model. The GTE's register
  limits, vertex snap and dither belong to PSX mode ([renderer
  port](subsystems/renderer-port.md#psx-style-rendering)).
- **A library's documented format may differ from the game's.** Legaia's SEQ
  differs from stock PsyQ SEQ, and reading it as stock plays music about three
  times too fast ([SEQ](formats/seq.md)).

### Output

New libraries that run on systems the original was not made for. Some
instruction-level reference functions (such as `seq_calc`) are kept beside the
practical implementation to test it.

### Check

[The layering gate](subsystems/engine.md#the-layering-gate) stops kernel crates
from depending on the session, the renderer or a host, and a `wasm32` type-check
keeps native dependencies out of the shared session. The behaviour of the
replacement is measured in step 6: the [image
channel](tooling/retail-compare.md#the-image-channel) at the [native
target](subsystems/renderer-port/native-target.md), and audio through the
[audio-trace oracle](subsystems/audio/trace-oracle.md) and [real retail
PCM](subsystems/audio/pcm.md).

### Example

Both hosts run the same audio core, and only the output differs. Each host has
to follow the same sequence on entering a scene, and the docs describe [what
each missing step sounds
like](subsystems/audio/bgm-scene-entry.md#the-cold-scene-entry-sequence-and-what-each-missing-step-sounds-like).

## Step 5: play the whole game on pad input

A test plays from New Game to the credits with no human. A scripted player
walks, talks, fights, heals and shops by pressing the same buttons a person
would. This finds story and battle defects that unit tests do not.

### Output

The [full-game ladder](tooling/full-game-ladder.md). The story is cut into
segments between milestones taken from retail saves. Each segment has four
tiers:

| Tier | The segment passes when |
|---|---|
| `loads` | The save loads into its scene |
| `enters` | The scene's entry script finishes |
| `progresses` | The next milestone is reached, with the player placed on doors |
| `pad` | The next milestone is reached on pad input only |

The [continuous run](tooling/full-game-ladder.md#the-continuous-run) plays one
session from New Game without reloading, so it reaches each part with the levels
and items it has earned. The [soak harness](tooling/soak-harness.md) sends
seeded random input to every scene and minigame.

### Check

- The tiers are held to a committed baseline, and a failing run may not be fixed
  by lowering them.
- A fight can be won by luck on one random stream, and a change that shifts one
  draw changes every later encounter. [The seed
  set](tooling/full-game-ladder/running.md#the-seed-set) therefore repeats the
  whole run on other streams, each with its own baseline row.
- [Record and replay](tooling/determinism-replay.md) checks that the same input
  gives bit-identical traces.
- Each fixed finding of the soak harness stays as a replay that has to pass.

### Limits

The ladder shows that the game can be finished and compares nothing with retail.
The soak harness checks only for internal consistency. [Gate
replay](tooling/gate-replay.md) connects a ladder run to retail: it plays the
engine's button presses on retail in short stretches, waits for retail at each
change of game state, and reports the gaps, positions and random draws for each
stretch.

The ladder can also miss a softlock if its scripted player does something that a
person with a controller could not ([test
players](tooling/retail-oracle-method.md#test-players-that-can-do-what-a-person-cannot)).

### Example

When a run stalls, the report names the script instruction that is waiting, the
door that refused, the story flag that was never set, and the disc records that
set it ([reading a stall](tooling/full-game-ladder.md#how-to-read-a-stall)). The
ladder's page also lists what it does not test. For example, the tier that
places the player on doors tests doors and scripts but not walking
([limits](tooling/full-game-ladder.md#limits)).

## Step 6: measure against retail

An emulator runs the retail disc and records what happens. The engine is then
put into the same situation, and the two are compared: the picture, the camera,
the characters, the sound and the timing. [Checking a port against the
original](tooling/retail-oracle-method.md) describes how to do this for any
game.

### Output

A list of differences, worst first, which serves as a worklist. In this project
it comes from:

- the [retail comparison corpus](tooling/retail-compare.md), a set of
  [catalogued save
  states](https://andrewaltimit.github.io/legend-of-legaia-re/reference/glossary.html#t-corpus),
  for single moments
- the [cast-sequence oracle](tooling/cast-sequence-oracle.md) and the [walk
  film](tooling/walk-film.md), for what happens over time
- the [audio sweep and real PCM comparison](subsystems/audio/state-sweep.md),
  for sound
- the [retail kernel differential](tooling/retail-kernel-differential.md), for
  single routines run from the disc
- the [recomp differential](tooling/recomp-differential.md), for continuous
  traces

### Check

Each score is kept and [may only rise](tooling/retail-compare.md#the-ratchet). A
fall needs a recorded reason
([baselines](tooling/retail-oracle-method.md#keep-the-scores-as-baselines)).
[The table of checks](tooling/porting-by-reimplementation-checks.md) lists every
check with what it covers.

### Example

On the save state `noaru_field_card_walk`, the engine's frame is black where
retail shows a floor, and every other value is exact. That pattern means that a
part of the scenery with its own mesh is placed away from its anchor. Noaru's
ice floor follows the camera focus through move-VM extension op `0x24` ([world
position
lerp](subsystems/move-vm-overlay-ext.md#world-position-lerp-0x24--0x2a-and-box-gates-0x06--0x07)).
The comparison showed where the problem was, and the mechanism was then read
from the move VM's overlay extension.

## Step 7: keep iteration quick

Performance is worked on in occasional rounds, on two costs: what the engine
costs a player, and what a change costs a developer. The second affects every
other step, because a check that takes too long is run less often.

### Output

[Frame benchmarks](tooling/frame-bench.md) on both hosts cover frame time,
allocations and scene entry. [Build and test
profiles](tooling/build-and-test-speed.md) include the `dev-fast` profile for
editing, a result cache on the corpus, and a parallel [full
gate](tooling/build-and-test-speed.md#the-full-gate).

Timings are compared before and after on one machine and are not committed,
because a frame-time gate on a shared machine fails at random. Counts do not
vary, so the [cost ratchet](tooling/frame-bench.md#cost-ratchet) commits those:
draws and allocations per frame on tick-locked runs, and the size of the shipped
bundle.

The tools of the retail kernel differential are built for the same purpose. One
run of the interpreter suite records which
[branches](tooling/retail-oracle-method.md#branch-coverage) were taken. A
worksheet lists a routine's branches beside the ranges that its `// PORT:` tags
cite, so a branch can be classified without a rebuild. The list of excluded
branches is split by area across files, so that parallel work does not conflict
([branch coverage](tooling/retail-kernel-differential.md#branch-coverage)).

### Check

A speedup is accepted when the output is unchanged:

- The ladder's trace without its wall-clock fields must match line for line, and
  a patcher feature's `.ppf` from a fixed seed must have the same hash
  ([profiling](tooling/build-and-test-speed.md#profiling-without-perf)).
- A cache key must include everything its result depends on. The corpus's
  [result
  cache](tooling/retail-compare/running.md#parallel-states-and-the-result-cache)
  hashes the binary, disc, state, memory card, manifest row, frame mode and
  environment. A baseline update or a check never reads it.
- In the browser, the [frame hash](tooling/frame-hash.md) steps the play page
  tick by tick on a scripted pad and compares two bundles frame by frame.
- A rise in a committed count needs a recorded reason, like any other baseline
  that gets worse.

### Example

The `readPixels` on the battle transition's first frame is expensive, and an
asynchronous read would remove the wait. It was not used, because it would also
deliver the captured frames later and so move the transition ([what the numbers
have shown](tooling/frame-bench.md#what-the-numbers-have-shown)). The work that
was deferred depends only on what the load captured, so its result is the same.

<a id="the-feedback-loops"></a>

## Returning to an earlier step

Most of the work comes from a later step sending something back to an earlier
one. The pattern of a difference usually shows where to look:

| What is found | Usual cause | Back to |
|---|---|---|
| Data that makes no sense, such as a wrong model or stat | A layout was misread | [Step 1](#step-1-document-the-disc-and-parse-its-formats) |
| One routine gives a wrong value | An instruction was misread | [Step 2](#step-2-port-functions-from-the-disassembly) |
| A port cannot be given a caller | Something above it is missing, such as the constructor in [step 3's example](#example) | [Step 2](#step-2-port-functions-from-the-disassembly) |
| Every routine is right and the result is not | The port is called late, with other values, or not at all | [Step 3](#step-3-connect-ports-to-the-engine) |
| The whole-game run stops | A port with no caller, or a routine that was never ported | [Step 3](#step-3-connect-ports-to-the-engine) |
| Only the copied start values differ | The recording or its setup, not the engine | [The setup](tooling/retail-oracle-method.md#put-the-port-into-the-same-situation) |
| A phone differs from the desktop | A driver, or a limit of the device | [The device](tooling/retail-oracle-method.md#a-real-device) |

When nothing differs, the next question is what has not been measured. The
coverage counts of step 1 find code and data that nobody has looked at. [Capture
coverage](tooling/retail-oracle-method.md#choosing-what-to-capture) ranks the
scenes, monsters and spells that no recording shows. If the worklist grows after
more functions are dumped, the measurement became wider; nothing got worse
([disc
coverage](tooling/disc-coverage.md#why-this-exists-alongside-the-port-catalog)).

### Example: a difference that came from the measurement

Sometimes the comparison is wrong and the engine is right. On the Sol Tower
stair walks, the `camera` score is off by an amount that depends on position,
which looks like a defect in how the camera follows the player. The engine's
camera equals retail's staging descriptor to the unit. Retail's live camera
position falls short of it, because the camera only eases towards it while the
player moves. The difference comes from what the score compares with
([measurement readings](reference/re-do-not-re-walk.md#measurement-readings)).

<a id="evidence-grades"></a>

## Evidence for each claim

Every claim about the original has a grade that says what evidence it has. A
claim takes the grade of the weakest evidence it depends on ([the evidence
column](reference/re-settled-threads.md#the-evidence-column)).

1. `disassembly`: Instructions at stated addresses, branch and store sequences.
   The strongest grade, but only as good as the addresses it cites.
2. `capture`: A save state, a log from the running game, or a value measured
   from the disc.
3. `decompiled-C`: Ghidra's C, an inferred signature, or a label that someone
   typed into the database. Nobody has confirmed the claim against the
   instructions, so it is due for another check. It is not necessarily wrong.
4. `inference`: Reasoning from surrounding facts or from absence, usually stated
   as such.

A docs page is not a grade. A statement on a page has the grade of what it
cites, and a statement with no citation is a hypothesis until someone reads the
listing again. The grades show a reader how far to trust a claim. They also make
audits easier, because most claims that turn out to be false are graded
`decompiled-C`.

### Register of disproved readings

An undocumented format leads different people to the same wrong readings, for
the same reasons. A reading that turns out to be wrong is therefore kept, in
[the register of disproved readings](reference/re-do-not-re-walk.md). Each entry
has three parts:

1. **The wrong reading**: What it said, and why it looked right.
2. **The evidence**: The instruction, capture or count that disproved it.
3. **The correct reading**: What is true instead.

An entry's verdict is not rewritten. New evidence moves it back to the [open
questions](reference/open-rev-eng-threads.md), which say what would settle them.
The register is most useful for the readings that took the most work to
disprove. Examples are a data block that looks like geometry, an opcode named
after its least typical caller, and a global variable named after the most
interesting of its readers instead of the main one.

## Starting on another game

First decide whether a new engine is the right route: [choosing a
route](decomp-recomp-reimplementation.md#choosing-a-route) has the questions to
ask. Then do a small part of each step instead of finishing one step at a time:

- one format that can be read and written back
- one script interpreter connected to a program that runs the engine
- one value compared with the original over a few save states ([the order in
  which to build the checks](tooling/retail-oracle-method.md#where-to-start))

Start the evidence grades and the register of disproved readings on the first
day, since they cost nothing to begin. If the game is on the PlayStation, part
of this project's code can be used as it is ([reusing the
code](tooling/reusing-for-other-ps1-games.md)).

## See also

- [Worked examples](porting-by-reimplementation-example.md)
- [Checking a port against the original](tooling/retail-oracle-method.md)
- [The verification ladder](tooling/verification-ladder.md)
- [The engine itself](subsystems/engine.md)
- [How the layers stack](overview.md)
