# Decompilation, recompilation and reimplementation: a case study

Two unrelated projects ported Legend of Legaia in the same year. One is a static
recompilation, the Legaia fork of PSXRecomp. The other is this project, which
wrote a new engine. This page compares what each route provides from the start,
what takes extra work, and how mistakes are found. It also explains why writing
a new engine is more practical than it used to be. [Porting by
reimplementation](porting-by-reimplementation.md) describes the method itself.

The [site
page](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/decomp-recomp-reimplementation.html)
covers the same material with diagrams.

## Three established routes

There are three established ways to bring a console game's logic to new
machines, and each produces something different.

- **Decompilation** produces source code that rebuilds the game, and an
  understanding of what it does.
- **Static recompilation** translates the game's machine code, so the original
  game runs natively.
- **Reimplementation** produces a new engine that loads the original's data and
  behaves like the original.

[Matthew Stanley](https://1379.tech/recomp-vs-decomp-wrong-question/), who wrote
PSXRecomp, says of the first two that "They produce different things —
infrastructure and understanding".

Engines have been reimplemented for a long time. Examples are
[OpenMW](https://openmw.org/faq/),
[OpenLoco](https://github.com/OpenLoco/OpenLoco),
[OpenRCT2](https://github.com/OpenRCT2/OpenRCT2), ScummVM and, on PlayStation,
[Severed Chains](https://github.com/Legend-of-Dragoon-Modding/Severed-Chains).
Legaia is a case where the route can be compared directly with a recompilation
of the same game.

Three terms on this page:

- A **port** is a result and can be reached by any of the three routes.
- Engine recreations are often divided into [top-down and
  bottom-up](https://en.wikipedia.org/wiki/Game_engine_recreation): built from
  specifications and then tuned, or rebuilt from the disassembly. This project
  works bottom-up when it reads the original, but the code it writes is new.
- **Retail** is the original game as it was sold, and its measured behaviour.

<a id="what-actually-runs"></a>

## What runs at play time

| | Decompilation | Static recompilation | Reimplementation |
|---|---|---|---|
| Game code at play time | The logic as hand-rewritten C, compiled for the host | The machine code translated to C; registers and addresses survive | None of the original's. New code follows rules taken from the original (this project uses Rust) |
| Beneath it | A platform layer for each host | A PlayStation hardware runtime (in PSXRecomp, the BIOS is recompiled too) | The engine's own renderer, audio and saves |
| Game data | Assets, often from the user's copy | The disc, through a modelled CD drive | The disc, including any scripts, run on new interpreters |

<a id="one-game-two-ports-the-same-months"></a>

## Timeline of the two ports

PSXRecomp and this project both started in spring 2026, and the Legaia recomp
builds on PSXRecomp. All three are still active. The dates come from each
project's commit log.

| Area | PSXRecomp (framework) | Legaia recomp (built on PSXRecomp) | Legaia engine (this project) |
|---|---|---|---|
| Playing the game | *Tomba!* gameplay (May) | Legaia field, battles and summons (July); public playtest builds (July, August) | Walkable overworld (May); a pad-only run reaches the credits (October) |
| Fidelity | Hardware accuracy (May onward) | Legaia's CD and XA sequencing (July) | Audio oracles (May); ladder, retail corpus, soak harness (September) |
| Modding | Widescreen and renderer backends (June, July) | A modding SDK, on a public branch since October | Disc patcher and randomizer (May, June); language packs (July); expansion packs (October) |

The projects work towards similar goals in a different order.

A recomp starts with the original's code, so it has retail behaviour from the
first frame, and the work goes into the hardware model. It is the quickest way
to play a game as it was. The engine started with nothing running, and gained
both the playthrough and its fidelity one routine at a time.

The kinds of mod differ too. A disc patch changes the retail game's bytes and
needs no engine, so those came early. Expansion packs need the engine.

The projects have helped each other. The recomp's README says this project's
docs "materially shortened the investigation", and this project uses the recomp
as a reference for what retail does ([recomp
differential](tooling/recomp-differential.md)).

<a id="what-each-route-gives-you-and-what-takes-extra-work"></a>

## What each route provides

In this table, *built in* means that the route provides it without further work.
*Extra work* means that it can be reached at a cost, and *poor fit* that it goes
against how the route works.

| You want | Decompilation | Static recompilation | Reimplementation |
|---|---|---|---|
| The whole game running | Extra work: all the code plus a platform layer | Built in, once the runtime exists and the code is found | Extra work: every routine ported or handed to a library |
| Retail quirks and timing | Built in, with timing up to the platform layer | Built in, if the hardware model is right | Extra work, one at a time; full visual parity comes last |
| Assurance the code is right | Built in when matching | Built in; the runtime carries the risk | Poor fit: measured per routine and per state, never proved |
| Rules a person can read | Extra work after the match | Poor fit | Built in |
| New rendering | Extra work | Extra work, well served at draw-call level | Built in |
| Running on new systems | Extra work | Extra work | Built in |
| Modding by game concept | Extra work | Extra work, through hooks | Built in |
| Targeting another game on the same console | Extra work: the tools can be reused, the work cannot | Built in: the framework can be reused | Poor fit: only the low layers and the method can be reused |
| No original code executing | Poor fit | Poor fit | Built in |

The last row is not a legal claim. No court has settled any of this. The nearest
test, Take-Two's case over re3 and reVC, [ended in
dismissal](https://torrentfreak.com/take-two-dismisses-claims-against-lead-defendants-in-gta-mods-lawsuit-230405/)
with no ruling on the merits.

<a id="the-same-problems-paid-for-differently"></a>

## Problems that both ports had to solve

### Battle items and CD audio

Legaia's CD callback can wait for a vblank inside an exception handler. Handling
that in the recomp's hardware model fixed battle items, Spirit actions, Hyper
Arts and summons together. The engine does not run libcd, so it never had this
problem, but it also lacked the timing that comes with it. Retail's battle
frames [run long during a CD-XA clip](subsystems/battle-stage-camera.md), and
that had to be measured and modelled.

### Code that is not in the executable

Much of the game's code is in *overlays*, which the game loads from the disc
into shared memory as it runs. The recomp's translator sees only the boot
executable, so overlays are captured as they load and then compiled or
interpreted. This project [extracts them from the
disc](tooling/static-overlay-pipeline.md) and reads them once. Because overlays
share addresses, it has to keep track of [which overlay an address belongs
to](reference/overlay-va-aliases.md).

### A defect in the GTE model

The GTE is the PlayStation's 3D coprocessor. The engine's model of it passed its
own test sweep, because the sweep made the same mistake as the model: the
screen-coordinate FIFO saturates at signed 11 bits, and neither had that. The
recomp's recorded input and output pairs showed the difference, through the
[recomp differential](tooling/recomp-differential.md). For this reason the
interpreter that runs retail routines beside their ports has a GTE written from
the hardware documentation and not from the port.

<a id="how-a-mistake-shows-up"></a>

## How mistakes are found

| Route | When a misreading is found | How |
|---|---|---|
| Matching decompilation | At build time | The function no longer matches the original byte for byte |
| Static recompilation | Usually while playing | A crash, a freeze or a visible glitch; timing problems can be harder to see |
| Reimplementation | Only by comparison | The game runs and is slightly different |

The last row is the usual objection to reimplementation, and the reason for [the
retail-oracle method](tooling/retail-oracle-method.md), which measures the
difference. A measurement covers only what it sampled, so a matching
decompilation's proof is stronger.

The closest this project comes to that proof is the [retail kernel
differential](tooling/retail-kernel-differential.md). It runs the original's
routines from the user's disc in an R3000 interpreter (`crates/retail-exec`),
beside the Rust that ports them, on generated inputs, and compares the results.
The original's code does execute there, but only inside a test and one routine
at a time. A byte match proves that a function computes what the original
computes; the differential tests it on sampled inputs, including ones that
appear in no recording.

Testing one routine does not show when the engine calls it, or with what. The
differential's shadow walks cover part of that: they run a whole cast module
beside the engine's own state and compare every pass. Other checks compare what
a player would notice:

- still frames seeded from retail save states
- films of a cast or a walk, paired frame by frame
- sound, scored against the emulator's recorded output
- a pad-only run from New Game to the credits, which shows that the game can be
  finished and compares nothing with retail

[The coverage
map](porting-by-reimplementation.md#what-is-tested-and-the-gap-each-test-closes)
lists every check with what it covers and what it does not.

<a id="three-quiet-defects-and-what-found-them"></a>

## Three defects in the engine

Each of these defects left the game playable, and each was found in a different
way. [Worked example: porting one routine](porting-by-reimplementation.md#worked-example-porting-one-routine) describes a fourth,
found by the kernel differential. Addresses are from the disassembly; the
visible effects are from captures and play.

### A caster facing the wrong way

Water Hazard is a monster spell whose presentation is the cast module in
PROT 0956. Arm 0, the first branch of the module's state machine, turns the
caster onto its target before the first cut. For a group target it measures the
group's centroid (`jal 0x801DCEAC` at `0x801F73A0`) and takes the bearing to it
plus a half turn (`0x801F73D4..0x801F73E4`). Every later shot is framed from
that facing.

The port passed the centroid to four other modules but not to this one, so the
caster turned towards the victim's seat. It faced `2533` against retail's
`2364`, which is 169 units of a 4096-unit turn (about fifteen degrees), and
every shot of the cast was framed off by that much.

The [cast-sequence oracle](tooling/cast-sequence-oracle.md) showed the offset on
every paired frame, but these docs at first attributed it to the instrument.
Reading arm 0 gave the cause. Two other differences that had been written up
separately, a brighter water column and a ring two frames early, came from the
same camera error. Five more casts whose modules call `FUN_801DCEAC` had the
same missing turn. A disc-gated test now derives that list from the module bytes
([cast modules](subsystems/cast-module.md)).

### A villager drawn as a prop

A field script can swap the model that a placement draws (`CC <id> 50`). Retail
allocates every placement's actor again on each map install, from the placement
header (`FUN_8003A1E4`: the header's model byte plus the bank base, stored at
`0x8003A324`, then `jal 0x80024C88` at `0x8003A398`). A swap therefore ends with
its scene.

The port keeps one table of live models by placement slot and never cleared it.
A beat in `uru` swaps the models of slots 7 to 14. Afterwards, the next scene's
villagers in those slots looked up the old id in the new scene's bank, and in
`bubu1` one of them walked its loop drawn as a one-object prop.

The project owner found this while playing. It appears only after that route.
The stills seed each scene from a retail state, and no captured state stands in
`bubu1` after that beat, so no check could have shown it. Scene entry now clears
the table, and a disc-gated test drives the route ([menu-control
ops](subsystems/script-vm-menuctrl.md)).

### Battle state kept between fights

Retail's battle init allocates the battle block for each fight and zeroes all of
it (`FUN_80055B6C`: a `sw zero` loop at `0x80055F14..0x80055F24` bounded by
`sltiu a1,0x1E8D`; the context, block base plus `0x37B4`, is stored to
`0x8007BD24` at `0x80055EC8`). The engine keeps its copies of that context on a
structure that outlives a fight, so a second fight started with values from the
first:

- its first hit was priced with the last strike's guard ramp
- its first prompt waited one pass on the last fight's camera glide
- its frame-cost history began where the last fight had ended

A still seeds one fight from a state, so it cannot show this. The full-game
ladder plays many fights but compares nothing with retail. The defect was found
by listing what retail allocates or zeroes at each scene and mode entry, and
checking the engine field by field ([state a scene change
carries](tooling/live-audit-triage/unset-state.md#state-a-scene-change-carries)).
A test now ends one fight by fleeing and one by winning, enters another, and
compares every field of the battle state with a fresh first entry. Each allowed
difference is named.

### What the defects have in common

The last two have the same cause, which is specific to reimplementation. A
decompilation or a recompilation runs retail's own allocations and zeroing
loops, so its state is reset where retail's is. An engine with one long-lived
game state has to reset each field itself, and nothing fails when it does not.
The audit against retail's allocation and clear sites checks for that.

The first defect shows that a score can point at a difference without giving its
cause. Only reading the instructions settled it.

## Why reimplementation is more viable now

Reimplementation has had two main problems: years of work before the game is
playable, and differences from the original that nobody notices.

Coding agents help with both. The work consists of reading a routine, writing
the equivalent, connecting it and repeating, and an agent can do that at volume
if each result is checked against something outside the agent. The checking
tools (state readers, scoring channels, ratchets, replay) are software that an
agent can also write. The checks are necessary because an agent works fast and
can be confidently wrong. People still capture the original running, decide what
counts as right, and judge whether a passing test measures anything.

The other routes benefit from AI as well. This project is written with Claude
Code, and so was the [PSXRecomp
prototype](https://1379.tech/i-built-a-ps1-static-recompiler-with-no-prior-experience-and-claude-code/).
Matching decompilation gives an agent an unambiguous score: [Chris
Lewis](https://blog.chrislewis.au/decompiling-a-nintendo-64-game-in-84-days/)
matched one N64 game in 84 days against 596 for its sequel, with caveats he
states himself. All three routes became cheaper. Reimplementation gained the
most, because the amount of work was what ruled it out for small teams.

There is also a cost to the community. [decomp.dev](https://decomp.dev/) is
sunsetting its main index, writing that "the community aspect of decompilation
has been broken", and
[DarioSamo](https://www.videogameschronicle.com/news/banjo-kazooie-pc-port-decomp-developer-says-ai-generated-pc-ports-are-a-race-to-the-bottom-and-disrespectful/)
of Banjo: Recompiled declined "a race to the bottom".

## Choosing a route

- To run the game on modern machines as it was: static recompilation, if a
  framework for the console exists.
- To know exactly what the code says: matching decompilation, if the compiler
  can be identified.
- To extend the game: reimplementation, especially when much of it is data and
  the original can be measured against.
- To play it today: an emulator or an official release.

The routes can be combined. This project compares its output with the recomp and
with an emulator, uses Ghidra's decompiled C to find its way around the code,
and checks ports against the original's own routines in an interpreter. A
matching decompilation of Legaia would be a better reference than any of these.

<a id="what-this-case-cannot-show"></a>

## Limits of this comparison

- It covers one game. That game is heavily data-driven, which favours
  reimplementation.
- The two projects differ in scope. PSXRecomp is a general framework, and this
  repository covers one game. Neither logged hours, so the amount of work cannot
  be compared.
- As far as this project knows, there is no public decompilation of Legaia, so
  that route is described from other games.
- An engine that reaches the credits can still differ from retail.
- Both projects are still changing.
- This page is written by one of the two projects it compares.

## See also

- [`tooling/method-overview.md`](tooling/method-overview.md)
- [`porting-by-reimplementation.md`](porting-by-reimplementation.md)
- [`tooling/retail-oracle-method.md`](tooling/retail-oracle-method.md)
- [`tooling/verification-ladder.md`](tooling/verification-ladder.md)
-
  [`tooling/retail-kernel-differential.md`](tooling/retail-kernel-differential.md)
-
  [`tooling/reusing-for-other-ps1-games.md`](tooling/reusing-for-other-ps1-games.md)
- [`tooling/recomp-differential.md`](tooling/recomp-differential.md)
