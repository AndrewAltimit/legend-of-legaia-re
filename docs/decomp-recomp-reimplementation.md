# Three ways to port a game

An old console game can be brought to new machines by decompilation, by [static
recompilation](https://andrewaltimit.github.io/legend-of-legaia-re/reference/glossary.html#t-static-recomp),
or by reimplementation. This page compares what each route gives you from the
start, what takes extra work and how mistakes are found, and then helps you
choose one.

Legend of Legaia is the example, because two unrelated projects ported it in the
same year. One is a static recompilation, the Legaia fork of PSXRecomp. The
other is this project, which wrote a new engine. The second half of the page
covers why this project took that route, how the two ports developed, and why
writing a new engine is more practical than it used to be. *Retail* means the
original game as it was sold, and its measured behaviour.

The [site
page](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/decomp-recomp-reimplementation.html)
covers the same material with diagrams.

## The three routes

<p align="center">
<picture> <source media="(prefers-color-scheme: dark)"
srcset="../site/assets/porting-routes-dark.svg"> <img alt="Three ways to port a
PS1 game. Decompilation starts from the executable, rewritten as source, and
produces source code that rebuilds the game; its accuracy is proved when the
source compiles to the same bytes. Static recompilation starts from the machine
code and produces the original game running over a model of the console; its
accuracy is inherited, as far as that model is right. Reimplementation, this
project's route, starts from formats and rules read from the disassembly and
produces a new engine that loads the game's data; its accuracy is measured
against recordings of the original."
src="../site/assets/porting-routes-light.svg" width="900">
</picture>
</p>

<a id="three-ways-detail"></a>

**Decompilation** turns the executable back into source code. In a *matching*
decompilation the source must compile to the retail bytes, function by function,
so the byte match proves that the source says what the game does. No other route
gives that proof. The work is in reproducing the original compiler and its flags
and in matching each function. A *non-matching* decompilation is faster, but it
has to test equivalence some other way. People add the names and types in both.
Moving the source to another platform is a separate project. Examples are the
Super Mario 64 and Ocarina of Time decompilations.

**Static recompilation** translates the machine code mechanically into host
code, over a runtime that models the console's hardware. The whole game can run
early, with most of its retail behaviour, quirks and timing. The difficult parts
are indirect jumps, overlays (code that the game loads into memory while it
runs) and an accurate hardware model. The output has the shape of machine code,
behaviour is changed with hooks over it, and the original executable stays part
of the build or the run. Examples are
[N64Recomp](https://github.com/N64Recomp/N64Recomp),
[XenonRecomp](https://github.com/hedge-dev/XenonRecomp) and PSXRecomp.

**Reimplementation** writes a new engine that loads the original's data and
behaves like the original. The structure, language and platform are a free
choice, and new rendering, audio and mechanics are ordinary features. The
difficulties are the reverse of a recompilation's. Nothing works until it is
built, and if a routine is misread the game still runs but behaves slightly
differently, so its accuracy has to be established by measurement. Engines have
been reimplemented for a long time: examples are
[OpenMW](https://openmw.org/faq/),
[OpenLoco](https://github.com/OpenLoco/OpenLoco),
[OpenRCT2](https://github.com/OpenRCT2/OpenRCT2), ScummVM and, on PlayStation,
[Severed Chains](https://github.com/Legend-of-Dragoon-Modding/Severed-Chains).

None of the three is best in general. [Matthew
Stanley](https://1379.tech/recomp-vs-decomp-wrong-question/), who wrote
PSXRecomp, says of the first two that "They produce different things —
infrastructure and understanding".

**Terms on this page**

- A **port** is a result and can be reached by any of the three routes.
- **Reimplementation** here means the whole game's engine. A recomp's runtime
  also reimplements libraries and hardware, which is a narrower thing.
- Engine recreations are often divided into [top-down and
  bottom-up](https://en.wikipedia.org/wiki/Game_engine_recreation): built from
  specifications and then tuned, or rebuilt from the disassembly. This project
  works bottom-up when it reads the original, but the code it writes is new.

<a id="what-actually-runs"></a>

## What runs at play time

The routes differ in whose code is executing while you play.

| | Decompilation | Static recompilation | Reimplementation |
|---|---|---|---|
| The game's data | The game's assets, often from the user's copy | The disc, read through a modelled CD drive | Models, tables and any scripts, usually from the user's copy |
| The game's logic | **Original code, as C.** Rewritten by hand and compiled for the host. Its structure is the original's. | **Original code, as C.** Generated from the machine code, so registers and addresses survive. Overlays are compiled or interpreted. | **New code.** Interpreters for the game's scripts and rules taken from the original, in a structure it chose for itself. This project uses Rust. |
| What it runs on | **New code.** A platform layer, written for each host. | **New code.** A PlayStation runtime: R3000, GTE, GPU, SPU, CD. PSXRecomp recompiles the BIOS too. | **New code.** A renderer, audio and saves of its own. |

What executes at play time, above the host's own graphics, audio and operating
system. Decompilation and recompilation both keep the original's code in the
running program, in different forms. A reimplementation has none of it, so
everything that code does has to be found and rebuilt.

<a id="data-driven"></a>

Reimplementation suits a game whose logic is mostly data. In Legaia, field
scripts, effects and moves are bytecode on the disc. Once the engine has an
interpreter for one of those [virtual machines](subsystems/vm-inventory.md), it
can run every script written for it.

<a id="what-each-route-gives-you-and-what-takes-extra-work"></a>

## What each route provides

Each route provides some things without further work. Most others can be reached
at a cost, and a few go against how the route works.

| You want | Decompilation | Static recompilation | Reimplementation |
|---|---|---|---|
| The whole game running | **Extra work.** All the code, plus a platform layer. | **Built in.** Once the runtime exists and the code is found. | **Extra work.** Once every routine is ported or handed to a library. |
| Retail quirks and timing | **Built in.** In the logic; timing depends on the platform layer. | **Built in.** If the hardware model is right. | **Extra work.** Found and measured one at a time. Full visual parity comes last. |
| Assurance the code is right | **Built in.** When matching: a byte match per function. | **Built in.** Translation is mechanical. The risk is in the runtime. | **Poor fit.** Measured per routine and per state, over samples, never proved. |
| Rules a person can read | **Extra work.** Naming and typing, after the match. | **Poor fit.** Generated C. Machine state stays visible. | **Built in.** Written as ordinary named code (this project tags each routine with its retail address). |
| New rendering | **Extra work.** Replace the draw path in source. | **Extra work.** Well served at the draw-call level: PSXRecomp has widescreen and new backends. | **Built in.** The renderer is the engine's own (this project uses wgpu). |
| Running on new systems | **Extra work.** Someone writes a platform layer for each new system. | **Extra work.** The generated C compiles almost anywhere, but the PlayStation runtime has to be brought to each new system. | **Built in.** It has no console code, so a new system is ordinary engine work (this project runs natively and in a browser). |
| Modding by game concept | **Extra work.** Source edits, which get easier as functions are named. | **Extra work.** Hooks that change or replace the game's functions. Finding what to hook generally requires a decompilation or disassembly. | **Built in.** Mods can name monsters, maps and quests rather than addresses (this project uses [TOML expansion packs](formats/expansion-pack.md)). |
| Targeting another game on the same console | **Extra work.** The tools can be reused. The work cannot. | **Built in.** The framework can be reused. A game adds config and fixes. | **Poor fit.** The [low-level code and the method](tooling/reusing-for-other-ps1-games.md) can be reused. The engine cannot. |
| No original code executing | **Poor fit.** The source is derived from it. | **Poor fit.** It is the original, translated. | **Built in.** The game's machine code never runs. |

**The last row is not a legal claim.** No court has settled any of this. The
nearest test, Take-Two's case over the GTA re3 and reVC projects, [ended in
dismissal](https://torrentfreak.com/take-two-dismisses-claims-against-lead-defendants-in-gta-mods-lawsuit-230405/)
with no ruling on the merits. Whether AI assistance changes that picture is
unresolved too. [Use of the original's code](#use-of-the-originals-code) gives
the rules that this project follows.

<a id="how-a-mistake-shows-up"></a>

## How mistakes are found

| Route | When a misreading is found | How |
|---|---|---|
| Matching decompilation | At build time | The function no longer matches the original byte for byte |
| Static recompilation | Usually while playing | A crash, a freeze or a visible glitch; timing problems can be harder to see |
| Reimplementation | Only by comparison | The game runs and is slightly different |

The third row is the usual objection to reimplementation. The answer is to
measure the difference, and [Checking a port against the
original](tooling/retail-oracle-method.md) describes how this project does it. A
measurement covers only what it sampled, so a matching decompilation's proof is
stronger.

## Choosing a route

- **You want the game on modern machines, as it was.** Static recompilation, if
  a framework for the console exists and the game's code can be translated. It
  gets there fastest.
- **You want to know exactly what the code says, or to mod it at source level.**
  Matching decompilation, if the original compiler can be identified.
- **You want to extend the game.** Reimplementation, especially if much of the
  game is data, the target cannot run its code, and you can measure against the
  original.
- **You want to play it today.** An emulator, or an official release if there is
  one.

Before starting a reimplementation, answer two questions:

- **How much of the game is data?** The more of its logic is bytecode and
  tables, the more one interpreter covers, and the stronger the case for a new
  engine.
- **Is there an emulator whose save states you can read?** Without one there is
  nothing to measure accuracy with.

### Combining the routes

The routes can be combined. This project uses the others as tools:

- **A static recompilation to compare with.** The [recomp
  differential](tooling/recomp-differential.md) runs a local recompiled build
  beside the engine, records the same state trace from both, and reports the
  first frame where each value differs. A save state holds one instant, and a
  recompilation gives a continuous run, down to [the stream of
  key-ons](tooling/recomp-differential.md#note-level-audio-differential) that a
  sequencer asks for. The recompilation's workspace and traces stay out of the
  repository.
- **A decompiler to find the code.** Ghidra's C shows where to look, and the
  port follows the disassembly ([step 2 of the
  method](porting-by-reimplementation.md#step-2-port-functions-from-the-disassembly)).
- **An emulator for the reference data.** Its save states and recordings are
  what the port is measured against. The original's own routines also run in an
  interpreter, as a check on their ports ([Checking a port against the
  original](tooling/retail-oracle-method.md)).
- **A disc patcher to try features on retail first.** Randomizer logic and
  softlock fixes are examples ([gameplay
  tweaks](subsystems/gameplay-tweaks.md)).

A matching decompilation of Legaia would be a better reference than any of
these. The format docs, the disc and save-state readers and the measuring method
are written so that projects on any of the routes can use them.

## Why this project writes a new engine

The project has two parts: preserving and documenting every asset, and a port
that users run with their own disc. Three things favour reimplementation:

- Format documentation is a goal in itself, and the disc patcher and language
  packs are built on it.
- The port is meant to go beyond the original, with retail behaviour one toggle
  away ([settings and
  enhancements](subsystems/engine.md#fidelity-and-enhancements)).
- [Much of Legaia is data](#data-driven), so one interpreter makes every script
  of its kind work.

### Costs

- **Accuracy.** A recompilation inherits retail behaviour. This port has to
  reach it one mechanism at a time and show by measurement that it has. Most of
  the project's tools exist for that.
- **Time to a playable game.** Formats, VMs, a renderer, an audio stack and a
  battle system all have to exist before the game can be played at all.
- **Measuring tools.** Building and maintaining the tools that compare the
  engine with retail is continuing engineering work.
- **A faithful mode that stays faithful.** Every enhancement must leave the
  faithful mode bit-identical when it is off. Otherwise the claim cannot be
  tested.
- **Remaining differences.** The first playable game still differs from retail
  in many places. Every scene, cast and menu screen that has not been captured
  is unmeasured, and a match elsewhere says nothing about it.
- **Careful reading of the disassembly.** Each routine the port depends on is
  read as exactly as a decompilation would read it: the arithmetic, the order of
  random draws, the timing. The matching work is not needed, which is most of
  the cost of a matching decompilation: no compilable source, no reproduced
  compiler and flags, no byte match, and no need to read routines that the port
  never relies on. Without the byte match, a misreading is not noticed at once,
  and the checks against the original exist to find it.

### Benefits

- **New rendering.** Enhanced lighting, volumetric fog, the camera-occlusion
  fade and SSAO are ordinary parts of the [wgpu
  renderer](subsystems/renderer-port.md). The engine also keeps a PSX mode at
  the native `320 x 240`, and the comparison with retail scores that mode.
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
  on their ports ([running the original's
  routines](tooling/retail-oracle-method.md#run-the-originals-routines-beside-their-ports)).

### Use of the original's code

The project does not call this "clean-room". That term means two separate teams,
and here the same people read the Ghidra output and write the Rust. The rules it
does enforce can be checked ([legal
posture](subsystems/engine.md#legal-posture)):

- The dumps of retail code in `ghidra/scripts/funcs/` are reference material and
  are never committed.
- No Sony-derived bytes are committed.
- No code is mechanically translated.

<a id="one-game-two-ports-the-same-months"></a>

## Timeline of the two ports

PSXRecomp and this project both started in spring 2026, and the Legaia recomp
builds on PSXRecomp. All three are still active. The dates come from each
project's commit log.

Three areas of work run through all three: getting the game playable from start
to finish, matching the original, and letting people change it. Dates are
approximate. PSXRecomp's prototype dates from March. The Legaia recomp's line
starts at its first published commits. This repository's first commit was
already a working release, so its work began somewhat before May.

### Playing the game

1. **PSXRecomp · May 17.** *Tomba!* reaches gameplay on the framework.
2. **Legaia recomp · Jul 17.** Legaia runs field, battles and summons, with
   public playtest builds from Jul 18.
3. **Legaia engine · May 23.** A walkable overworld, with collision and
   encounters.
4. **Legaia engine · Oct 17.** A run on pad input alone reaches the credits.

### Fidelity

5. **PSXRecomp · May 9-13.** Hardware accuracy: SPU envelopes, vblank pacing on
   guest cycles.
6. **Legaia recomp · Jul 17.** Legaia's CD and XA sequencing in battle.
7. **Legaia engine · May 19-25.** Audio oracles: PCM parity and bit-exact XA.
8. **Legaia engine · Sep 29.** The full-game ladder, retail corpus and soak
   harness.

### Modding

9. **PSXRecomp · Jun 12.** Widescreen and an OpenGL renderer, framework-wide.
10. **Legaia recomp · Oct 2.** A modding SDK, in development on a public branch.
11. **Legaia engine · May 31.** The disc patcher and randomizer, for the retail
    game.
12. **Legaia engine · Jul 15.** Language packs on the same patcher.
13. **Legaia engine · Oct 30.** Expansion packs, game modes and netplay.

### Order of work

The projects work towards similar goals in a different order.

A recomp has retail behaviour from the first frame, and the work goes into the
hardware model. The framework already runs *Tomba!* and *Mega Man X6* as well.
The engine started with nothing running, and gained both the playthrough and its
fidelity one routine at a time.

The kinds of mod differ too. A disc patch changes the retail game's bytes and
needs no engine, so the randomizer came early, and language packs followed on
the same tooling. Expansion packs need the engine, because they name monsters,
maps and quests instead of addresses.

The projects have helped each other. The recomp's README says this project's
docs "materially shortened the investigation and guided the runtime's
overlay-cache fixes", and this project uses the recomp as a reference for what
retail does ([recomp differential](tooling/recomp-differential.md)).

<a id="the-same-problems-paid-for-differently"></a>

## Problems that both ports had to solve

### Battle items and CD audio

Legaia's CD callback can wait for a vblank inside an exception handler. Handling
that in the recomp's hardware model fixed battle items, Spirit actions, Hyper
Arts and summons together. The engine does not run libcd, so it never had this
problem, but it also lacked the timing that comes with it. Retail's battle
frames [run long during a CD-XA clip](subsystems/battle-stage-camera.md), by
five to seven vsyncs, and that had to be measured and modelled.

### Code that is not in the executable

Much of the game's code is in overlays, which take turns in the same memory. The
recomp's translator sees only the boot executable, so overlays are captured as
they load and then compiled, or interpreted until they are. The renderer's
computed `jr` jump tables do not resolve statically and need extra handling.
This project [extracts them from the disc](tooling/static-overlay-pipeline.md)
and reads them once. Because overlays share addresses, an address alone does not
identify a function, and the project has to keep track of [which overlay an
address belongs to](reference/overlay-va-aliases.md).

### A defect in the GTE model

The GTE is the PlayStation's 3D coprocessor. The engine's model of it passed its
own test sweep, because the sweep made the same mistake as the model: the
screen-coordinate FIFO saturates at signed 11 bits, and neither had that. The
recomp's recorded input and output pairs showed the difference, through the
[recomp differential](tooling/recomp-differential.md). For this reason the
interpreter that runs retail routines beside their ports has a GTE written from
the hardware documentation and not from the port.

## Why reimplementation is more viable now

Reimplementation has had two main problems: years of work before the game is
playable, and differences from the original that nobody notices. By hand the
work takes many years: OpenLoco finished reimplementing its game in C++ only in
December 2025.

Coding agents help with both. The work consists of reading a routine, writing
the equivalent, connecting it and repeating, and an agent can do that at volume
if each result is checked against something outside the agent. The checking
tools (state readers, scoring channels, ratchets, replay) are software that an
agent can also write. Scriptable emulators, readable save states and headless
Ghidra existed already. The checks are necessary because an agent works fast and
can be confidently wrong. People still capture the original running, decide what
counts as right, and judge whether a passing test measures anything.

1. **Read**: the original's code at its most exact.
2. **Write**: an equivalent routine, traceable to its source.
3. **Gate**: build, tests, layering, and a live caller.
4. **Measure**: against the original, by scripted comparison.
5. **Ratchet**: a rise is kept; a fall needs a recorded reason.

The agent works inside the loop, and the original it is compared with stays
outside. [The porting method](porting-by-reimplementation.md) describes this
project's version.

Two things apply at every step:

- a register of disproved readings and an evidence grade on every claim, read by
  each later run;
- a person, who sets the goal, captures the original running, plays the game and
  decides what counts.

### What got cheaper

- Reading a routine and writing its equivalent.
- Connecting it to the engine, and repeating one check across the whole game.
- Single-purpose tools, written for one question.
- Docs that stay current because they are written with the change.

### What did not get cheaper

- Retail captures, many of which need someone on the pad.
- Deciding what counts as right, and which scores to trust.
- Noticing that a passing test measures nothing.
- Acceptance in a community that may not want this.

The other routes benefit from AI as well. This project is written with Claude
Code, and so was the [PSXRecomp
prototype](https://1379.tech/i-built-a-ps1-static-recompiler-with-no-prior-experience-and-claude-code/),
by an author with no compiler background, who adds that "the process still
requires significant human oversight". Matching decompilation gives an agent an
unambiguous score: [Chris
Lewis](https://blog.chrislewis.au/decompiling-a-nintendo-64-game-in-84-days/)
matched one N64 game in 84 days against 596 for its sequel, with a different
compiler and prior experience in the mix. He estimates that it would have
stalled around 89-90% without human experts, and his 2025 view was that "We're a
long way from 'vibe coding' being viable for matching decompilation." All three
routes became cheaper. Reimplementation gained the most, because the amount of
work was what ruled it out for small teams.

It is still a lot of careful work. The [register of disproved
readings](reference/re-do-not-re-walk.md) records how often a plausible reading
of the code was wrong.

**The cost to the community.** [decomp.dev](https://decomp.dev/) is sunsetting
its main index, writing that AI "can expedite the decompilation process in a
significant way" with the right guidance and that "the community aspect of
decompilation has been broken". DarioSamo, who led Banjo: Recompiled,
[declined](https://www.videogameschronicle.com/news/banjo-kazooie-pc-port-decomp-developer-says-ai-generated-pc-ports-are-a-race-to-the-bottom-and-disrespectful/)
"a race to the bottom" with AI-generated ports. Severed Chains states "AI was
not used to create this project", and earlier reimplementations did not use it
either. The people whose research this project builds on are credited in its
[acknowledgments](https://andrewaltimit.github.io/legend-of-legaia-re/reference/index.html#acknowledgments).

<a id="what-this-case-cannot-show"></a>

## Limits of this comparison

- It covers one game. That game is heavily data-driven, which favours
  reimplementation.
- The two projects differ in scope. PSXRecomp is a general framework, and this
  repository covers one game. Neither logged hours, so the amount of work cannot
  be compared.
- As far as this project knows, there is no public decompilation of Legaia, so
  that route is described from other games.
- An engine that reaches the credits can still differ from retail. Parity is
  measured over what has been sampled, and [that work
  continues](tooling/retail-compare.md).
- Both projects are still changing.
- This page is written by one of the two projects it compares. The links are
  there so that you can check.

## See also

- [The porting method](porting-by-reimplementation.md)
- [Worked examples](porting-by-reimplementation-example.md)
- [Checking a port against the original](tooling/retail-oracle-method.md)
- [Reusing the code for another PS1
  game](tooling/reusing-for-other-ps1-games.md)
- [Recomp differential](tooling/recomp-differential.md)
