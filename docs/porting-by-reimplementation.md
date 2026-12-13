# Porting a game by engine reimplementation

This page explains how this project ports Legend of Legaia and why it goes about it this way. Three broad methods can bring an old console game to modern machines: decompilation, static recompilation and engine reimplementation. This project takes the third: a playable port and modding hub standing on Ghidra-traced reverse engineering, fresh Rust written from format docs and the traced disassembly, with Ghidra's decompiled C as a pointer to where to read. That is the ScummVM / OpenRCT2 model, not a decompilation and not a static recompilation of `SCUS_942.54`.

[A separate case study](decomp-recomp-reimplementation.md) sets this engine beside a static recompilation of the same game. Each method suits different goals, and none of them is the best in general. The page compares the three, says what this choice costs and buys, and then walks through the method step by step, with the gate that keeps each step honest and an example from this repository. The tool pages hold the detail; this page is the thread that connects them.

Nothing here changes the ground rules: the user supplies the disc, no Sony-owned bytes are committed or shipped, and the engine extracts what it needs at runtime ([legal posture](subsystems/engine.md#legal-posture)).

## Contents

- [Three ways to port a game](#three-ways-to-port-a-game)
- [Why this project reimplements](#why-this-project-reimplements)
- [The method at a glance](#the-method-at-a-glance)
- [Step 1: document the disc and parse its formats](#step-1-document-the-disc-and-parse-its-formats)
- [Step 2: port functions from the disassembly](#step-2-port-functions-from-the-disassembly)
- [Step 3: wire them](#step-3-wire-them)
- [Step 4: replace the toolchain under the game](#step-4-replace-the-toolchain-under-the-game)
- [Step 5: play the whole game on pad input](#step-5-play-the-whole-game-on-pad-input)
- [Step 6: measure against a retail corpus](#step-6-measure-against-a-retail-corpus)
- [Step 7: keep iteration quick](#step-7-keep-iteration-quick)
- [One routine, end to end](#one-routine-end-to-end)
- [What is tested, and the gap each test closes](#what-is-tested-and-the-gap-each-test-closes)
- [The feedback loops](#the-feedback-loops)
- [Evidence grades](#evidence-grades)
- [Traps a newcomer hits](#traps-a-newcomer-hits)
- [Applying this to another game](#applying-this-to-another-game)
- [See also](#see-also)

## Three ways to port a game

The clearest way to separate the methods is by what each one starts with and what it still has to earn.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../site/assets/porting-routes-dark.svg">
    <img alt="Three ways to port a PS1 game. Decompilation starts from the executable rewritten as source, produces source that rebuilds the game, and its fidelity is proved by the byte match. Static recompilation translates the machine code, produces the original game running over a hardware model, and its fidelity is inherited. Reimplementation, this repository's route, starts from format docs and traced behaviour, produces a new engine that loads the game data, and its fidelity is measured against retail states." src="../site/assets/porting-routes-light.svg" width="900">
  </picture>
</p>

| | Decompilation | Static recompilation | Engine reimplementation |
|---|---|---|---|
| **Works from** | The executable, rewritten as source | The executable, translated mechanically | Format docs and the traced behaviour |
| **Starts with** | A check on every function, when matching | The whole game running, with retail behaviour | Free choice of structure, language and platform |
| **Has to earn** | Coverage, names, then a platform layer | Readable structure and the freedom to change it | Every behaviour, and evidence that it matches |
| **What executes** | The original's logic, recompiled from source | The original's code, translated | New code; the original's code is reference only |

**Decompilation** turns the executable back into source code. In a *matching* decompilation the source must compile to the retail bytes, function by function, so the byte match proves the source says what the game does. That gives exact source-level truth, and nothing else on this page gives it. The cost is reproducing the original compiler and its flags, and patient per-function work. A *non-matching* decompilation gives up the proof for speed, and has to test equivalence some other way. Names and types are human work in both. Decompiled source can then be retargeted, which is its own project with its own platform layer, and in return the whole game can be changed at the source level.

It is the right choice when understanding the original exactly is the goal in itself, when source-level modding is the aim, and when the original compiler can be pinned down.

**Static recompilation** translates the machine code into host code, and supplies a runtime for the hardware it used to talk to. The great strength is time: the whole game can run early, with retail behaviour nearly for free, quirks and timing included. The costs are indirect jumps and overlays, which take analysis (in this game, overlays share virtual addresses, so an address alone does not identify a function: [VA aliasing](reference/re-do-not-re-walk.md)), a hardware model that must be faithful, and output shaped like machine code rather than like a program. Changing behaviour means hooks over translated code, and the original executable stays part of the build or the run.

It is the right choice when retail behaviour on modern machines is the product, and when the game's code is tractable to translate.

**Engine reimplementation** writes a new engine that loads the original's data and behaves like the original. The engine's structure, language and platforms are free choices, and new rendering, audio and mechanics are ordinary features. The costs are the mirror image of a recomp's strengths: nothing works until it is built, the road to a first playable game is long, and every behaviour that matches retail has to be found, written and measured. A wrong reading of a routine produces a running game that is quietly different.

It is the right choice when the goal goes beyond the original's behaviour, when the target cannot carry the original's code, and when much of the game is data the engine can load, rather than logic it has to rewrite.

Put shortly: a recomp gets you the game; a reimplementation, plus the oracles that measure it, gets you an engine for the game. Neither is the better route in general. A recomp is the faster way to retail behaviour on a new machine, and a matching decompilation is the only one that proves what the code says. A reimplementation trades both of those away for an engine whose structure is its own, and then has to buy fidelity back by measurement.

## Why this project reimplements

The project has two coordinated tracks: preserving and documenting every asset, and a port the user runs over their own disc. Format documentation is a deliverable here regardless of the porting method, and the disc patcher and language packs are built on it. The port aims to go past the original with retail one toggle away ([fidelity and enhancements](subsystems/engine.md#fidelity-and-enhancements)). And Legaia is heavily data-driven: field scripts, effects and moves are bytecode on the disc, so porting a [VM](subsystems/vm-inventory.md) brings along every script the disc holds for it.

### What it costs

- **Accuracy has to be earned.** A recomp inherits retail behaviour; this port has to reach it, one mechanism at a time, and show by measurement that it has. Most of the tooling linked below exists to pay this cost.
- **A long road to first playable.** Formats, VMs, a renderer, an audio stack and a battle system all have to exist before the game can be played at all.
- **The measuring instruments are a project of their own.** Seeding the engine from retail RAM, scoring frames and keeping baselines honest take real, ongoing engineering.
- **Being faithful is a discipline.** Every enhancement must leave the faithful mode bit-identical when off, or "faithful" stops being a testable claim.
- **Fidelity is a long tail, paid continuously.** The first playable game is far from the last divergence. Every scene, cast and menu screen the corpus has not seen is unmeasured, and parity on what it has seen says nothing about the rest ([step 6](#step-6-measure-against-a-retail-corpus)).
- **It needs accurate reading of the disassembly, not a decompilation.** Each routine the port depends on is read as exactly as a decompilation would read it: the arithmetic, the order of random draws, the timing. What it skips is the matching work, which is most of a matching decompilation's cost: no compilable source, no reproduced compiler and flags, no byte match, and no obligation to read routines the port never relies on. The price of skipping the byte match is that a misreading is not caught at once; the oracles below exist to catch it.

### What it buys

- **New rendering.** Enhanced lighting, volumetric fog, the camera-occlusion fade and SSAO are ordinary passes in the [wgpu renderer](subsystems/renderer-port.md), beside a PSX mode on the native `320 x 240` target that the corpus scores.
- **Its own audio stack.** A from-scratch [SPU and sequencer](subsystems/audio.md) play the game's banks on both hosts, and pack music mixes beside them.
- **More hosts.** The same session runs in a native window and [in the browser](subsystems/browser-host.md), with [VR](subsystems/vr-mode.md) on the site's 3D pages.
- **Modding by game concept.** An [expansion pack](formats/expansion-pack.md) is TOML that names monsters, formations, maps, quests, arts and items, not addresses and byte patches; [run rules](subsystems/run-rules.md) add difficulty and an in-engine randomizer, and [game modes](subsystems/expansion-modes.md) and [netplay](subsystems/netplay.md) are the port's own. Features the disc patcher proves against retail with MIPS hooks graduate into engine toggles ([gameplay tweaks](subsystems/gameplay-tweaks.md)).
- **Rules you can read.** A damage formula, an AI pick or a script opcode is a named Rust kernel, a function of its inputs with none of the engine's `World` state behind it, tagged `// PORT:` with the retail address it was read from, so the retail routine stays its provenance and the [port catalog](tooling/port-catalog.md) can derive what is ported from the tree.
- **No original code executing at play time.** The engine parses data tables out of `SCUS_942.54` and the overlays on the user's disc, and reads a cast module's image to recover which presentation calls each arm makes (`legaia_overlay_images::cast_presentation`), but no MIPS executes, so there is no translated code to carry. Retail routines do execute in the test suite, in an interpreter, as the check on their ports ([step 2](#step-2-port-functions-from-the-disassembly)).

### Fidelity is measured, not inherited

A recomp is faithful as far as its hardware model is, because the original's code runs. Here nothing of the original runs at play time, so fidelity is a measurement, and each instrument scores one axis of it against retail and commits the result as a ratchet that may only rise:

- **Stills.** The [retail comparison corpus](tooling/retail-compare.md) seats the engine where each catalogued retail save state stood (the manifest is [`scripts/scenarios.toml`](../scripts/scenarios.toml)) and scores the frame, camera, player, placements, music, flags, party and enemies per state, in [`scripts/ci/retail-compare-baseline.json`](../scripts/ci/retail-compare-baseline.json).
- **Film.** The [cast-sequence oracle](tooling/cast-sequence-oracle.md) records a spell, summon or monster cast on both sides and scores it frame by frame on the game's own state-machine clock, where a still would see one instant. The [walk film](tooling/walk-film.md) does the same for a field walk on a fixed pad schedule. Films carry retail pixels, so the recordings are never committed, only numbers read from them.
- **Sound.** The [audio-state sweep and real retail PCM](subsystems/audio/state-sweep.md) compare the music and cues against what the emulator actually played, in `scripts/ci/audio-sweep-baseline.json` and `scripts/ci/audio-pcm-baseline.json`. A film's sound cues have a ratchet of their own ([the cue ratchet](tooling/cast-sequence-oracle.md#the-cue-ratchet)).
- **Routines.** The [retail kernel differential](tooling/retail-kernel-differential.md) runs a retail routine off the user's disc in the `crates/retail-exec` R3000 interpreter, GTE included, beside the Rust kernel that ports it, on generated inputs, with no hand reading between the two. The emulator-side instruments watch retail's code run on the inputs a capture happened to hold; this one runs a single routine on inputs it chooses, so it is the only one that reaches inputs no capture holds. Every test declares and proves the routines it runs, and the count of tagged routines it covers is a ratchet (`scripts/ci/differential-coverage-baseline.json`). What it cannot see is when, and with what, the engine calls the kernel.
- **Modules across a walk.** The [shadow walks](#step-6-measure-against-a-retail-corpus) run a whole retail module in the same interpreter beside the engine's own state, from a cast's first pass to its end, and compare what both sides wrote after every pass. They see the engine's call order and what it carries between passes, which a single routine cannot show.
- **The whole game.** The [full-game ladder](tooling/full-game-ladder.md) plays New Game to credits on pad input, segment by segment and as one continuous run.

[The verification ladder](tooling/verification-ladder.md) stacks these with the format docs and port provenance, rung by rung, with what each one cannot see, and [the coverage map](#what-is-tested-and-the-gap-each-test-closes) below lists every instrument by the gap it closes. None of these is a proof in the sense a matching decompilation's byte match is. Each measures what it samples, which is why the corpus takes its denominator from the disc ([capture coverage](tooling/capture-coverage.md)) and why its gates refuse a silent loosening ([ratchet integrity](tooling/ratchet-integrity.md)).

### The boundary, stated honestly

The project does not call this "clean-room". The same people read the Ghidra output and write the Rust, which is not the two-team firewall that term means. The boundary actually enforced is narrower and checkable: the dumps in `ghidra/scripts/funcs/` stay reference material and are never committed, no Sony-derived bytes are committed, and no code is mechanically translated ([legal posture](subsystems/engine.md#legal-posture)).

### The methods complement each other

Choosing one method does not rule out using the others as tools, and this project does so.

- **A static recomp as a differential oracle.** The [recomp differential](tooling/recomp-differential.md) runs a local recompiled build beside the engine, emits one state-trace shape from both, and reports the first frame each channel diverges. A save state holds one instant; a recomp gives a continuous run to compare with, down to [the stream of key-ons](tooling/recomp-differential.md#note-level-audio-differential) a sequencer asks for. The recomp workspace and its traces stay out of the repository.
- **A decompiler as a pointer.** Ghidra's C says where to look, and the disassembly says what is true ([step 2](#step-2-port-functions-from-the-disassembly)). Any source-level truth, from whatever method, makes a stronger reference.
- **An emulator as the judge.** Save states from emulators are the retail corpus itself ([step 6](#step-6-measure-against-a-retail-corpus)).
- **The disc patcher as a proving ground.** Features proved against retail with MIPS hooks, such as randomizer logic and softlock fixes, are expected to graduate into engine toggles ([gameplay tweaks](subsystems/gameplay-tweaks.md)).

In the other direction, the format docs, disc and save-state readers and measurement method are written so that other projects can reuse them, whichever method they chose.

## The method at a glance

The seven steps are listed in the order each one first becomes possible. It is not a waterfall: a subsystem passes through steps 1 to 4 many times, and steps 5 and 6 keep sending work back ([the feedback loops](#the-feedback-loops)).

```mermaid
flowchart TD
    s1["1. Document the disc, parse its formats"] --> s2["2. Port functions from the disassembly"]
    s2 --> s3["3. Wire them: something live reaches each port"]
    s3 --> s4["4. Replace the toolchain under the game"]
    s4 --> s5["5. Play the whole game on pad input"]
    s5 --> s6["6. Measure against the retail corpus"]
    s6 --> s7["7. Keep iteration quick"]
    s6 -- "a divergence: read the disassembly" --> s2
    s6 -- "a format misread" --> s1
    s5 -- "a stall names the missing wire" --> s3
    s3 -- "no caller possible: a missing mechanism" --> s2
    s6 -- "capture coverage: what to capture next" --> s6
    s7 -. "every loop runs faster" .-> s2
```

Every step runs through a gate. A gate here is a check that fails on its own, usually a committed baseline that may only improve ([ratchet integrity](tooling/ratchet-integrity.md)), and a green gate only means what that gate measures.

## Step 1: document the disc and parse its formats

**What is done.** Walk the disc from sectors to sub-assets. Trace each format to the routine that reads it in Ghidra, write the byte-level page, and write a parser with a way back to bytes where a tool needs one. Every format carries a [confidence level](formats/overview.md): Confirmed, Inferred or Unknown.

**What it produces.** [Format pages](formats/overview.md), one parser per format, the [extraction pipeline](tooling/extraction.md), viewers, and the disc patcher built on the same parsers. All of it is useful before any engine exists.

**The gate.** The denominator comes from the disc, not from the work done so far. [Disc coverage](tooling/disc-coverage.md) counts the code bytes inside dumped functions and the entries with a known format class. [Byte accounting](tooling/byte-accounting.md) counts which bytes a parser actually consumes, so a format nobody has walked surfaces as a large residue at the top of a list. Both are ratchets. The patcher's disc-gated oracles patch a scratch copy of the disc, then re-decode it from the patched image to prove the round trip.

**An example.** The bytes `0x01059B84` at the start of a scene's texture entry look like a format's magic number, and read that way they invent a third pack format. They are a DATA_FIELD chunk header, `(TIM_LIST << 24) | payload_len`, wrapping an ordinary pack. [`field-pack.md`](formats/field-pack.md) says so and records how the wrong reading arose. The same discipline applies to validity: an LZS stream that "decompresses without error" proves nothing, since the ring buffer starts as zeros and most inputs decode to something plausible ([`lzs.md`](formats/lzs.md)).

## Step 2: port functions from the disassembly

**What is done.** Dump the function, read the instruction stream, and write a fresh Rust function that does the same thing, then tag it with `// PORT: FUN_<addr>`. The rule is to port and document from the disassembly and use the decompiled C only as a hint about where to look. The C is a rendering, and it fails in repeatable ways: register arguments vanish from calls, stores get reordered or dropped, labels print as calls, and a module imported at the wrong base prints every address shifted by a constant ([decompiler artifacts](tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims)).

**What it produces.** Kernels in the engine's crates that are pure functions of their inputs (no `World`, the engine's whole game state, behind them), a citation in the docs, and a row in the [port catalog](tooling/port-catalog.md), which derives each function's status from the tree on every run and so cannot go stale the way a hand-kept table does.

**The gate.** Three checks, each on a different question. `port-catalog.py --check` ratchets what is ported, with worklists read through [worklist classification](tooling/worklist-classification.md) so that an address which is no real function entry does not read as work.
[Port provenance](tooling/port-provenance.md) asks whether a `// PORT:` address names the routine the Rust implements; its signals rank suspicion rather than prove anything, so `check-port-provenance.py --check` gates the delta: a commit that adds an unwaived finding fails, and each waiver records what the bytes showed.
The [retail kernel differential](tooling/retail-kernel-differential.md) asks whether the Rust computes what the routine computes, by running the routine off the user's disc in an R3000 interpreter beside its kernel, on generated inputs and one scripted `rand()` stream, and comparing the whole regions both wrote.
Each test declares the routines it runs and fails unless the run entered exactly those bytes, and `differential-coverage.py --check` ratchets how many tagged routines a differential runs. A differential settles provenance for the addresses it runs; the rest stay on the ranked worklist ([the verification ladder](tooling/verification-ladder.md)). The interpreter runs every GTE command the hardware defines and COP0's register moves and `rfe`; in a differential test a `syscall`, an undefined GTE command or any other COP0 operation stops the run ([what it can run](tooling/retail-kernel-differential.md#what-it-can-run)), and a test that runs no retail routine says so with `not_a_differential!` and its reason, so it is never counted as coverage.

**How much of each routine is driven.** Once a differential runs nearly every tagged routine, the count of
routines entered stops saying anything new, since a test that walks one arm of a routine enters it.
[Branch coverage](tooling/retail-kernel-differential.md#branch-coverage) measures the rest: the interpreter
enumerates each entered routine's conditional branches from its entry and notes which way each one went while the
suite ran, and `branch-coverage.py` reports direction coverage over the **ported arms**, the branches no scope row
takes out. That figure is what steers the work at this stage. Every direction that is one-way or unreached ends in
one of two places. Either a test drives retail down it and compares the Rust that ports it, or a row in
`scripts/ci/branch-coverage-scope/` takes it out with a verdict (`unported`, `unreachable` or `cannot-drive`) and
a reason read from the disassembly: the callers, the value range that never occurs, what the interpreter would
need to run it.

A scope row is a claim about the game, held to the bar of any other claim, and it must never hide an arm that could
be tested. `--check-scope` checks only its shape (a verdict, a reason, a range that holds a recorded branch, no
range claimed twice); whether the reason is true is a matter of review, and a row whose arm later gets a driver
is deleted, not kept.

Branch coverage is a measurement, not a ratchet, and it has blind spots of its own. A branch counts once retail
takes it, whether or not the test compares that arm's output with its port. The walk does not follow calls, so a
routine's figure says nothing about its callees, and a routine no differential enters has no branches to count.
An arm whose effect the engine's host code carries, rather than the ported kernel, shows as covered on retail's
side whatever the host does with it ([host-owned arms](tooling/retail-kernel-differential/cast-walks-host.md#host-owned-summon-arms));
the shadow walks in step 6 are where that half is checked.

**An example.** A sweep for writers of `_DAT_8007B8C2` searched the absolute `lui` + offset form and found none, which was read as "BSS zero-init sets the value", then as "retail runs with the flag at 0", inverting the flag's documented polarity. Its writer is `0x80015F08 sh v0,0x5aa(gp)`, a gp-relative store that scan could not see, and the executable's header clears no BSS at all. The chain is in [`ghidra.md`](tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims), and it is why a negative result is held to the same evidence bar as a positive one.

## Step 3: wire them

**What is done.** Give each port a caller that a host can reach. A ported function is not done until something live reaches it: an unwired port compiles, passes its own unit tests, reads as progress and does nothing for a player.

**What it produces.** Ports that a host reaches, and for the rest an explicit statement of why not: `// NOT WIRED:` names what must exist first, and `// REPLACED-BY:` names the different mechanism that does the routine's job.

**The gate.** Two measurements, one static and one at runtime. `port-catalog.py --live` builds a call graph from the hosts' real entry points, and every ambiguity resolves toward reachability, so what `--not-live` reports is a hard floor on what cannot run.

[Live-audit triage](tooling/live-audit-triage.md) settles each row with a verdict: `WIRE`, `DISCLOSE`, `DELETE`, `REPLACE` or `FALSE INERT` (the audit's own error, fixed in the audit). The [runtime denominator](tooling/port-catalog.md#the-runtime-denominator-replay-port-coveragepy) then asks what a replay actually entered, and [reach triage](tooling/reach-triage.md) records the verdicts. Two worklists come from retail's side: [playthrough coverage](tooling/playthrough-coverage.md) plays a scripted segment of retail with a breakpoint on every dumped function no page explains, and the [field-op census](tooling/field-op-census.md) says whether any scene on the disc issues an opcode arm at all.

Because three hosts run one engine, [host drift](tooling/host-drift.md) gates catch a feature wired into only one. Those gates read source. The [host pair run](tooling/host-drift.md#the-host-pair-run) plays one pad script in the native window and the browser page and pairs them by world frame, picture against picture and state against state, which is the one check that sees the page's JavaScript and GL state.

**An example.** Three field effect handlers stay unconverted across coverage runs, which reads as "a composed-overworld ladder would reach them". That reading is falsified: no production path constructs an actor on any of the three, so the gap is a constructor, not a test ([measurement readings](reference/re-do-not-re-walk.md#measurement-readings)). The runtime side has a sharper form too: an anchor tagged `NOT WIRED` that a passing oracle executed has the highest priority, since an oracle traversing stub code can certify behaviour nothing implements.

## Step 4: replace the toolchain under the game

**What is done.** Find the line between the game's own logic and the PlayStation toolchain it was built on, then keep the first and replace the second with new foundational libraries. Sony's PsyQ libraries are statically linked into `SCUS_942.54`, where they appear as recognisable address clusters. The game's own logic is above them and mostly lives in overlays.

| Retail | The port |
|---|---|
| libsnd / SsAPI sequencer | `Sequencer` in [`engine-audio`](subsystems/audio.md) |
| libspu and the SPU hardware | `spu::Spu`, with `AudioOut` (cpal) and `WebAudioOut` |
| GTE and GPU | The GTE model in `render-kernels`; [`engine-render`](subsystems/renderer-port.md) on wgpu natively, WebGL2 in the browser |
| CD streaming | The `Vfs` backends and CD streaming host traits in `engine-scene` |
| Memory card | The card flow in `engine-menus`, the writer in `engine-menu-runtime`, `legaia_save` |
| MDEC movies | [`mdec`](../crates/mdec/README.md), with XA audio in sync |

The line is not simply where a library ends. It depends on what a player can observe:

- **Game decisions stay game logic, even when they sit next to the hardware.** The visible-tile crop, the actor cull and the per-primitive rejects are retail's choices, so the port makes the same ones ([`renderer.md`](subsystems/renderer.md)).
- **Observable hardware behaviour is modelled, not swapped away.** Voices, ADSR, the Gaussian resampler and reverb are all in the SPU model. The GTE's register limits, vertex snap and dither sit behind PSX mode ([renderer port](subsystems/renderer-port.md#psx-style-rendering)).
- **A library's documented format may not be the game's.** Legaia's SEQ departs from stock PsyQ SEQ, and reading it as stock plays music about three times too fast ([`seq.md`](formats/seq.md)).

**What it produces.** A foundation that runs on hosts the original never knew, with instruction-level reference kernels (such as `seq_calc`) kept beside the practical implementation to pin the behaviour.

**The gate.** [The layering gate](subsystems/engine.md#the-layering-gate) keeps kernel crates from reaching the session, renderer or a host, and a `wasm32` type-check holds the shared session free of native dependencies. What the replacement *does* is measured in step 6: the [image channel](tooling/retail-compare.md#the-image-channel) at the [native target](subsystems/renderer-port.md#the-native-target), and audio through the [audio-trace oracle](subsystems/audio/trace-oracle.md) and [real retail PCM](subsystems/audio/pcm.md).

**An example.** The audio stack runs both hosts from one core, with only the output differing. Its scene-entry behaviour is a sequence every host owes, and the docs record [what each missing step sounds like](subsystems/audio/bgm-scene-entry.md#the-cold-scene-entry-sequence-and-what-each-missing-step-sounds-like).

## Step 5: play the whole game on pad input

**What is done.** Play New Game to credits with no human, on pad input alone. A scripted hand walks, talks, fights, heals and shops by pressing the buttons a player would. Story and battle defects that no unit test sees appear here, and a game that cannot be finished is not a port.

**What it produces.** The [full-game ladder](tooling/full-game-ladder.md). The story is cut into segments between milestones anchored to retail saves, and each segment climbs the tiers `loads`, `enters`, `progresses` (the player is placed on doors) and `pad` (pad input only). The [continuous run](tooling/full-game-ladder.md#the-continuous-run) then plays one session from New Game with no re-seeding, so it has to arrive at each stretch with the levels it earned and the items it bought. Alongside it, the [soak harness](tooling/soak-harness.md) throws seeded, game-shaped random input at every scene and minigame.

**The gate.** The tiers are ratcheted in a committed baseline, and a red run may not be turned green by lowering them. One random stream can hide a fight won only by the deal, since a change that shifts one draw re-deals every later encounter, so [the seed set](tooling/full-game-ladder/running.md#the-seed-set) repeats the whole run on other streams, and each asserts its own row. [Record and replay](tooling/determinism-replay.md) keeps it all reproducible: the same input gives bit-identical traces. The soak harness's fixed findings stay as hard-fail replays.

**What it cannot see.** Fidelity. The ladder proves the game can be finished and compares nothing with retail, and the soak harness's detectors are internal-consistency checks. [Gate replay](tooling/gate-replay.md) carries a ladder run across: it plays the engine's own pad on retail beat by beat, resynchronised at each state gate, and reports the gaps, positions and random draws per beat.

It also cannot see past its own hand: a write the pad could not make can hide a softlock that only shows on a host
([the trap](#traps-a-newcomer-hits)). So the hand's presses go through the hosts' pad gate, and every other write it
makes of that kind is a named, counted [shortcut](tooling/full-game-ladder.md#shortcuts).

**An example.** A stall is a diagnosis rather than a red light. The report names the script instruction that parked, the door gate that refused, the story flag never set and the disc records that set it ([how to read a stall](tooling/full-game-ladder.md#how-to-read-a-stall)). The page also says what the ladder cannot claim, such as a segmented tier that places the player proving doors and scripts but not locomotion ([what it cannot measure](tooling/full-game-ladder.md#what-it-cannot-measure)).

## Step 6: measure against a retail corpus

**What is done.** Capture moments of the original as emulator save states. For each, read what retail was doing out of the state's own memory, put the engine in the same situation through its own load path, and score the difference per channel, worst state first. The channels cover what a player notices: the frame on screen, player position, camera, NPC placement, facing, the music track, story flags, party, enemies and more ([channels](tooling/retail-compare.md#channels)). The method is written up engine-neutral in [the retail-oracle method](tooling/retail-oracle-method.md).

**What it produces.** The [retail comparison corpus](tooling/retail-compare.md) and its siblings: the [cast-sequence oracle](tooling/cast-sequence-oracle.md) and the [walk film](tooling/walk-film.md) for what unfolds over time, the [audio sweep and real PCM comparison](subsystems/audio/state-sweep.md) for sound, the [retail kernel differential](tooling/retail-kernel-differential.md) for single routines run off the disc, and the [recomp differential](tooling/recomp-differential.md) for continuous traces. Its reports are a worklist, with a [catalogue of divergence shapes](tooling/retail-compare.md#divergence-shapes) saying what each pattern usually means.

**The gate.** Per-state, per-channel [scores may only rise](tooling/retail-compare.md#the-ratchet). Two more gates protect the ratchet itself ([ratchet integrity](tooling/ratchet-integrity.md)): a baselined value that moved the wrong way needs a reasoned entry in a ledger that is never pruned, and a test that skipped for want of its data is not counted as passed.

**Films.** A film's recordings carry retail pixels and are never committed, and its block score moves a little with every change, so that score is reported before and after on one command.
Its discrete channels repeat exactly and are held to a baseline. A cast plays the cue retail plays, on the same clock, or it does not ([`film-cues.py`](tooling/cast-sequence-oracle.md#the-cue-ratchet)). Under one pinned configuration a pixel is retail's or it is not, so [`film-strict.py`](tooling/cast-sequence-oracle.md#the-strict-film-score) holds identical pixels and frames and ranks the worst moments. A walk film's `rand()` words, the battle-end set, the field sound set and the cutscene set are ratcheted the same way ([the films rung](tooling/verification-ladder.md#rung-5-films)). No instrument blesses itself: `--propose` writes a candidate baseline beside the committed one, for review.

**Order and timing.** A film can score low with every routine right, because the engine reaches an arm after another number of `rand()` draws and the arm's look is its draws. The film logs retail's seed word every vsync and can seat the engine's stream on it at a named phase ([the rand stream](tooling/cast-sequence-oracle.md#the-rand-stream)), which separates a wrong routine from a different deal. A forced run goes further and opens every pass on retail's word; it is read beside the free run, because forcing hides a wrong number of draws ([the rand ledger](tooling/cast-sequence-oracle/strict-score.md#the-rand-ledger)). Frames pair on the game's own clock, never on wall time ([the pairing rule](tooling/cast-sequence-oracle.md#the-pairing-rule)).

**Between a routine and a state: the shadow walks.** A one-routine differential chooses its inputs and sees none of
the engine around the kernel; a save state sees the whole engine, at the one instant it holds. The shadow pattern
sits between the two. A whole retail module runs in the interpreter across a walk, a cast from its first pass to
its end, while an engine `World` seated off the same records runs the engine's own code for it on retail's phase.
After every pass, the seats, rates, rows and polls each side wrote are compared
([the summon band shadow](tooling/retail-kernel-differential/cast-walks.md#the-summon-band-shadow),
[the tick-body walk](tooling/retail-kernel-differential/frame-steps.md#the-tick-body-walk)).

It finds defects that per-routine coverage misses, because those defects live in the order the engine calls
things and in what it carries from one pass to the next, not inside any one routine. An arm that misses its step
over a poll leaves every later arm a pass late. A hit tint relights a seat an earlier pass hid or felled. A held
poll runs a second countdown once it lets go. A trail paced by a fixed count of ticks retracts at a different rate
from retail's once-a-pass rule. Each kernel can match its own differential while the composition does not. What a
walk stubs or does not stage (a wrapper whose finisher never runs, a camera the shadow does not have) is named in
the test as outside it, so the comparison does not claim more than it runs.

**Keeping it wide.** A corpus grows where capturing is easy, and parity on those moments says nothing about the rest. [Capture coverage](tooling/capture-coverage.md) takes the denominator from the disc, listing every scene, monster, enemy attack, player cast and menu screen, then ranks what no state shows yet. As parity is reached on what the corpus holds, the corpus is extended into what it does not hold, so the headline keeps measuring more of the game.

**An example.** On `noaru_field_card_walk`, the engine's frame is black where retail shows a floor, with every other channel exact. That pattern points at one thing: a mesh-bearing ambient part seated off its anchor. Noaru's ice floor rides the camera focus through move-VM extension op `0x24` ([world position lerp](subsystems/move-vm-overlay-ext.md#world-position-lerp-0x24--0x2a-and-box-gates-0x06--0x07)). The frame pointed at the gap, and the mechanism itself is read from the move VM's overlay extension.

## Step 7: keep iteration quick

**What is done.** Focused performance rounds, run now and then rather than continuously, on two costs: what the engine costs a player, and what a change costs a developer. Every other step's value depends on how often it can run. An oracle that takes too long gets run less, and defects survive longer.

**What it produces.** [Frame benchmarks](tooling/frame-bench.md) on both hosts, covering frame time, allocations and scene entry, and [build and test profiles](tooling/build-and-test-speed.md) with an edit-time `dev-fast` path, a result cache on the corpus, and a parallel [full gate](tooling/build-and-test-speed.md#the-full-gate). The numbers are before-and-after comparisons on one machine, deliberately not committed: a frame-time gate on a shared machine can only flake. Counts do not flake, so the [cost ratchet](tooling/frame-bench.md#cost-ratchet) commits those instead: draws and allocations per frame on tick-locked runs, and the shipped bundle's size.

The same pressure shapes the differential's tooling. A branch-coverage record is one run of the interpreter suite,
and its worksheet lists a routine's branches beside the ranges its `// PORT:` tags cite, so classifying an arm
needs no rebuild. The scope rows are split by area across files, so that parallel branches adding rows touch
different files and do not conflict ([branch coverage](tooling/retail-kernel-differential.md#branch-coverage)).

**The gate.** A speedup is proved by the output, not by the timing. The ladder's trace with its
wall-clock fields stripped must match line for line, and a patcher feature's `.ppf` from a fixed
seed must hash the same ([profiling](tooling/build-and-test-speed.md#profiling-without-perf)). A
cache has to key on everything its result depends on: the corpus's [result
cache](tooling/retail-compare/running.md#parallel-states-and-the-result-cache) hashes the binary, disc,
state, memory card, manifest row, frame mode and environment, and a bless or a check never reads it.
In the browser, the [frame hash](tooling/frame-hash.md) steps the play page tick by tick on a
scripted pad and compares two bundles frame for frame. A rise in a ratcheted count is a loosening
and takes a ledger entry like any other.

**An example.** The `readPixels` on the battle transition's arming frame is expensive, and an asynchronous read would remove the wait. It would also land the capture frames later, which moves the transition, so that is not an optimisation available here ([what the numbers have shown](tooling/frame-bench.md#what-the-numbers-have-shown)). The deferred work that was taken is a pure function of what the load captured, so its reader gets what it would have had.

## One routine, end to end

The method is easiest to judge on a routine small enough to read whole. `FUN_80019B28` in `SCUS_942.54` is the 12-bit bearing: given two points on the ground plane it returns a heading, `0x000` toward `+Z` and `0x400` toward `+X`. Battle code calls it whenever an actor turns to face another (a strike's approach, a cast's caster turn), and the move VM and the field facings reach it too. It is a leaf of 138 instructions with no stack frame ([`battle-action-helpers.md`](subsystems/battle-action-helpers.md)).

**What the instructions say** (grade `disassembly`, from the dump `ghidra/scripts/funcs/80019b28.txt`, which is not committed):

- The four arguments are halfwords in `a0..a3`: `p1z`, `p1x`, `p2z`, `p2x`. `subu a2,a2,a0` at `0x80019B2C`, and `subu a3,a3,a1` in the delay slot at `0x80019B34`, take the displacement in 32 bits, so a delta between two extreme halfwords runs past `i16` and does not wrap.
- Two `bgez` tests negate each negative leg and build a quadrant code in `v1`: `2` for a negative `dz` (`li v1,0x2` at `0x80019B3C`), plus `1` for a negative `dx` (`0x80019B4C`). A `beq` tree at `0x80019B50..0x80019B78` dispatches the four codes.
- Each quadrant compares the legs with `slt` and branches round the divide when the shorter leg is zero, so no `div` sees a zero divisor. Otherwise it shifts the shorter leg left by 11 and divides by the longer (`sll v0,a3,0xb; div v0,a2`), an index in `0..=0x800`.
- The index reads a signed halfword (`lh`) from a table at `0x8006F4C8` (`lui v1,0x8007; addiu v1,v1,-0xb38`), and the quadrant's constant (`0x400`, `0x800`, `0xC00` or `0x1000`) is added or subtracted. Every path ends at one `andi v0,v1,0xfff` (`0x80019D44`).

**The Rust.** `legaia_engine_system::trig::bearing12` in [`crates/engine-system/src/trig.rs`](../crates/engine-system/src/trig.rs) carries the tag and the same algebra. It takes the displacement as `i32` for the reason in the first bullet; abridged and reformatted:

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

The table is not copied. `atan_lut()` computes entry `i` as `trunc(atan(i / 2048) * 4096 / 2pi)`, the arctangent of the ratio in 4096ths of a turn, truncated toward zero.

**The check.** [`crates/retail-exec/tests/bearing.rs`](../crates/retail-exec/tests/bearing.rs) holds two tests, and both skip without a disc:

- `the_bearing_is_the_retail_bearing` opens with `differential!(scus(BEARING))`, so it fails unless the interpreter entered `0x80019B28` with the bytes of the disc's `SCUS_942.54` there. It calls the retail routine on twenty thousand random point pairs, drawn at four spans from the whole `i16` plane down to sixteen units, plus a grid of short distances round the origin, and compares `v0 & 0xFFF` with the port on each.
- `the_port_arctan_table_is_the_retail_one` runs no routine, so it is declared `not_a_differential!` with that reason and is not counted as coverage. It compares all `0x801` computed entries with the table in the disc's executable.

```bash
LEGAIA_DISC_BIN=/path/to/disc.bin \
  cargo test -p psx-retail-exec --test integration bearing
```

**What it caught.** The first port of the table rounded where retail truncates. Rounding moves 1037
of the 2049 entries up by one unit, and the differential disagreed with the port on about half of
its inputs. A heading one 4096th of a turn off is invisible in a still and lost in a film's noise,
so no other instrument would have named it. Routing every caller through the one exact port then
exposed a second defect, found by reading the callers' instructions rather than by a test: move VM
sub-op `0x3A` calls this routine with the player as `p2` (`0x801D484C..0x801D486C`), and the port
had used a floating-point `atan2` measured from `+X`, so every angle it wrote was `0x400` minus
retail's. Its unit test asserted the mirrored convention, which is how a test can hold a defect in
place.

**What it does not show.** That the battle code calls the bearing with the right points at the right moment. That half is measured where a player would notice it, by the films and stills; [three quiet defects](decomp-recomp-reimplementation.md#three-quiet-defects-and-what-found-them) include one where the bearing was right and its caller fed it the wrong point.

## What is tested, and the gap each test closes

Each step's gate closes one kind of gap and is blind to another. The tables below list every instrument by the gap it closes, what it is held against, and what it cannot see. The last column says how it fails: a **ratchet** is a committed baseline that may only improve, a **test** is a hard assertion, and a **report** is read by a person and gates nothing.

### Is everything read, ported and wired?

| Gap | Instrument | Held against | Cannot see | Kind |
|---|---|---|---|---|
| Bytes no parser reads, code nobody dumped | [Disc coverage](tooling/disc-coverage.md), [byte accounting](tooling/byte-accounting.md) | The disc's code images and archive entries | What the code does with the data | Ratchet |
| A writer that disagrees with its reader | The patcher's [round-trip and runtime oracles](tooling/randomizer-internals.md#tests) | The patched image re-decoded; the engine's grant kernels | Retail running the patched disc | Test |
| A routine nobody has ported | [Port catalog](tooling/port-catalog.md), [worklist classification](tooling/worklist-classification.md) | Function entries in the dumped images | Code no dump has cut into functions | Ratchet |
| A port nothing calls | `port-catalog.py --live`, [live-audit triage](tooling/live-audit-triage.md) | A call graph from the hosts' entry points | Whether a reachable port ever runs | Ratchet |
| A port no run enters | [Runtime denominator](tooling/port-catalog.md#the-runtime-denominator-replay-port-coveragepy), [reach triage](tooling/reach-triage.md) | What the replays executed | Paths no replay walks | Report |
| Code retail runs that no page explains | [Playthrough coverage](tooling/playthrough-coverage.md) | Retail under breakpoints on a scripted segment | Anything off the segment | Report |
| An opcode arm that looks untested | [Field-op census](tooling/field-op-census.md) | Every script carrier on the disc | Whether the port's arm is right | Report |

### Is each routine the right one, computing the right thing?

| Gap | Instrument | Held against | Cannot see | Kind |
|---|---|---|---|---|
| A tag naming the wrong routine | [Port provenance](tooling/port-provenance.md) | The bytes at the tagged address | The arithmetic under a correct tag | Ratchet |
| A routine that computes something else | [Retail kernel differential](tooling/retail-kernel-differential.md) | The routine itself, run off the disc in an R3000 interpreter | When, and with what, the engine calls it | Test, coverage ratchet |
| An arm of a routine that no test drives | [Branch coverage](tooling/retail-kernel-differential.md#branch-coverage) and its scope rows | The directions retail's branches take as the suite runs | Whether the test compares the arm; whether a scope row's reason is true | Report |
| A defect in the engine's call order, or in state carried between passes | [Shadow walks](tooling/retail-kernel-differential/cast-walks.md#the-summon-band-shadow): the band shadow, the summon walk, the tick-body walk | A whole retail module run beside the engine's `World`, pass by pass | What the walk stubs or does not stage | Test |
| A reference GTE that shares the port's defect | The interpreter's [own GTE](tooling/retail-kernel-differential.md#the-gte) | The hardware documentation, not the port | Hardware the documentation gets wrong | Test |

### Does it look, move and sound like retail?

| Gap | Instrument | Held against | Cannot see | Kind |
|---|---|---|---|---|
| A wrong frame, camera, placement or facing | [Retail-compare](tooling/retail-compare.md) state and [image](tooling/retail-compare.md#the-image-channel) channels | A save state's RAM and displayed VRAM | Time; whatever the seed installed | Ratchet |
| A moment no capture shows | [Capture coverage](tooling/capture-coverage.md) | Every scene, monster, cast and screen the disc defines | Whether a covered moment matches | Report |
| A cast in the wrong order, length or timing | [Cast-sequence oracle](tooling/cast-sequence-oracle.md) | An emulator recording, a row a vsync, paired on the game's clock | The rest of the fight; residuals under retail's own spread | Report |
| A pixel a film draws differently | [Strict film score](tooling/cast-sequence-oracle.md#the-strict-film-score) | The Seru and enemy films on retail's random words, pixel for pixel | Films outside the two sets | Ratchet |
| A missed pixel with no known cause | [Register of pixel reasons](tooling/pixel-reasons.md) | The pixels each claimed cause corrects or masks, on the stills and the strict films | A cause nobody has measured | Ratchet |
| A battle's end that parts from retail | [Battle-end ratchet](tooling/cast-sequence-oracle/battle-end.md#the-battle-end-ratchet) | The battle-end set's recordings: cues, reach, length, `rand()` at open | Fights outside the set | Ratchet |
| A random draw taken in another order | The film's [rand stream](tooling/cast-sequence-oracle.md#the-rand-stream) seat, the walk films' [rand ratchet](tooling/walk-film.md#the-rand-ratchet); the differential's scripted `rand()` | Retail's seed word, logged every vsync | Draws outside a recorded stretch | Ratchet |
| A walk or camera ease that unfolds differently | [Walk film](tooling/walk-film.md) | Retail on the same state and pad schedule | Any other state or schedule | Report |
| A cutscene or field sound off retail's clock | [Cutscene films](tooling/walk-film.md#cutscene-films), [field sound ratchet](tooling/walk-film.md#the-field-sound-ratchet) | Retail's record program counter, camera and sound edges, vsync by vsync | Beats and scenes outside the sets | Ratchet |
| A run that parts from retail between two states | [Gate replay](tooling/gate-replay.md) | The engine's pad replayed on retail, beat by beat | What retail would have pressed instead | Report |
| A divergence on a continuous run | [Recomp differential](tooling/recomp-differential.md) | A static recompilation's state trace | The recomp's own hardware model | Report |
| A cue that stops playing or lands off the clock | [Film cue ratchet](tooling/cast-sequence-oracle.md#the-cue-ratchet), [cue differential](subsystems/audio/differentials.md#the-cue-differential) | Retail's cue ring, sampled every vsync; its drainer run off a state | Cues outside the committed film sets | Ratchet |
| The wrong track, tempo or volume | [Audio state sweep](subsystems/audio/state-sweep.md) | libsnd's records in every state's RAM | The waveform | Ratchet |
| Wrong notes or voices | [Audio trace](subsystems/audio/trace-oracle.md), [keying differential](subsystems/audio/differentials.md#the-keying-differential) | SPU registers; retail's sequencer run in the interpreter | The mixed sound | Test |
| A mix that sounds different | [Real retail PCM](subsystems/audio/pcm.md) | The emulator's recorded output | States with no recording | Ratchet |

### Does it hold together as a program?

| Gap | Instrument | Held against | Cannot see | Kind |
|---|---|---|---|---|
| A game that cannot be finished | [Full-game ladder](tooling/full-game-ladder.md): segments, continuous run | Retail saves at each story milestone | Fidelity: it compares nothing with retail; whatever its hand writes past the pad | Ratchet |
| A state the harness reached that a player cannot | The hosts' [pad gate](tooling/full-game-ladder.md#input-conventions-in-both-passes) under the hand; the [shortcut census](tooling/full-game-ladder.md#shortcuts) | The hosts' own pad path (`BootSession::claim_tick`) | A world write nobody has named as a shortcut | Report |
| A run won only by the deal | [The seed set](tooling/full-game-ladder/running.md#the-seed-set) | The same run on other random streams | Streams outside the set | Ratchet |
| A panic, softlock or endless battle | [Soak harness](tooling/soak-harness.md) | Nothing of retail: its own detectors | Retail divergence, a wrong picture or sound | Test |
| A run that does not repeat | [Determinism replay](tooling/determinism-replay.md#determinism-gate) | The same input, run twice | Whether the repeated result is right | Test |
| A feature wired into one host | [Host drift](tooling/host-drift.md) gates, the `wasm32` type-check | The other host's source | What the page draws | Test |
| A page that draws differently from the window | [Host pair run](tooling/host-drift.md#the-host-pair-run) | The native window on the same pad script | Retail: both hosts can be wrong together | Report |
| A speedup that changed the picture | [Frame hash](tooling/frame-hash.md), stripped ladder trace | The same run on the previous build | Fidelity; hashes differ between drivers | Report |
| A frame that got more expensive | [Cost ratchet](tooling/frame-bench.md#cost-ratchet), [frame bench](tooling/frame-bench.md) | Committed counts of draws, allocations and bundle bytes | Time itself; the bench asserts nothing | Ratchet |
| A kernel crate reaching a host | [The layering gate](subsystems/engine.md#the-layering-gate) | A committed table of crate edges | Behaviour | Test |

### Are the measurements themselves honest?

| Gap | Instrument | Held against | Cannot see | Kind |
|---|---|---|---|---|
| A baseline quietly lowered | [Loosening ledger](tooling/ratchet-integrity.md#a-baseline-may-not-loosen-silently) | Every baseline at the base revision | A value that was wrong when blessed | Test |
| A measurement that never ran | [Skip tally](tooling/ratchet-integrity.md#a-skipped-test-is-not-a-passed-test), the full gate's preflight | Skips counted by reason where the data is | A test that returns early without a skip line | Test |
| An instrument that blesses itself | `--propose`, [the full gate](tooling/build-and-test-speed.md#the-full-gate) | A candidate file beside the committed baseline | Whether the reviewer read it | Test |
| A fix undone by a later merge | [`revert-scan.py`](../scripts/ci/revert-scan.py), in the full gate | Each removed line's blame within the branch | Whether the removal was meant | Report |
| A claim resting on a rendering | [Evidence grades](#evidence-grades), the [falsified register](reference/re-do-not-re-walk.md) | The instructions at stated addresses | A grade nobody re-audits | Review |
| A test that could not have failed | [The fix reverted, the test watched to fail](#traps-a-newcomer-hits) | The defect the test guards | Defects nobody has seen yet | Review |
| An arm taken out of the count to hide it | The scope row's verdict and reason, `--check-scope` | The disassembly the reason cites | A false reason in the right shape | Review |

Three patterns run through the tables. An instrument that runs retail's own code (the differential and its shadow walks, a film, real PCM) can disagree with the port in ways its author did not think of, and one that compares the port with itself (the soak harness, determinism, the host pair) cannot speak about retail at all. A report-only instrument is not a weaker one: a film's recordings stay uncommitted because they are Sony-derived, and its block score is reported because it moves with every change, not because its findings count for less. And the third table samples the game where a capture stands, which is why capture coverage sits in it: a denominator from the disc says how much of the game the samples reach.

## The feedback loops

The arrows that run backwards do most of the work.

- **From corpus to disassembly.** A divergence is read for its shape, then either the instrument or the engine is at fault. If it is the engine, the mechanism goes back to step 2, or to step 1 if a format was misread.
- **From ladder to wiring.** A stall names the parked op and the unset flag, which usually means a port with no caller, or a routine that was never ported.
- **From wiring to porting.** A port that cannot be given a caller exposes what is missing above it, such as the constructor in step 3's example.
- **From denominator to worklist.** Coverage over the disc finds new work, and a rising worklist after a dump pass means the measurement got wider, not that the work went backwards ([disc coverage](tooling/disc-coverage.md#why-this-exists-alongside-the-port-catalog)).
- **From every step to the falsified register.** A disproved reading is kept with its reasoning: the tempting reading, the decisive instruction, capture or count, and what is true instead ([do not re-walk](reference/re-do-not-re-walk.md)). Each newcomer finds the same wrong readings plausible for the same reasons.
- **From branch coverage to a shadow.** An arm whose effect lives in the engine's host code counts as covered once retail takes it, so the half the host owns goes to a shadow walk, which compares it pass by pass ([step 6](#step-6-measure-against-a-retail-corpus)).

Measurement is corrected this way as much as the game is. The Sol Tower stair walks miss on `camera` by a position-shaped amount, which reads as a defect in the follow compose. The engine's seat equals retail's staging descriptor to the unit, and retail's live pose is short of it, because the ease only runs while the player moves. The answer is in what the channel compares against, and the wrong reading goes in the register ([measurement readings](reference/re-do-not-re-walk.md#measurement-readings)).

### Where the yield moves

Each instrument pays most while it is young, and the loops shift their weight as it ages. Arm by arm, branch
coverage turns up defects quickly while most ported directions are undriven. Once most of them are driven, a new arm test mostly ends as a scope row (an arm read, and shown unreachable or
deliberately unported) rather than as a defect. The shadow walks and the captures keep finding defects past that
point, because what is left is mostly not inside a routine. It is in the engine's composition, which a shadow sees,
and in timing and pacing, which only retail running sees.

This is a property of the method, not a verdict on the port. A falling defect rate on one instrument is the signal
to move effort to the next one, not evidence that the port is right where that instrument cannot look. The scope
rows a saturated instrument leaves are still worth their cost: each is a reasoned claim about the game that a
later reader does not have to derive again.

## Evidence grades

A claim about the original carries a grade naming what it rests on, and it takes the grade of its weakest load-bearing piece ([the evidence column](reference/re-settled-threads.md#the-evidence-column)):

- **`disassembly`:** instructions at stated addresses, branch and store sequences. The strongest grade, and only as good as the addresses it cites.
- **`capture`:** a save state, a probe log, a disc-derived oracle.
- **`decompiled-C`:** Ghidra's rendering, an inferred signature, a label someone typed into the database. This grade marks a claim nobody has confirmed against instructions, which makes it a re-audit worklist and not a verdict of wrong.
- **`inference`:** reasoning from surrounding facts or from absence, usually stated openly.

A docs page is not a grade of its own. A statement on one carries the grade of what it cites, and a statement with no citation is a hypothesis until someone re-reads the listing. Grades let a reader see how much weight a claim will bear, and they make the audit cheap: the re-audits that falsify claims here find them in the `decompiled-C` bucket.

## Traps a newcomer hits

**Green tests are not parity.** A test can only fail on what its author thought to check, and three quieter failures sit beside that one. A disc-gated test that finds its input missing reports `ok` ([a skipped test is not a passed test](tooling/ratchet-integrity.md#a-skipped-test-is-not-a-passed-test)). An oracle can have no way to disagree: `pcm_oracle`'s "retail" window is the engine's own mixer seeded from a snapshot, which is why [real retail PCM](subsystems/audio/pcm.md) records the emulator's actual output. And a corpus channel may measure less than its name suggests: `party` and `inventory` are seeded from the retail window, so on their own they check the seeding ([channels](tooling/retail-compare.md#channels)).

**A test is evidence only if it could have failed.** Two rules follow, one for each colour a test can show.

- *Show that a green test catches the defect it guards.* Revert the fix, watch the test fail, and restore it. The
  soak harness holds its replays to this: a fixed finding's replay must stop firing on the fixed engine and still
  fire without the fix, since a detector that changed since can leave it passing for the wrong reason
  ([checked both ways](tooling/soak-harness.md#reproducing-and-triaging-a-finding)). An invariant (idempotence, an
  unchanged total, a sorted list) passes vacuously when its subject never ran: a ladder rung meant to show that
  re-applying an inventory Arrange leaves the bag unchanged compared two empty bags, because an earlier step had
  emptied it ([measurement and corpus](reference/re-settled-threads/measurement-corpus.md#threads)).
- *A red test may be asserting the defect, not retail.* A test written beside a port encodes the port's reading,
  so when a fix turns it red, read the test against the disassembly before changing the code back. The bearing's
  unit test held the mirrored angle convention in place ([one routine](#one-routine-end-to-end)), and a
  byte-accounting test required a label that was true of the instrument and false of the disc
  ([byte accounting](tooling/byte-accounting.md#tests)).

**A still frame cannot prove a cast.** The corpus scores one frame per state, and a cast runs for hundreds of vsyncs. A high image score on a mid-cast state says that frame is close, and nothing about the order, timing or length around it. On most summons the state's one instant is the white flash, which the metric cannot see under. The [cast-sequence oracle](tooling/cast-sequence-oracle.md) records both sides and pairs frames on the game's own state-machine clock.

**A tolerance that suits a rough port flatters a close one.** A block score with a colour tolerance ranks a missing wall above a rounding difference, which is right while walls are missing. Later it reads `1.000` on frames where a good share of the pixels differ, and a film's mean of it hides an effect that is absent for two frames. Once it stops ranking states, count identical pixels under one pinned configuration, keep the old score as an alarm, and never call a score under a tolerance a match ([make a match mean identical](tooling/retail-oracle-method.md#make-a-match-mean-identical)).

**A save state replays old RAM.** A state holds the RAM of the disc that booted it, so loading it onto a freshly patched disc keeps the old executable, overlays and models resident. A fix can look absent, and a fixed defect can look present. PCSX-Redux will also silently apply a `.ppf` sitting beside the image. Verify disc edits from a cold boot or a memory-card load, and read the resident executable out of the state rather than trusting a file name ([patched-disc taint](tooling/pcsx-redux-automation.md#patched-disc-taint)).

**"No static caller" is not dead code.** Most game logic lives in overlays loaded at runtime, and much of it is reached through pointer tables and actor templates. "No caller found" becomes "no reference exists" only after a search of every image's bytes in every encoding an address can take ([address reference scan](tooling/address-reference-scan.md)), and a search can fail in its own ways: a `grep` through `| head` reads as empty when the pipe cuts it off before the hit ([shell observer traps](tooling/shell-observer-traps.md)).

**A harness can play a game no player can.** A playthrough harness reaches a state only the pad reaches either by
writing world state directly or by sending the pad around a gate the hosts apply, and either way a softlock that
only shows on a host hides from it. Here a helper-record card stayed up over a scripted beat; under it the hosts fed
the field an empty pad, so a player could not go on, while the ladder hand wrote its pad straight into the world and
passed. The hand now presses through the hosts' own gate (`BootSession::world_holds_field_pad`, in the order
`BootSession::claim_tick` decides who owns a tick), and with the engine fix reverted the gated run parks on that
beat ([input conventions](tooling/full-game-ladder.md#input-conventions-in-both-passes)). Every other write of that
kind the hand still makes (a seat beside a prop, a hand-set facing, a teleport back, an option set without its
screen) is named and counted in `full_game_ladder/shortcuts.rs`, and a run can refuse them all and play on the pad
alone ([shortcuts](tooling/full-game-ladder.md#shortcuts)). The policy behind both is that the ladder plays what
players play, the hosts' options and CD timing included. That policy is still being brought to the hand, and
until it is, each difference (the world's default movement decode where the hosts push precise movement,
PCSX-Redux's CD timing where the hosts play a console's) is disclosed on the ladder page.

**A speedup that changes a result is a bug.** The optimiser's choices must not move a simulation that runs on integers, and a cache that misses one input hands back an old answer for a new question. Prove a speedup by comparing the output ([step 7](#step-7-keep-iteration-quick)).

**A score can fall because a fix is right.** The `0x2A` chain-exit fix drops two Tail Fire frames, which reads as a regression. The old scores rested on the error, and the state's own RAM shows it ([measurement readings](reference/re-do-not-re-walk.md#measurement-readings)). Read why a score moved before reverting or blessing it, and record the reason in the [ledger](tooling/ratchet-integrity.md#a-baseline-may-not-loosen-silently).

## Applying this to another game

Most of the method transfers, and a good part of the code does too. [Reusing for other PS1 games](tooling/reusing-for-other-ps1-games.md) sorts the crates and scripts by how far they carry and names each Legaia assumption that would trip a second title. [The retail-oracle method](tooling/retail-oracle-method.md) writes the measurement half engine-neutral, with [an adoption order](tooling/retail-oracle-method.md#where-to-start).

Before starting, three questions decide much of the shape:

- **How much of the game is data?** The more of its logic is bytecode and tables, the more a ported VM carries, and the stronger the case for reimplementing.
- **Does an emulator give you states you can read?** Without readable machine states there is no corpus, and every accuracy claim stays an impression.
- **What is the actual goal?** If it is retail behaviour on modern machines and nothing more, another method may reach it sooner.

Then start small on each axis instead of finishing one step at a time: one format with a round trip, one VM wired into a host, one state channel over a handful of states, and the evidence grades and falsified register from day one, since those cost nothing to start.

## See also

- [Engine reimplementation](subsystems/engine.md) - the port as it is: crate layering, hosts, fidelity, legal posture and how it is verified.
- [Overview](overview.md) - the project in four parts, and how the disc's layers stack.
- [The retail-oracle method](tooling/retail-oracle-method.md) - the measurement half, written for any game.
- [The verification ladder](tooling/verification-ladder.md) - every check from format docs to the full-game ladder, and what each cannot see.
- [Ratchet integrity](tooling/ratchet-integrity.md) - what keeps a committed baseline honest.
- [Reusing for other PS1 games](tooling/reusing-for-other-ps1-games.md) - which crates and scripts carry.
- [Open RE threads](reference/open-rev-eng-threads.md) - the live hunts, and [falsified readings](reference/re-do-not-re-walk.md) - the ones not worth repeating.
