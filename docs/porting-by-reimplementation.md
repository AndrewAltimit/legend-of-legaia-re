# Porting a game by engine reimplementation

This page describes how this project ports Legend of Legaia: by writing a new
engine that loads the original game's data, and by measuring the result against
the original. The engine is fresh Rust, written from format docs and from
routines traced in Ghidra (a disassembler). ScummVM and OpenRCT2 work the same
way. It is not a decompilation, and it is not a static recompilation of the
game's executable, `SCUS_942.54`.

The page compares the three ways to port a game, gives the reasons for this
choice and its costs, and then goes through the method step by step. The tool
pages have the details. [A separate case
study](decomp-recomp-reimplementation.md) compares this engine with a static
recompilation of the same game. *Retail* on this page means the original game as
it was sold.

The user supplies the disc, no Sony-owned bytes are committed or shipped, and
the engine extracts what it needs at runtime ([legal boundary](subsystems/engine.md#legal-posture)).

## Contents

- [Three ways to port a game](#three-ways-to-port-a-game)
- [Why this project reimplements](#why-this-project-reimplements)
- [Overview of the method](#overview-of-the-method)
- [Step 1: document the disc and parse its
  formats](#step-1-document-the-disc-and-parse-its-formats)
- [Step 2: port functions from the
  disassembly](#step-2-port-functions-from-the-disassembly)
- [Step 3: connect ports to the engine](#step-3-connect-ports-to-the-engine)
- [Step 4: replace the toolchain under the
  game](#step-4-replace-the-toolchain-under-the-game)
- [Step 5: play the whole game on pad
  input](#step-5-play-the-whole-game-on-pad-input)
- [Step 6: measure against a retail
  corpus](#step-6-measure-against-a-retail-corpus)
- [Step 7: keep iteration quick](#step-7-keep-iteration-quick)
- [One routine, end to end](#one-routine-end-to-end)
- [Checks and what each one covers](#checks-and-what-each-one-covers)
- [Feedback between the steps](#feedback-between-the-steps)
- [Evidence grades](#evidence-grades)
- [Common mistakes](#common-mistakes)
- [Applying this to another game](#applying-this-to-another-game)
- [See also](#see-also)

## Three ways to port a game

The methods differ in what they start from and in what still has to be done.

<p align="center">
<picture> <source media="(prefers-color-scheme: dark)"
srcset="../site/assets/porting-routes-dark.svg"> <img alt="Three ways to port a
PS1 game. Decompilation starts from the executable rewritten as source, produces
source that rebuilds the game, and its fidelity is proved by the byte match.
Static recompilation translates the machine code, produces the original game
running over a hardware model, and its fidelity is inherited. Reimplementation,
this repository's route, starts from format docs and traced behaviour, produces
a new engine that loads the game data, and its fidelity is measured against
retail states." src="../site/assets/porting-routes-light.svg" width="900">
</picture>
</p>

| | Decompilation | Static recompilation | Engine reimplementation |
|---|---|---|---|
| Works from | The executable, rewritten as source | The executable, translated mechanically | Format docs and the traced behaviour |
| Starts with | A check on every function, when matching | The whole game running, with retail behaviour | Free choice of structure, language and platform |
| Still needs | Coverage, names, then a platform layer | Readable structure and the freedom to change it | Every behaviour, and evidence that it matches |
| What executes | The original's logic, recompiled from source | The original's code, translated | New code; the original's code is reference only |

**Decompilation** turns the executable back into source code. In a *matching*
decompilation the source must compile to the retail bytes, function by function,
so the byte match proves that the source says what the game does. No other
method on this page gives that. The work is in reproducing the original compiler
and its flags, and in matching each function. A *non-matching* decompilation
gives up the proof to go faster, and has to test equivalence some other way.
Names and types are added by people in both. Decompiled source can then be moved
to another platform, which is a separate project with its own platform layer,
and the whole game can be changed at the source level.

Decompilation is the right choice when the goal is to understand the original
exactly, or to mod it at source level, and the original compiler can be
identified.

**Static recompilation** translates the machine code into host code, and
supplies a runtime for the hardware that the code used. The whole game can run
early, with most of its retail behaviour, quirks and timing included. The
difficult parts are indirect jumps, overlays and an accurate hardware model. In
this game, overlays share virtual addresses, so an address alone does not
identify a function ([VA aliasing](reference/re-do-not-re-walk.md)). The output
has the shape of machine code, so behaviour is changed with hooks over
translated code, and the original executable stays part of the build or the run.

Recompilation is the right choice when the goal is retail behaviour on modern
machines and the game's code can be translated without too much trouble.

**Engine reimplementation** writes a new engine that loads the original's data
and behaves like the original. Its structure, language and platforms are free
choices, and new rendering, audio and mechanics are ordinary features. The
difficulties are the reverse of a recompilation's: nothing works until it is
built, it takes a long time to reach a playable game, and every behaviour that
matches retail has to be found, written and measured. If a routine is misread,
the game still runs but behaves slightly differently.

Reimplementation is the right choice when the goal goes beyond the original's
behaviour, when the target cannot carry the original's code, and when much of
the game is data that the engine can load.

None of the three is best in general. A recompilation reaches retail behaviour
on a new machine sooner, and a matching decompilation is the only one that
proves what the code says. A reimplementation gives up both for an engine with
its own structure, and has to establish its accuracy by measurement.

## Why this project reimplements

The project has two parts: preserving and documenting every asset, and a port
that users run with their own disc. Three things favour reimplementation:

- Format documentation is a goal in itself, and the disc patcher and language
  packs are built on it.
- The port is meant to go beyond the original, with retail behaviour one toggle
  away ([fidelity and
  enhancements](subsystems/engine.md#fidelity-and-enhancements)).
- Much of Legaia is data. Field scripts, effects and moves are bytecode on the
  disc, so porting one [VM](subsystems/vm-inventory.md) (the interpreter for one
  kind of script) makes every script of that kind work.

<a id="what-it-costs"></a>

### Costs

- **Accuracy.** A recompilation inherits retail behaviour. This port has to
  reach it one mechanism at a time and show by measurement that it has. Most of
  the tools linked below exist for that.
- **Time to a playable game.** Formats, VMs, a renderer, an audio stack and a
  battle system all have to exist before the game can be played at all.
- **Measuring tools.** Setting the engine up from retail RAM, scoring frames and
  keeping baselines correct is continuing engineering work.
- **A faithful mode that stays faithful.** Every enhancement must leave the
  faithful mode bit-identical when it is off. Otherwise the claim cannot be
  tested.
- **Remaining differences.** The first playable game still differs from retail
  in many places. Every scene, cast and menu screen that has not been captured
  is unmeasured, and a match elsewhere says nothing about it ([step
  6](#step-6-measure-against-a-retail-corpus)).
- **Careful reading of the disassembly.** Each routine the port depends on is
  read as exactly as a decompilation would read it: the arithmetic, the order of
  random draws, the timing. The matching work is not needed, which is most of
  the cost of a matching decompilation: no compilable source, no reproduced
  compiler and flags, no byte match, and no need to read routines that the port
  never relies on. Without the byte match, a misreading is not noticed at once,
  and the checks below exist to find it.

<a id="what-it-buys"></a>

### Benefits

- **New rendering.** Enhanced lighting, volumetric fog, the camera-occlusion
  fade and SSAO are ordinary passes in the [wgpu
  renderer](subsystems/renderer-port.md). A PSX mode on the native `320 x 240`
  target is kept beside them and is what the retail comparison scores.
- **New audio stack.** An [SPU and sequencer](subsystems/audio.md) written for
  the port play the game's banks in the window and in the browser, and expansion
  packs can add their own music.
- **More hosts.** The same session runs in a native window and [in the
  browser](subsystems/browser-host.md), with [VR](subsystems/vr-mode.md) on the
  site's 3D pages.
- **Modding by game concept.** An [expansion pack](formats/expansion-pack.md) is
  TOML that names monsters, formations, maps, quests, arts and items instead of
  addresses and byte patches. [Run rules](subsystems/run-rules.md) add
  difficulty settings and a randomizer, and [game
  modes](subsystems/expansion-modes.md) and [netplay](subsystems/netplay.md) are
  the port's own. Features that the disc patcher proves on retail with MIPS
  hooks can become engine toggles ([gameplay
  tweaks](subsystems/gameplay-tweaks.md)).
- **Readable rules.** A damage formula, an AI choice or a script opcode is a
  named Rust function of its inputs, with no access to the engine's `World`
  state. Its `// PORT:` tag gives the retail address it was read from, and the
  [port catalog](tooling/port-catalog.md) uses the tags to list what is ported.
- **No original code at play time.** The engine parses data tables out of
  `SCUS_942.54` and the overlays on the user's disc, and reads a cast module's
  image to find which presentation calls each arm makes
  (`legaia_overlay_images::cast_presentation`), but it executes no MIPS code.
  Retail routines do execute in the test suite, in an interpreter, as the check
  on their ports ([step 2](#step-2-port-functions-from-the-disassembly)).

<a id="fidelity-is-measured-not-inherited"></a>

### Measuring fidelity

Nothing of the original runs at play time, so the port's accuracy has to be
measured. Each check compares one aspect with retail. Most of them keep their
result as a *ratchet*: a baseline committed to the repository that may only
improve.

| What | Check | Compares |
|---|---|---|
| Stills | [Retail comparison corpus](tooling/retail-compare.md) | The engine, put in the situation of each catalogued save state ([`scripts/scenarios.toml`](../scripts/scenarios.toml)): frame, camera, player, placements, music, flags, party and enemies. Scores are in [`scripts/ci/retail-compare-baseline.json`](../scripts/ci/retail-compare-baseline.json) |
| Films | [Cast-sequence oracle](tooling/cast-sequence-oracle.md), [walk film](tooling/walk-film.md) | A spell, summon or monster attack, or a field walk on fixed button presses, recorded on both sides and compared frame by frame on the game's own clock. The recordings contain retail pixels and are never committed, only numbers read from them |
| Sound | [Audio-state sweep and real retail PCM](subsystems/audio/state-sweep.md), [cue ratchet](tooling/cast-sequence-oracle.md#the-cue-ratchet) | Music and cues against what the emulator played (`scripts/ci/audio-sweep-baseline.json`, `scripts/ci/audio-pcm-baseline.json`); a film's sound cues |
| Routines | [Retail kernel differential](tooling/retail-kernel-differential.md) | A retail routine, run from the user's disc in the `crates/retail-exec` R3000 interpreter, with the Rust function that ports it, on generated inputs. The count of covered routines is in `scripts/ci/differential-coverage-baseline.json` |
| Modules | [Shadow walks](#step-6-measure-against-a-retail-corpus) | A whole retail module in the same interpreter with the engine's own state, after every pass from a cast's first to its last |
| The whole game | [Full-game ladder](tooling/full-game-ladder.md) | Nothing in retail. It plays New Game to the credits on pad input, segment by segment and as one continuous run |

The differential is the only check that can use inputs that appear in no
recording. It does not show when the engine calls the function, or with what.
The shadow walks cover that inside one module, including what the engine carries
between passes.

[The verification ladder](tooling/verification-ladder.md) arranges these checks
in six levels, together with the format docs and port provenance, and gives the
limits of each. [The table of checks](#checks-and-what-each-one-covers) below
lists every check with the problem it finds.

None of these is a proof in the sense of a matching decompilation's byte match.
Each measures only what it samples. For that reason [capture
coverage](tooling/capture-coverage.md) compares the samples with everything on
the disc, and a baseline cannot be loosened without a recorded reason ([ratchet
integrity](tooling/ratchet-integrity.md)).

<a id="the-boundary-stated-honestly"></a>

### Use of the original's code

The project does not call this "clean-room". That term means two separate teams,
and here the same people read the Ghidra output and write the Rust. The rules it
does enforce can be checked: the dumps in `ghidra/scripts/funcs/` stay reference
material and are never committed, no Sony-derived bytes are committed, and no
code is mechanically translated ([legal boundary](subsystems/engine.md#legal-posture)).

<a id="the-methods-complement-each-other"></a>

### Combining the methods

This project also uses the other methods as tools:

- **A static recompilation to compare with.** The [recomp
  differential](tooling/recomp-differential.md) runs a local recompiled build
  beside the engine, records the same state trace from both, and reports the
  first frame where each channel differs. A save state holds one instant, and a
  recompilation gives a continuous run, down to [the stream of
  key-ons](tooling/recomp-differential.md#note-level-audio-differential) that a
  sequencer asks for. The recompilation's workspace and traces stay out of the
  repository.
- **A decompiler, to find the code.** Ghidra's C shows where to look, and the
  disassembly is what the port follows ([step
  2](#step-2-port-functions-from-the-disassembly)).
- **An emulator, for the reference data.** Emulator save states make up the
  retail corpus ([step 6](#step-6-measure-against-a-retail-corpus)).
- **The disc patcher, to try features on retail first.** Randomizer logic and
  softlock fixes are examples ([gameplay
  tweaks](subsystems/gameplay-tweaks.md)).

The format docs, the disc and save-state readers and the measuring method are
written so that other projects can use them too, whichever method they chose.

<a id="the-method-at-a-glance"></a>

## Overview of the method

The seven steps are listed in the order in which each first becomes possible.
They are not done once each: a subsystem goes through steps 1 to 4 many times,
and steps 5 and 6 keep sending work back ([feedback between the
steps](#feedback-between-the-steps)).

```mermaid
flowchart TD
    s1["1. Document the disc, parse its formats"] --> s2["2. Port functions from the disassembly"]
    s2 --> s3["3. Connect ports to the engine"]
    s3 --> s4["4. Replace the toolchain under the game"]
    s4 --> s5["5. Play the whole game on pad input"]
    s5 --> s6["6. Measure against the retail corpus"]
    s6 --> s7["7. Keep iteration quick"]
    s6 -- "a difference: read the disassembly" --> s2
    s6 -- "a format misread" --> s1
    s5 -- "a stall: a port with no caller" --> s3
    s3 -- "no caller possible: a missing mechanism" --> s2
    s6 -- "capture coverage: what to capture next" --> s6
    s7 -. "every loop runs faster" .-> s2
```

Every step has a gate. A *gate* is a check that fails on its own, usually
against a ratchet ([ratchet integrity](tooling/ratchet-integrity.md)). A passing
gate shows only what that gate measures.

## Step 1: document the disc and parse its formats

The disc is read from its sectors down to each sub-asset. Every format is traced
in Ghidra to the routine that reads it, described byte by byte on its own page,
and given a parser, which can also write the format where a tool needs that.
Each format has a [confidence level](formats/overview.md): Confirmed, Inferred
or Unknown.

**Output.** [Format pages](formats/overview.md), one parser per format, the
[extraction pipeline](tooling/extraction.md), viewers, and the disc patcher,
which uses the same parsers. All of this is useful before any engine exists.

**Gate.** Coverage is counted against the whole disc, and both counts are
ratchets:

- [Disc coverage](tooling/disc-coverage.md) counts the code bytes inside dumped
  functions, and the archive entries with a known format.
- [Byte accounting](tooling/byte-accounting.md) counts the bytes that a parser
  reads, so an undocumented format appears as a large remainder at the top of a
  list.

The patcher's disc-gated tests (tests that need the user's disc and skip without
it) patch a scratch copy of the disc and decode it again from the patched image.

**Example.** The bytes `0x01059B84` at the start of a scene's texture entry look
like a format's magic number, and were once read as a third pack format. They
are a DATA_FIELD chunk header, `(TIM_LIST << 24) | payload_len`, around an
ordinary pack. [The field-pack page](formats/field-pack.md) describes this and
how the wrong reading came about. Similarly, an LZS stream that decompresses
without an error is not necessarily LZS data, since the ring buffer starts as
zeros and most inputs decode to something plausible ([LZS](formats/lzs.md)).

## Step 2: port functions from the disassembly

A function is dumped from Ghidra, its instructions are read, and a new Rust
function is written that does the same thing and is tagged with
`// PORT: FUN_<addr>`. The port and its documentation follow the disassembly.
Ghidra's decompiled C is used only to find where to look, because it is wrong in
repeatable ways ([decompiler
artifacts](tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims)):

- register arguments are missing from calls
- stores are reordered or dropped
- labels appear as calls
- a module imported at the wrong base shows every address shifted by a constant

**Output.** Each ported routine gives:

- a *kernel* in the engine's crates: a function of its inputs, with no access to
  `World`, the engine's whole game state, so that a test can call it directly
- a citation in the docs
- a row in the [port catalog](tooling/port-catalog.md), which works out each
  function's status from the source tree on every run and so does not go out of
  date

**Gate.** Three checks answer three questions:

| Question | Check |
|---|---|
| What is ported? | `port-catalog.py --check` holds the count to a ratchet. [Worklist classification](tooling/worklist-classification.md) removes addresses that are not real function entries |
| Does the tag name the right routine? | [Port provenance](tooling/port-provenance.md) ranks suspicious tags. `check-port-provenance.py --check` fails a commit that adds a finding without a waiver, and each waiver records what the bytes showed |
| Does the Rust compute the same thing? | The [retail kernel differential](tooling/retail-kernel-differential.md) runs the routine from the user's disc in an R3000 interpreter beside its kernel, on generated inputs and one scripted `rand()` stream, and compares the whole regions that both wrote |

Each differential test declares the routines it runs, and fails unless the run
entered exactly those bytes. `differential-coverage.py --check` holds the number
of tagged routines that a differential runs to a ratchet. A differential also
confirms the tag of every address it runs; the rest stay on the provenance
checker's list ([the verification ladder](tooling/verification-ladder.md)).

The interpreter runs every GTE command the hardware defines, and COP0's register
moves and `rfe`. In a differential test, a `syscall`, an undefined GTE command
or any other COP0 operation stops the run ([what it can
run](tooling/retail-kernel-differential.md#what-it-can-run)). A test that runs
no retail routine is marked `not_a_differential!` with a reason, so it is not
counted as coverage.

### Branch coverage

A test that takes one path through a routine counts as running the routine. Once
nearly every tagged routine is run by some test, that count stops being useful,
and [branch coverage](tooling/retail-kernel-differential.md#branch-coverage)
measures the rest. The interpreter lists each entered routine's conditional
branches and records which way each one went during the suite.
`branch-coverage.py` then reports how many directions were taken, over the
*ported arms*: the branches that no scope row leaves out.

A direction that was not taken is handled in one of two ways:

- A test makes retail take it and compares the Rust that ports it.
- A *scope row* in `scripts/ci/branch-coverage-scope/` leaves it out, with a
  verdict (`unported`, `unreachable` or `cannot-drive`) and a reason read from
  the disassembly: the callers, the value range that never occurs, or what the
  interpreter would need to run it.

A scope row is a claim about the game and needs the same evidence as any other
claim. It must not leave out an arm that could be tested. `--check-scope` checks
only its form (a verdict, a reason, a range that contains a recorded branch, no
range claimed twice). Whether the reason is true is checked in review, and the
row is deleted when a test later reaches its arm.

Branch coverage is a measurement and not a ratchet, and it has limits:

- A branch counts once retail takes it, whether or not the test compares that
  arm's output with the port.
- The count does not follow calls, so a routine's figure says nothing about the
  routines it calls.
- A routine that no differential enters has no branches to count.
- Some arms have their effect in the engine's host code instead of the ported
  kernel. These show as covered on retail's side whatever the host does with
  them ([host-owned
  arms](tooling/retail-kernel-differential/cast-walks-host.md#host-owned-summon-arms)).
  The shadow walks in step 6 check that part.

### Example: a search that missed a writer

A search for code that writes `_DAT_8007B8C2` looked for the absolute `lui` +
offset form and found nothing. This was read as "BSS zero-init sets the value",
then as "retail runs with the flag at 0", which is the opposite of the flag's
documented meaning. The writer is `0x80015F08 sh v0,0x5aa(gp)`, a store relative
to the global pointer, which that search did not look for, and the executable's
header clears no BSS at all. The full account is in [decompiler
artifacts](tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims).
A negative result therefore needs the same evidence as a positive one.

<a id="step-3-wire-them"></a>

## Step 3: connect ports to the engine

Each port needs a caller that a host can reach. A *host* is a program the engine
runs inside: the native window, the browser play page or the minigames page. A
port without such a caller compiles and passes its own unit tests, but does
nothing for a player. A port that has one is called *wired*.

**Output.** Ports that a host reaches. For the others, the source says why not:
`// NOT WIRED:` names what has to exist first, and `// REPLACED-BY:` names the
different mechanism that does the routine's job.

**Gate.** Two measurements, one from the source and one at runtime:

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

Three hosts run one engine, so the [host drift](tooling/host-drift.md) gates
look for features that are connected in only one of them. Those gates read
source code. The [host pair run](tooling/host-drift.md#the-host-pair-run) plays
one pad script in the native window and the browser page, and compares picture
and state for each world frame. It is the only check that covers the page's
JavaScript and GL state.

**Example.** Three field effect handlers are never entered in any coverage run.
It looked as if a longer test run would reach them. It would not: no production
path constructs an actor on any of the three, so a constructor is missing
([measurement readings](reference/re-do-not-re-walk.md#measurement-readings)).
The opposite case has the highest priority: a port tagged `NOT WIRED` that a
passing test did execute, because that test may be approving behaviour that
nothing implements.

## Step 4: replace the toolchain under the game

The game's own logic is kept and ported. The PlayStation toolchain it was built
on is replaced with new libraries. Sony's PsyQ libraries are statically linked
into `SCUS_942.54`, where they form recognisable address clusters. The game's
own logic lies above them, and most of it is in *overlays*, code that the game
loads from the disc while it runs.

| Retail | The port |
|---|---|
| libsnd / SsAPI sequencer | `Sequencer` in [`engine-audio`](subsystems/audio.md) |
| libspu and the SPU hardware | `spu::Spu`, with `AudioOut` (cpal) and `WebAudioOut` |
| GTE and GPU | The GTE model in `render-kernels`; [`engine-render`](subsystems/renderer-port.md) on wgpu natively, WebGL2 in the browser |
| CD streaming | The `Vfs` backends and CD streaming host traits in `engine-scene` |
| Memory card | The card flow in `engine-menus`, the writer in `engine-menu-runtime`, `legaia_save` |
| MDEC movies | [`mdec`](../crates/mdec/README.md), with XA audio in sync |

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

**Output.** Libraries that run on systems the original was not made for. Some
instruction-level reference functions (such as `seq_calc`) are kept beside the
practical implementation to test it.

**Gate.** [The layering gate](subsystems/engine.md#the-layering-gate) stops
kernel crates from depending on the session, the renderer or a host, and a
`wasm32` type-check keeps native dependencies out of the shared session. The
behaviour of the replacement is measured in step 6: the [image
channel](tooling/retail-compare.md#the-image-channel) at the [native
target](subsystems/renderer-port/native-target.md), and audio through the
[audio-trace oracle](subsystems/audio/trace-oracle.md) and [real retail
PCM](subsystems/audio/pcm.md).

**Example.** Both hosts run the same audio core, and only the output differs.
Each host has to follow the same sequence on entering a scene, and the docs
describe [what each missing step sounds
like](subsystems/audio/bgm-scene-entry.md#the-cold-scene-entry-sequence-and-what-each-missing-step-sounds-like).

## Step 5: play the whole game on pad input

A test plays from New Game to the credits with no human. A scripted player
walks, talks, fights, heals and shops by pressing the same buttons a person
would. This finds story and battle defects that unit tests do not.

**Output.** The [full-game ladder](tooling/full-game-ladder.md). The story is
cut into segments between milestones taken from retail saves. Each segment has
four tiers:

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

**Gate.**

- The tiers are held to a committed baseline, and a failing run may not be fixed
  by lowering them.
- A fight can be won by luck on one random stream, and a change that shifts one
  draw changes every later encounter. [The seed
  set](tooling/full-game-ladder/running.md#the-seed-set) therefore repeats the
  whole run on other streams, each with its own baseline row.
- [Record and replay](tooling/determinism-replay.md) checks that the same input
  gives bit-identical traces.
- Each fixed finding of the soak harness stays as a replay that has to pass.

**Limits.** The ladder shows that the game can be finished and compares nothing
with retail. The soak harness checks only for internal consistency. [Gate
replay](tooling/gate-replay.md) connects a ladder run to retail: it plays the
engine's button presses on retail beat by beat, synchronised again at each state
gate, and reports the gaps, positions and random draws for each beat.

The ladder can also miss a softlock if its scripted player writes something that
the pad could not ([common
mistakes](#a-test-player-can-do-what-a-person-cannot)). Its button presses
therefore go through the hosts' own pad handling, and every other write of that
kind is a named, counted [shortcut](tooling/full-game-ladder.md#shortcuts).

**Example.** When a run stalls, the report names the script instruction that is
waiting, the door that refused, the story flag that was never set, and the disc
records that set it ([how to read a
stall](tooling/full-game-ladder.md#how-to-read-a-stall)). The ladder's page also
lists what it does not test. For example, the tier that places the player on
doors tests doors and scripts but not walking ([what it cannot
measure](tooling/full-game-ladder.md#what-it-cannot-measure)).

## Step 6: measure against a retail corpus

The *corpus* is a catalogued set of emulator save states from the original game.
For each state, a script:

1. reads from the state's memory what retail was doing
2. puts the engine in the same situation through its own loading code
3. scores the difference per channel, and lists the worst state first

The [channels](tooling/retail-compare.md#channels) cover what a player notices:
the frame on screen, player position, camera, NPC placement, facing, the music
track, story flags, party, enemies and more. [The retail-oracle
method](tooling/retail-oracle-method.md) describes the method for any game.

**Output.** The [retail comparison corpus](tooling/retail-compare.md) and
related checks:

- the [cast-sequence oracle](tooling/cast-sequence-oracle.md) and the [walk
  film](tooling/walk-film.md), for what happens over time
- the [audio sweep and real PCM comparison](subsystems/audio/state-sweep.md),
  for sound
- the [retail kernel differential](tooling/retail-kernel-differential.md), for
  single routines run from the disc
- the [recomp differential](tooling/recomp-differential.md), for continuous
  traces

The reports serve as a worklist. A [catalogue of divergence
shapes](tooling/retail-compare.md#divergence-shapes) says what each pattern of
difference usually means.

**Gate.** Scores are kept per state and per channel and [may only
rise](tooling/retail-compare.md#the-ratchet). Two rules protect the baselines
([ratchet integrity](tooling/ratchet-integrity.md)):

- a value that moved the wrong way needs a reason in a ledger that is never
  pruned
- a test that skipped because its data was missing is not counted as passed

No tool updates its own baseline. `--propose` writes a candidate beside the
committed one, for review.

### Films

A film's recordings contain retail pixels and are never committed. Its block
score changes a little with every change to the engine, so it is only reported.
The values that repeat exactly are held to a baseline:

- **Sound cues**: whether a cast plays the cue that retail plays, at the same
  point on the game's clock
  ([`film-cues.py`](tooling/cast-sequence-oracle.md#the-cue-ratchet)).
- **Identical pixels**: under one fixed configuration,
  [`film-strict.py`](tooling/cast-sequence-oracle.md#the-strict-film-score)
  counts identical pixels and frames and ranks the worst moments.
- **Random draws, battle ends, field sound and cutscenes**: a walk film's
  `rand()` words, the battle-end set, the field sound set and the cutscene set
  ([level 5 of the verification
  ladder](tooling/verification-ladder.md#rung-5-films)).

### Order and timing

A film can score low when every routine is right. If the engine reaches an arm
after a different number of `rand()` draws, the arm looks different, because its
look depends on the draws.

To separate this from a wrong routine, the film logs retail's seed word on every
vsync and can set the engine's stream to it at a named phase ([the rand
stream](tooling/cast-sequence-oracle.md#the-rand-stream)). A forced run sets it
at the start of every pass. It is read together with the free run, because
forcing hides a wrong number of draws ([the rand
ledger](tooling/cast-sequence-oracle/strict-score.md#the-rand-ledger)). Frames
are paired on the game's own clock and never on wall time ([the pairing
rule](tooling/cast-sequence-oracle.md#the-pairing-rule)).

### Shadow walks

A differential for one routine chooses its inputs, and sees nothing of the
engine around the function. A save state covers the whole engine, but only at
one instant. The shadow walks cover the range between them.

A whole retail module runs in the interpreter for the length of a walk, for
example a cast from its first pass to its last. (A *pass* is one run of the
game's per-frame logic.) Beside it, an engine `World` set up from the same
records runs the engine's own code in the same phase. After every pass, the test
compares what each side wrote: the battle actors' slots, the rates, the rows and
the polls ([the summon band
shadow](tooling/retail-kernel-differential/cast-walks.md#the-summon-band-shadow),
[the tick-body
walk](tooling/retail-kernel-differential/frame-steps.md#the-tick-body-walk)).

This finds defects in the order in which the engine calls its routines, and in
what it carries from one pass to the next. Tests of single routines do not show
these. In the examples below, a *poll* is a check that an arm repeats once per
pass until something has finished:

- An arm that does not advance after its poll makes every later arm one pass
  late.
- A tint on a hit makes an actor visible again that an earlier pass had hidden
  or defeated.
- A poll that was held runs a second countdown when it is released.
- A trail that retracts after a fixed count of ticks moves at a different rate
  from retail's, which retracts once per pass.

In each case, every routine can match its own differential. Whatever a walk
stubs or leaves out (a wrapper whose finisher never runs, or a camera that the
shadow does not have) is named in the test.

### Extending the corpus

States are captured where it is easy to capture them, and a match there says
nothing about the rest of the game. [Capture
coverage](tooling/capture-coverage.md) lists every scene, monster, enemy attack,
player cast and menu screen on the disc, and ranks what no state shows yet. As
the engine comes to match the existing states, new ones are added.

**Example.** On `noaru_field_card_walk`, the engine's frame is black where
retail shows a floor, and every other channel is exact. That pattern means that
a part of the scenery with its own mesh is placed away from its anchor. Noaru's
ice floor follows the camera focus through move-VM extension op `0x24` ([world
position
lerp](subsystems/move-vm-overlay-ext.md#world-position-lerp-0x24--0x2a-and-box-gates-0x06--0x07)).
The comparison showed where the problem was, and the mechanism was then read
from the move VM's overlay extension.

## Step 7: keep iteration quick

Performance is worked on in occasional rounds, on two costs: what the engine
costs a player, and what a change costs a developer. The second affects every
other step, because a check that takes too long is run less often.

**Output.** [Frame benchmarks](tooling/frame-bench.md) on both hosts cover frame
time, allocations and scene entry. [Build and test
profiles](tooling/build-and-test-speed.md) include the `dev-fast` profile for
editing, a result cache on the corpus, and a parallel [full
gate](tooling/build-and-test-speed.md#the-full-gate).

Timings are compared before and after on one machine and are not committed,
because a frame-time gate on a shared machine fails at random. Counts do not
vary, so the [cost ratchet](tooling/frame-bench.md#cost-ratchet) commits those:
draws and allocations per frame on tick-locked runs, and the size of the shipped
bundle.

The differential's tools are built for the same purpose. A branch-coverage
record comes from one run of the interpreter suite, and its worksheet lists a
routine's branches beside the ranges that its `// PORT:` tags cite, so an arm
can be classified without a rebuild. The scope rows are split by area across
files, so that parallel branches do not conflict ([branch
coverage](tooling/retail-kernel-differential.md#branch-coverage)).

**Gate.** A speedup is accepted when the output is unchanged:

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
- A rise in a ratcheted count needs a ledger entry like any other loosening.

**Example.** The `readPixels` on the battle transition's first frame is
expensive, and an asynchronous read would remove the wait. It would also deliver
the captured frames later and so move the transition, so it was not used ([what
the numbers have shown](tooling/frame-bench.md#what-the-numbers-have-shown)).
The work that was deferred depends only on what the load captured, so its result
is the same.

## One routine, end to end

This section follows one small routine through the method. `FUN_80019B28` in
`SCUS_942.54` computes a 12-bit bearing: given two points on the ground plane it
returns a heading, `0x000` towards `+Z` and `0x400` towards `+X`. Battle code
calls it whenever an actor turns to face another (a strike's approach, a cast's
caster turn), and so do the move VM and the field facings. It is a leaf of 138
instructions with no stack frame ([battle action
helpers](subsystems/battle-action-helpers.md)).

### The instructions

Grade `disassembly`, from the dump `ghidra/scripts/funcs/80019b28.txt`, which is
not committed.

1. **Displacement.** The four arguments are halfwords in `a0..a3`: `p1z`, `p1x`,
   `p2z`, `p2x`. `subu a2,a2,a0` at `0x80019B2C`, and `subu a3,a3,a1` in the
   delay slot at `0x80019B34`, take the displacement in 32 bits, so a delta
   between two extreme halfwords runs past `i16` and does not wrap.
2. **Quadrant.** Two `bgez` tests negate each negative leg and build a quadrant
   code in `v1`: `2` for a negative `dz` (`li v1,0x2` at `0x80019B3C`), plus `1`
   for a negative `dx` (`0x80019B4C`). A `beq` tree at `0x80019B50..0x80019B78`
   dispatches the four codes.
3. **Ratio.** Each quadrant compares the legs with `slt` and branches round the
   divide when the shorter leg is zero, so no `div` has a zero divisor.
   Otherwise it shifts the shorter leg left by 11 and divides by the longer
   (`sll v0,a3,0xb; div v0,a2`), which gives an index in `0..=0x800`.
4. **Table and mask.** The index reads a signed halfword (`lh`) from a table at
   `0x8006F4C8` (`lui v1,0x8007; addiu v1,v1,-0xb38`), and the quadrant's
   constant (`0x400`, `0x800`, `0xC00` or `0x1000`) is added or subtracted.
   Every path ends at one `andi v0,v1,0xfff` (`0x80019D44`).

### The Rust

`legaia_engine_system::trig::bearing12` in
[`crates/engine-system/src/trig.rs`](../crates/engine-system/src/trig.rs) has
the tag and the same arithmetic. It takes the displacement as `i32` for the
reason in item 1. Abridged and reformatted:

```rust
// PORT: FUN_80019B28
pub fn bearing12(dz: i32, dx: i32) -> u16 {
    let lut = atan_lut();
    let (mut dz, mut dx) = (dz, dx);
    let mut quad = 0u32;
    if dz < 0 { dz = -dz; quad |= 2; }
    if dx < 0 { dx = -dx; quad |= 1; }
    let at = |n: i32, d: i32| i32::from(lut[((n << 11) / d) as usize]);
    let raw: i32 = match quad {
        0 if dz >= dx => if dx == 0 { 0 } else { at(dx, dz) },
        0 => 0x400 - at(dz, dx),
        // ... quadrants 1, 2 and 3 likewise, with their constants
    };
    (raw & 0xFFF) as u16
}
```

The table is computed and not copied from the game. `atan_lut()` computes entry
`i` as `trunc(atan(i / 2048) * 4096 / 2pi)`, the arctangent of the ratio in
4096ths of a turn, truncated toward zero.

### The check

[`crates/retail-exec/tests/bearing.rs`](../crates/retail-exec/tests/bearing.rs)
has two tests, and both skip without a disc:

- `the_bearing_is_the_retail_bearing` starts with
  `differential!(scus(BEARING))`, so it fails unless the interpreter entered
  `0x80019B28` with the bytes of the disc's `SCUS_942.54` there. It calls the
  retail routine on twenty thousand random point pairs, drawn at four spans from
  the whole `i16` plane down to sixteen units, and on a grid of short distances
  round the origin. It compares `v0 & 0xFFF` with the port on each.
- `the_port_arctan_table_is_the_retail_one` runs no routine, so it is declared
  `not_a_differential!` with that reason and is not counted as coverage. It
  compares all `0x801` computed entries with the table in the disc's executable.

```bash
LEGAIA_DISC_BIN=/path/to/disc.bin \
  cargo test -p psx-retail-exec --test integration bearing
```

### What it found

**A rounded table.** The first port of the table rounded where retail truncates.
Rounding moves 1037 of the 2049 entries up by one unit, and the port disagreed
with the retail routine on about half of the inputs. A heading that is off by
one 4096th of a turn cannot be seen in a still and is below the noise of a film,
so no other check would have shown it.

**A mirrored caller.** Making every caller use the one exact port led to a
second defect, found by reading the callers' instructions. Move VM sub-op `0x3A`
calls this routine with the player as `p2` (`0x801D484C..0x801D486C`). The port
had used a floating-point `atan2` measured from `+X`, so every angle it wrote
was `0x400` minus retail's. Its unit test expected the mirrored convention, so
the test passed.

**What it does not show.** The test does not show that the battle code calls the
bearing with the right points at the right moment. The films and stills measure
that. [Three defects in the
engine](decomp-recomp-reimplementation.md#three-defects-in-the-engine) include
one where the bearing was right and its caller passed the wrong point.

<a id="what-is-tested-and-the-gap-each-test-closes"></a>

## Checks and what each one covers

The tables below list every check, the problem it finds, what it compares with,
and what it does not cover. The last column says how it fails. A *ratchet* is a
committed baseline that may only improve, a *test* is a hard assertion, and a
*report* is read by a person and fails nothing. *Review* marks a rule that a
person applies, with no script behind it.

### Is everything read, ported and wired?

| Problem | Check | Compared with | Does not cover | Type |
|---|---|---|---|---|
| Bytes no parser reads, code nobody dumped | [Disc coverage](tooling/disc-coverage.md), [byte accounting](tooling/byte-accounting.md) | The disc's code images and archive entries | What the code does with the data | Ratchet |
| A writer that disagrees with its reader | The patcher's [round-trip and runtime oracles](tooling/randomizer-internals.md#tests) | The patched image re-decoded; the engine's grant kernels | Retail running the patched disc | Test |
| A routine nobody has ported | [Port catalog](tooling/port-catalog.md), [worklist classification](tooling/worklist-classification.md) | Function entries in the dumped images | Code no dump has cut into functions | Ratchet |
| A port nothing calls | `port-catalog.py --live`, [live-audit triage](tooling/live-audit-triage.md) | A call graph from the hosts' entry points | Whether a reachable port ever runs | Ratchet |
| A port no run enters | [Runtime denominator](tooling/port-catalog.md#the-runtime-denominator-replay-port-coveragepy), [reach triage](tooling/reach-triage.md) | What the replays executed | Paths no replay walks | Report |
| Code retail runs that no page explains | [Playthrough coverage](tooling/playthrough-coverage.md) | Retail under breakpoints on a scripted segment | Anything off the segment | Report |
| An opcode arm that looks untested | [Field-op census](tooling/field-op-census.md) | Every script carrier on the disc | Whether the port's arm is right | Report |

### Is each routine the right one, computing the right thing?

| Problem | Check | Compared with | Does not cover | Type |
|---|---|---|---|---|
| A tag naming the wrong routine | [Port provenance](tooling/port-provenance.md) | The bytes at the tagged address | The arithmetic under a correct tag | Ratchet |
| A routine that computes something else | [Retail kernel differential](tooling/retail-kernel-differential.md) | The routine itself, run off the disc in an R3000 interpreter | When, and with what, the engine calls it | Test, coverage ratchet |
| An arm of a routine that no test drives | [Branch coverage](tooling/retail-kernel-differential.md#branch-coverage) and its scope rows | The directions retail's branches take as the suite runs | Whether the test compares the arm; whether a scope row's reason is true | Report |
| A defect in the engine's call order, or in state carried between passes | [Shadow walks](tooling/retail-kernel-differential/cast-walks.md#the-summon-band-shadow): the band shadow, the summon walk, the tick-body walk | A whole retail module run beside the engine's `World`, pass by pass | What the walk stubs or does not stage | Test |
| A reference GTE that shares the port's defect | The interpreter's [own GTE](tooling/retail-kernel-differential.md#the-gte) | The hardware documentation, not the port | Hardware the documentation gets wrong | Test |

### Does it look, move and sound like retail?

| Problem | Check | Compared with | Does not cover | Type |
|---|---|---|---|---|
| A wrong frame, camera, placement or facing | [Retail-compare](tooling/retail-compare.md) state and [image](tooling/retail-compare.md#the-image-channel) channels | A save state's RAM and displayed VRAM | Time; whatever the seed installed | Ratchet |
| A moment no capture shows | [Capture coverage](tooling/capture-coverage.md) | Every scene, monster, cast and screen the disc defines | Whether a covered moment matches | Report |
| A cast in the wrong order, length or timing | [Cast-sequence oracle](tooling/cast-sequence-oracle.md) | An emulator recording, a row a vsync, paired on the game's clock | The rest of the fight; differences smaller than retail's own variation | Report |
| A pixel a film draws differently | [Strict film score](tooling/cast-sequence-oracle.md#the-strict-film-score) | The Seru, enemy, party-arts, monster-strike and item films on retail's random words, pixel for pixel | Films outside the five sets | Ratchet |
| A missed pixel with no known cause | [Register of pixel reasons](tooling/pixel-reasons.md) | The pixels each claimed cause corrects or masks, on the stills and the strict films | A cause nobody has measured | Ratchet |
| A battle's end that differs from retail | [Battle-end ratchet](tooling/cast-sequence-oracle/battle-end.md#the-battle-end-ratchet) | The battle-end set's recordings: cues, reach, length, `rand()` at open | Fights outside the set | Ratchet |
| A random draw taken in another order | The film's [rand stream](tooling/cast-sequence-oracle.md#the-rand-stream) seat, the walk films' [rand ratchet](tooling/walk-film.md#the-rand-ratchet); the differential's scripted `rand()` | Retail's seed word, logged every vsync | Draws outside a recorded stretch | Ratchet |
| A walk or camera ease that unfolds differently | [Walk film](tooling/walk-film.md) | Retail on the same state and pad schedule | Any other state or schedule | Report |
| A cutscene or field sound at the wrong time | [Cutscene films](tooling/walk-film.md#cutscene-films), [field sound ratchet](tooling/walk-film.md#the-field-sound-ratchet) | Retail's record program counter, camera and sound edges, vsync by vsync | Beats and scenes outside the sets | Ratchet |
| A run that differs from retail between two states | [Gate replay](tooling/gate-replay.md) | The engine's pad replayed on retail, beat by beat | What retail would have pressed instead | Report |
| A divergence on a continuous run | [Recomp differential](tooling/recomp-differential.md) | A static recompilation's state trace | The recomp's own hardware model | Report |
| A cue that stops playing or plays at the wrong time | [Film cue ratchet](tooling/cast-sequence-oracle.md#the-cue-ratchet), [cue differential](subsystems/audio/differentials.md#the-cue-differential) | Retail's cue ring, sampled every vsync; its drainer run off a state | Cues outside the committed film sets | Ratchet |
| The wrong track, tempo or volume | [Audio state sweep](subsystems/audio/state-sweep.md) | libsnd's records in every state's RAM | The waveform | Ratchet |
| Wrong notes or voices | [Audio trace](subsystems/audio/trace-oracle.md), [keying differential](subsystems/audio/differentials.md#the-keying-differential) | SPU registers; retail's sequencer run in the interpreter | The mixed sound | Test |
| Audio output that sounds different | [Real retail PCM](subsystems/audio/pcm.md) | The emulator's recorded output | States with no recording | Ratchet |

### Does it work as a program?

| Problem | Check | Compared with | Does not cover | Type |
|---|---|---|---|---|
| A game that cannot be finished | [Full-game ladder](tooling/full-game-ladder.md): segments, continuous run | Retail saves at each story milestone | Fidelity: it compares nothing with retail; whatever its scripted player writes past the pad | Ratchet |
| A state the harness reached that a player cannot | The hosts' [pad gate](tooling/full-game-ladder.md#input-conventions-in-both-passes), applied to the scripted player; the [shortcut census](tooling/full-game-ladder.md#shortcuts) | The hosts' own pad path (`BootSession::claim_tick`) | A world write nobody has named as a shortcut | Report |
| A run won by luck on one random stream | [The seed set](tooling/full-game-ladder/running.md#the-seed-set) | The same run on other random streams | Streams outside the set | Ratchet |
| A panic, softlock or endless battle | [Soak harness](tooling/soak-harness.md) | Its own detectors; nothing in retail | Retail divergence, a wrong picture or sound | Test |
| A run that does not repeat | [Determinism replay](tooling/determinism-replay.md#determinism-gate) | The same input, run twice | Whether the repeated result is right | Test |
| A feature wired into one host | [Host drift](tooling/host-drift.md) gates, the `wasm32` type-check | The other host's source | What the page draws | Test |
| A page that draws differently from the window | [Host pair run](tooling/host-drift.md#the-host-pair-run) | The native window on the same pad script | Retail: both hosts can be wrong together | Report |
| A speedup that changed the picture | [Frame hash](tooling/frame-hash.md), stripped ladder trace | The same run on the previous build | Fidelity; hashes differ between drivers | Report |
| A frame that got more expensive | [Cost ratchet](tooling/frame-bench.md#cost-ratchet), [frame bench](tooling/frame-bench.md) | Committed counts of draws, allocations and bundle bytes | Time itself; the bench asserts nothing | Ratchet |
| A kernel crate reaching a host | [The layering gate](subsystems/engine.md#the-layering-gate) | A committed table of crate edges | Behaviour | Test |

### Are the measurements sound?

| Problem | Check | Compared with | Does not cover | Type |
|---|---|---|---|---|
| A baseline lowered without a reason | [Loosening ledger](tooling/ratchet-integrity.md#a-baseline-may-not-loosen-silently) | Every baseline at the base revision | A value that was wrong when it was accepted | Test |
| A measurement that never ran | [Skip tally](tooling/ratchet-integrity.md#a-skipped-test-is-not-a-passed-test), the full gate's preflight | Skips counted by reason where the data is | A test that returns early without a skip line | Test |
| A tool that updates its own baseline | `--propose`, [the full gate](tooling/build-and-test-speed.md#the-full-gate) | A candidate file beside the committed baseline | Whether the reviewer read it | Test |
| A fix undone by a later merge | [`revert-scan.py`](../scripts/ci/revert-scan.py), in the full gate | Each removed line's blame within the branch | Whether the removal was meant | Report |
| A claim based only on decompiled C | [Evidence grades](#evidence-grades), the [falsified register](reference/re-do-not-re-walk.md) | The instructions at stated addresses | A grade nobody checks again | Review |
| A test that could not have failed | [The fix reverted, the test watched to fail](#tests-that-could-not-have-failed) | The defect the test guards | Defects nobody has seen yet | Review |
| An arm left out of the count without cause | The scope row's verdict and reason, `--check-scope` | The disassembly the reason cites | A false reason in the right form | Review |

Three general points about the tables:

- Checks that run retail's own code (the differential and its shadow walks, a
  film, real PCM) can disagree with the port in ways their author did not
  expect. Checks that compare the port with itself (the soak harness,
  determinism, the host pair) say nothing about retail.
- A check that only reports can still give important findings. A film is
  report-only because its recordings are Sony-derived and its block score moves
  with every change.
- The third table measures the game only where a capture exists. Capture
  coverage is in that table because it says how much of the game the captures
  reach.

<a id="the-feedback-loops"></a>

## Feedback between the steps

Most of the work comes from a later step sending something back to an earlier
one:

- **From the corpus to the disassembly.** A difference from retail is first
  examined for its pattern, to decide whether the measuring tool or the engine
  is wrong. If it is the engine, the mechanism goes back to step 2, or to step 1
  if a format was misread.
- **From the ladder to the wiring.** A stall report names the waiting
  instruction and the unset flag. The cause is usually a port with no caller, or
  a routine that was never ported.
- **From wiring to porting.** When a port cannot be given a caller, something
  above it is missing, such as the constructor in step 3's example.
- **From coverage to the worklist.** Coverage of the disc finds new work. If the
  worklist grows after more functions are dumped, the measurement became wider;
  nothing got worse ([disc
  coverage](tooling/disc-coverage.md#why-this-exists-alongside-the-port-catalog)).
- **From every step to the register of disproved readings.** A disproved reading
  is kept with its reasoning: the reading, the instruction, capture or count
  that disproved it, and what is true instead ([do not
  re-walk](reference/re-do-not-re-walk.md)). Without it, other people would
  arrive at the same wrong readings for the same reasons.
- **From branch coverage to a shadow walk.** An arm with its effect in the
  engine's host code counts as covered once retail takes it, so a shadow walk
  compares the host's part pass by pass ([step
  6](#step-6-measure-against-a-retail-corpus)).

The measurements are corrected in the same way. On the Sol Tower stair walks,
the `camera` channel is off by an amount that depends on position, which looks
like a defect in how the camera follows the player. The engine's camera equals
retail's staging descriptor to the unit. Retail's live pose falls short of it,
because the ease only runs while the player moves. The difference comes from
what the channel compares with, and the wrong reading is in the register
([measurement readings](reference/re-do-not-re-walk.md#measurement-readings)).

<a id="where-the-yield-moves"></a>

### Diminishing returns

A new kind of check finds the most defects at first. Tests of single arms find
defects quickly while most ported directions are untested. Once most of them are
tested, a new arm test mostly ends as a scope row, because the arm is
unreachable or deliberately unported. The shadow walks and the captures keep
finding defects after that. What is left is mostly in how the engine combines
its routines, which a shadow walk shows, and in timing, which only a running
retail game shows.

When one check finds fewer defects, effort moves to the next one. It does not
mean that the port is right in the places which that check cannot test. The
scope rows remain useful, since each one records a reasoned claim about the
game.

## Evidence grades

Every claim about the original has a grade that says what it rests on. A claim
takes the grade of the weakest evidence it depends on ([the evidence
column](reference/re-settled-threads.md#the-evidence-column)).

- **`disassembly`:** instructions at stated addresses, branch and store
  sequences. This is the strongest grade, and is only as good as the addresses
  it cites.
- **`capture`:** a save state, a probe log, a disc-derived oracle.
- **`decompiled-C`:** Ghidra's C, an inferred signature, or a label that someone
  typed into the database. Nobody has confirmed the claim against the
  instructions, so it is due for another check. It is not necessarily wrong.
- **`inference`:** reasoning from surrounding facts or from absence, usually
  stated as such.

A docs page is not a grade. A statement on a page has the grade of what it
cites, and a statement with no citation is a hypothesis until someone reads the
listing again. The grades show a reader how far to trust a claim. They also make
audits easier, because most claims that turn out to be false are graded
`decompiled-C`.

<a id="traps-a-newcomer-hits"></a>

## Common mistakes

### Passing tests and parity

A test can only fail on what its author thought to check. Three other cases also
pass without showing that the port matches retail:

- A disc-gated test that does not find its input reports `ok` ([skipped tests](tooling/ratchet-integrity.md#a-skipped-test-is-not-a-passed-test)).
- A comparison may be unable to disagree. `pcm_oracle`'s "retail" window is the
  engine's own mixer, set up from a snapshot. [Real retail
  PCM](subsystems/audio/pcm.md) records the emulator's actual output instead.
- A channel may measure less than its name suggests. `party` and `inventory` are
  set from the retail window, so on their own they only check that setup
  ([channels](tooling/retail-compare.md#channels)).

### Tests that could not have failed

*Check that a passing test finds the defect it guards.* Revert the fix, watch
the test fail, and restore the fix. The soak harness does this with its replays:
the replay of a fixed finding must stop firing on the fixed engine and still
fire without the fix, because the detector may have changed in the meantime
([checked both
ways](tooling/soak-harness.md#reproducing-and-triaging-a-finding)). A test of an
invariant (idempotence, an unchanged total, a sorted list) passes when there was
nothing to test. One ladder check was meant to show that applying an inventory
Arrange twice leaves the bag unchanged, but it compared two empty bags, because
an earlier step had emptied them ([measurement and
corpus](reference/re-settled-threads/measurement-corpus.md#threads)).

*A failing test may expect the defect.* A test written together with a port
contains the port's reading of the original. When a fix makes it fail, compare
the test with the disassembly before undoing the fix. The bearing's unit test
expected the mirrored angle convention ([one routine](#one-routine-end-to-end)),
and a byte-accounting test required a label that was true of the tool and false
of the disc ([byte accounting](tooling/byte-accounting.md#tests)).

### Judging a cast by a still

The corpus scores one frame per state, and a cast runs for hundreds of vsyncs. A
high image score in the middle of a cast says that this frame is close, and
nothing about the order, timing or length around it. On most summons the
captured instant is the white flash, which hides everything under it. The
[cast-sequence oracle](tooling/cast-sequence-oracle.md) records both sides and
pairs frames on the game's own clock.

### Scores with a tolerance

A block score with a colour tolerance ranks a missing wall above a rounding
difference, which is useful while walls are missing. Later it gives `1.000` to
frames where many pixels differ, and a film's average hides an effect that is
missing for two frames. At that point, count identical pixels under one fixed
configuration and keep the old score to warn of large errors. A score with a
tolerance should not be called a match ([make a match mean
identical](tooling/retail-oracle-method.md#make-a-match-mean-identical)).

### Save states and patched discs

A save state holds the RAM of the disc that booted it. Loading it with a freshly
patched disc keeps the old executable, overlays and models in memory, so a fix
can look absent and a fixed defect can look present. PCSX-Redux also applies a
`.ppf` file that lies beside the image, without saying so. Check disc edits from
a cold boot or a memory-card load, and read the resident executable out of the
state instead of relying on a file name ([patched-disc
taint](tooling/pcsx-redux-automation.md#patched-disc-taint)).

### Functions with no static caller

Most of the game's logic is in overlays loaded at runtime, and much of it is
reached through pointer tables and actor templates, so a function with no
visible caller is not necessarily unused. It is only unreferenced if a search of
every image's bytes, in every encoding an address can take, finds nothing
([address reference scan](tooling/address-reference-scan.md)). The search itself
can fail: `grep` through `| head` looks empty when the pipe closes before the
first hit ([shell observer traps](tooling/shell-observer-traps.md)).

### A test player can do what a person cannot

A playthrough test can reach a state that the pad cannot, by writing world state
directly or by sending the pad past a check that the hosts apply. It then misses
a softlock that a person would hit. This happened when a help message stayed up
during a scripted scene. The hosts gave the field an empty pad while it was up,
so a person could not continue, but the ladder wrote its pad straight into the
world and passed.

The ladder's presses now go through the hosts' own check
(`BootSession::world_holds_field_pad`, in the order in which
`BootSession::claim_tick` decides who handles a tick). With the engine fix
reverted, the ladder now stops at that scene ([input
conventions](tooling/full-game-ladder.md#input-conventions-in-both-passes)). The
other writes of this kind that it still makes (a position beside a prop, a
facing set by hand, a teleport back, an option set without its screen) are named
and counted in `full_game_ladder/shortcuts.rs`, and a run can refuse them all
and play on the pad alone ([shortcuts](tooling/full-game-ladder.md#shortcuts)).

The ladder is meant to play what players play, including the hosts' options and
CD timing. Some differences remain and are listed on the ladder's page: it uses
the world's default movement decode where the hosts use precise movement, and
PCSX-Redux's CD timing where the hosts use a console's.

### Speedups that change a result

A speedup must not change the result of a simulation that runs on integers. A
cache that leaves out one of its inputs returns an old answer to a new question.
Compare the output before and after ([step 7](#step-7-keep-iteration-quick)).

### Scores that fall after a correct fix

The `0x2A` chain-exit fix lowers the score of two Tail Fire frames and looks
like a regression. The old scores depended on the error, as the state's own RAM
shows ([measurement
readings](reference/re-do-not-re-walk.md#measurement-readings)). Find out why a
score moved before reverting the change or accepting the new score, and record
the reason in the
[ledger](tooling/ratchet-integrity.md#a-baseline-may-not-loosen-silently).

## Applying this to another game

Most of the method and a good part of the code can be used for another game.
[Reusing for other PS1 games](tooling/reusing-for-other-ps1-games.md) sorts the
crates and scripts by how far they can be reused, and names each assumption
about Legaia that would be wrong for a second title. [The retail-oracle
method](tooling/retail-oracle-method.md) describes the measuring part for any
game, with [an adoption order](tooling/retail-oracle-method.md#where-to-start).

Three questions to answer before starting:

- **How much of the game is data?** The more of its logic is bytecode and
  tables, the more a ported VM covers, and the stronger the case for
  reimplementing.
- **Is there an emulator whose save states you can read?** Without them there is
  no corpus, and nothing to measure accuracy with.
- **What is the goal?** If it is only retail behaviour on modern machines,
  another method may get there sooner.

Then do a small part of each step instead of finishing one step at a time: one
format that can be read and written back, one VM connected to a host, and one
state channel over a few states. Start the evidence grades and the register of
disproved readings on the first day, since they cost nothing to begin.

## See also

- [Engine reimplementation](subsystems/engine.md): the port itself, with crate
  layering, hosts, fidelity, legal posture and how it is verified.
- [Overview](overview.md): the project in four parts, and the layers from the
  disc to its sub-assets.
- [The retail-oracle method](tooling/retail-oracle-method.md): the measuring
  part, written for any game.
- [The verification ladder](tooling/verification-ladder.md): every check from
  format docs to the full-game ladder, with its limits.
- [Ratchet integrity](tooling/ratchet-integrity.md): the rules for changing a
  committed baseline.
- [Reusing for other PS1 games](tooling/reusing-for-other-ps1-games.md): which
  crates and scripts can be reused.
- [Open RE threads](reference/open-rev-eng-threads.md) and [falsified
  readings](reference/re-do-not-re-walk.md).
