# The verification ladder

The port is a new engine and contains none of the original's code, so its
behaviour has to be checked against the original game
([why](retail-oracle-method.md#how-the-checks-work)).
This page lists the checks. Six of them form a sequence, from reading the disc's
data correctly (level 1) to finishing the whole game (level 6). Each level
assumes that the ones below it are sound, and each has limits that another level
covers. *Retail* on this page means the original game as it was sold.

| Level | Question | Compared with | Check |
|---|---|---|---|
| 1. Format docs | Is the data read correctly? | The disc's bytes, traced to the routine that reads them | `disc-coverage.py`, `byte-account-coverage.py` |
| 2. Port provenance | Does a `// PORT:` address name the routine that the Rust code implements? | The bytes of the executable and overlays at that address | `check-port-provenance.py --check` |
| 3. Retail kernel differential | Does the Rust code compute the same result as the original routine? | The routine itself, run from the disc in an R3000 interpreter | `differential-coverage.py --check` |
| 4. Retail-compare stills | Does the engine match at one moment? | A save state's RAM and VRAM | `retail-compare-baseline.json` ratchet; `pixel-reasons.py` for the remaining differences |
| 5. Films | Does it match over a stretch of time? | An emulator recording, one row per vsync | `film-cues.py`, `film-strict.py`, `walk-film-rand.py`, `battle-end-films.py`, `field-sound-films.py`, `minigame-sound-films.py`, `cutscene-films.py`; block scores are reported against `film-image-table.tsv` |
| 6. Full-game ladder | Can the game be played from New Game to the credits on pad input? | Retail saves at each story milestone | `full_game_baseline.toml` ratchet |

A *ratchet* is a check that compares a measurement with a baseline committed in
the repository and fails when the measurement gets worse.

[The porting method](../porting-by-reimplementation.md) shows where these checks sit in
the work as a whole.

## Contents

- [What the headline numbers show](#what-the-headline-numbers-show)
- [Level 1: format docs](#rung-1-format-docs)
- [Level 2: port provenance](#rung-2-port-provenance)
- [Level 3: the retail kernel
  differential](#rung-3-the-retail-kernel-differential)
- [Level 4: retail-compare stills](#rung-4-retail-compare-stills)
- [Level 5: films](#rung-5-films)
- [Level 6: the full-game ladder](#rung-6-the-full-game-ladder)
- [Other checks](#other-checks)
- [Why level 3 matters](#why-level-3-matters)
- [What a passing check means](#what-a-passing-check-means)

## What the headline numbers show

The site's home page counts the recordings that match retail, in six
groups: playing to the end, pictures, movement, sound, behaviour and speed. Each
count states what was compared and what it leaves out, and
[score distribution](score-distribution.md) lists the recordings that do not match.

The table below covers the project's totals. Each checks one property over a
defined set. None of them, alone or together, establishes that the port behaves
as retail does. The site's copy of the table has the current figures, generated
from the same baselines.

| Figure | What it shows | What it does not show |
|---|---|---|
| Story milestones reached in one run | An automated player (the test code that presses the buttons) plays one New Game to the credits on pad input, over a set of random-number seeds | Accuracy, optional content or free play; every run is held to zero [shortcuts](full-game-ladder/shortcuts.md) (no direct placing or turning of the player), but a run may reload its own save after a lost fight |
| Share of pixels identical to retail's | The mean over the still frames, each drawn from a retail save state with values the save cannot replay copied from the capture ([copied values](retail-compare/seeding-timing.md#list-of-seats)) | Free play, or anything over time; it measures the renderer and game state at the captured instant |
| Executable code traced | Every code byte of the main executable sits in a dumped function | That each function is understood or correctly ported |
| Disc bytes classified | Every byte of the archive's content belongs to a documented format | That every field is decoded; it is format recognition |
| Functions accounted for | Every function in a game image is ported, covered natively, or has no behaviour to carry | That a port computes what retail does, or is called when retail calls it |
| Differential coverage | Every `// PORT:` address is run beside its Rust function by at least one test | That every branch is exercised or compared ([branch coverage](retail-kernel-differential.md#branch-coverage)), or that the call happens at the right moment |

<a id="rung-1-format-docs"></a>

## Level 1: format docs

Every format the engine reads has a page that describes it byte by byte ([format
overview](../formats/overview.md)). The layout is traced to the routine that
reads it and has a confidence level (Confirmed, Inferred or Unknown). Each
format has one parser, shared by the extraction tools and the patcher.

Coverage is counted against the whole disc:

- [Disc coverage](disc-coverage.md) counts the code bytes inside dumped
  functions, and the archive entries with a known format.
- [Byte accounting](byte-accounting.md) counts the bytes that a parser reads.
- The patcher's disc-gated tests decode a patched copy of the disc again, which
  checks each writer against its reader.

**Limits.** This level does not check what the code does with the data. A table
that is parsed correctly can still be indexed, clamped or summed differently.

<a id="rung-2-port-provenance"></a>

## Level 2: port provenance

A *port* is a Rust function tagged `// PORT: FUN_<addr>`, where the address is
the original routine's. The [port catalog](port-catalog.md) uses the tags to
list what is ported and what the engine can reach. [Port
provenance](port-provenance.md) checks that the address is the routine the code
implements. It ranks suspicious pairs by signs in the disassembly, the docs and
the disc images:

- a routine that shares no data address, callee or call edge with the rest of
  its module
- a routine that two unrelated pages each describe as their own
- a tag that cites evidence which is not in its routine's dump
- a tag on an address where, according to another page, no routine starts

`check-port-provenance.py --check` fails a commit that adds a finding without a
waiver. Each waiver says what the bytes showed.

**Limits.** This level does not check the arithmetic. A tag can name the right
routine while the Rust code computes something else.

<a id="rung-3-the-retail-kernel-differential"></a>

## Level 3: the retail kernel differential

[The retail kernel differential](retail-kernel-differential.md) runs the
original routine beside the Rust function that ports it and compares what they
wrote. A *kernel* is a Rust function with one of the game's rules and no
dependence on the engine's state, so a test can call it directly. The original
routine runs from the user's disc in `crates/retail-exec`, a user-mode R3000
interpreter with a GTE (the PlayStation's 3D coprocessor) written from the
hardware documentation. Both sides take the same generated inputs, including
limits and empty cases, and the same scripted `rand()` values. The test compares
the whole memory regions that they write, and not selected fields.

Each test starts with a `differential!` declaration, `differential!(scus(VA))`
or `differential!(prot(ENTRY, VA))`, that names the routines it runs. The
interpreter records every entry it executes with the bytes there. The test fails
unless each declared routine was entered and its bytes are the named image's, so
a wrong address or a wrong overlay fails.

`differential-coverage.py --check` reads the declarations without a disc. It
fails a test that has none, and the counts of covered addresses, routines and
declared tests may only rise. The share of `// PORT:` addresses that a
differential runs is in the research line of the site's home page
(`update-progress-metrics.py` updates it).

Two more measurements show how much of a routine the tests use. Both count
*arms*; an arm is one direction of one conditional branch.

- [Branch coverage](retail-kernel-differential.md#branch-coverage) reports how
  many arms the tests take. Every arm left out has a scope row with the reason.
- [Checked arms](retail-kernel-differential.md#checked-arms) reports whether a
  test compares the result of an arm. It reverses one branch on the retail side
  and looks for a test that fails. It is a measurement and does not fail a
  commit.

The shadow walks go further ([the summon band
shadow](retail-kernel-differential/cast-walks.md#the-summon-band-shadow), [the
tick-body walk](retail-kernel-differential/frame-steps.md#the-tick-body-walk)).
They run a whole cast module beside the engine's own `World` and compare every
pass, so they also check the order of the engine's calls inside that module.

**Limits.** Except inside the modules of the shadow walks, this level does not
check when the engine calls the function or with what. A routine that matches
here can still run a frame late, get the wrong record or never be called. A
routine that no test runs is not checked at all;
`port-catalog.py --no-differential --live` lists the ones in use.

<a id="rung-4-retail-compare-stills"></a>

## Level 4: retail-compare stills

The [retail comparison corpus](retail-compare.md) is a library of save states
from the original game. For each one, the engine is put in the same situation
through its own loading code. The check scores the frame the engine draws and
the values that the state's RAM holds: scene, camera, player, placements, music,
flags, party and enemies. Scores are kept per state and per channel. They may
only rise, and a fall needs an entry in the [loosening
ledger](ratchet-integrity.md#a-baseline-may-not-loosen-silently).

The frame is drawn the way the original's GPU draws it: PSX mode on the native
`320 x 240` target, under the console's raster rules, or PCSX-Redux's for a
state made in that emulator. It is compared with the part of VRAM that retail
displayed ([the image channel](retail-compare.md#the-image-channel)). It gets
two scores:

| Score | Counts | Use |
|---|---|---|
| `image` | `8 x 8` blocks whose mean colour is within a tolerance of retail's | Shows when something is visibly wrong. At `1.000` the picture can still differ in single pixels |
| `exact` | [Identical pixels](retail-compare/image.md#the-pixel-scores) | Only a frame at `1.000` is a match. A frame may not fall by more than a small cross-GPU margin, and an identical frame may not lose a pixel |

[The register of pixel reasons](pixel-reasons.md) explains the pixels that
differ, for these stills and for the strict films of level 5. A cause is
credited with the pixels that become retail's when it is corrected, or that its
mask covers. `pixel-reasons.py --check` fails when a claim no longer fits its
pixels, or when a set's explained share falls while its unexplained pixels rise.

[Capture coverage](capture-coverage.md) compares the library with the disc's
contents, to show which situations have no state yet.

**Limits.** A save state is one moment. This level does not check the order,
length or timing of a spell, or the path a character walks between two states.

<a id="rung-5-films"></a>

## Level 5: films

A film records the same stretch of play in an emulator and in the port, and
pairs the two frame by frame. Recordings contain the original's pixels and are
never committed. There are three kinds:

- The [cast-sequence oracle](cast-sequence-oracle.md) records one spell, summon
  or monster attack. It pairs frames on the game's own clock: the action state,
  then the phase of the cast module.
- The [walk film](walk-film.md) records a walk in the field under fixed button
  presses.
- The [minigame film](minigame-film.md) records the dance, the Muscle Dome hub,
  the fishing pond or the Baka Fighter cabinet, paired on that game's own
  frames.

### The image score

A film's image score changes a little with every engine change, so it is
reported and does not fail a commit. `film-images.py --report` compares a new
run with a committed table ([the image
table](cast-sequence-oracle.md#the-image-table)).

### Values with a baseline

These values are exact, so each has a baseline:

| What | Check | Compares |
|---|---|---|
| Identical pixels | `film-strict.py --gate` ([strict score](cast-sequence-oracle.md#the-strict-film-score)) | Films the Seru, enemy, arts, strike and item sets on retail's random values; compares identical pixels, identical frames and worst moments with `scripts/ci/film-strict-baseline.json` |
| Sound cues | `film-cues.py --check` ([cue ratchet](cast-sequence-oracle.md#the-cue-ratchet)) | The cues of the committed film sets, on the same clock, with `scripts/ci/film-cue-baseline.json`. The full gate films a fixed set on every run |
| Random draws | `walk-film-rand.py --check` ([rand ratchet](walk-film.md#the-rand-ratchet)) | How far each field state's idle film agrees with retail's `rand()` draws |
| End of battle | `battle-end-films.py --gate` ([battle-end ratchet](cast-sequence-oracle/battle-end.md#the-battle-end-ratchet)) | Cues; and for each battle-end state whether it is reached, its length and its `rand()` value, with `scripts/ci/battle-end-baseline.json`. The image mean has a small tolerance |
| Field sound | `field-sound-films.py --check` ([field sound ratchet](walk-film.md#the-field-sound-ratchet)) | Paired cue and music edges, their widest offset, and edges only the engine makes, with `scripts/ci/field-sound-baseline.json` |
| Door sound | `field-sound-films.py --set film-sets/door-sound.txt --check` ([field sound ratchet](walk-film.md#the-field-sound-ratchet)) | The same groups over doors, kingdom maps and a fight run from, with `scripts/ci/door-sound-baseline.json` |
| Cutscene sound | `field-sound-films.py --set film-sets/cutscene-sound.txt --play-cost --check` ([field sound ratchet](walk-film.md#the-field-sound-ratchet)) | The same groups over the cutscene films' recordings, at the frame lengths the port plays at, with `scripts/ci/cutscene-sound-baseline.json` |
| Played sound | `played-sound-films.py --check` ([played sound](../subsystems/audio/pcm.md#played-sound)) | The level of the whole mix over doors, walks, fights, minigames and single battle actions against mednafen recordings, and stretches where only one side makes a sound, with `scripts/ci/played-sound-baseline.json`; the battle actions (`--set film-sets/played-battle.txt`) with `scripts/ci/played-battle-baseline.json` |
| Pictures in motion | `motion-films.py --check` ([picture films](walk-film.md#picture-films)) | Every displayed frame of a walk, a menu or a minigame against the port's frame of the same pass, with `scripts/ci/motion-films-baseline.json`; doors, rides and warps (`--set film-sets/entrances.txt`) with `scripts/ci/entrance-films-baseline.json`; levers, lifts, hops and walked events (`--set film-sets/field-situations.txt`) with `scripts/ci/field-situations-baseline.json`; the title and its demo (`--set film-sets/title.txt`) with `scripts/ci/title-films-baseline.json` |
| Minigame sound | `minigame-sound-films.py --check` ([the sound set](minigame-film.md#the-sound-set)) | Paired cue stores, direct voices and announcer clips of each minigame, their spread, and calls only the engine makes, with `scripts/ci/minigame-sound-baseline.json` |
| NPC talks | `npc-talks.py --check` ([NPC talks](walk-film.md#npc-talks)) | The turns, animations and final pose of the talker, the player and the bystanders, and the vsyncs a talk opens and closes on. The baseline is `scripts/ci/npc-talks-baseline.json`; until one is accepted, `--check` skips |
| NPC casts | `npc-casts.py --check` ([NPC casts](npc-casts.md)) | Where every placement of a scene stands, its heading, animation, tint and flags, over the library's field states and over scenes entered on another state's story. The baseline is `scripts/ci/npc-casts-baseline.json` |
| People over time | `npc-idle.py --check` ([people over time](walk-film.md#people-over-time)) | The position, heading and animation of every placement on every vsync of a town left alone for 45 seconds. The baseline is `scripts/ci/npc-idle-baseline.json`; until one is accepted, `--check` skips |
| NPC blocks | `npc-blocks.py --check` ([walkers](walk-film.md#walkers-with-the-player-in-their-way)) | The path of every walking placement, and of the player, when he stands in a walker's way and pushes into it. The baseline is `scripts/ci/npc-blocks-baseline.json` |
| Cutscenes | `cutscene-films.py --check` ([cutscene films](walk-film.md#cutscene-films)) | The stops of the record's program counter, its lag on the last and the widest op, and the vsyncs the camera is off, with `scripts/ci/cutscene-baseline.json`; the long story scenes (`--set film-sets/cutscene-story.txt`) with `scripts/ci/cutscene-story-baseline.json` |

In the sound, picture, talk and cutscene sets, every film has to run. A film that does not record, or
that never reaches the scene or state in its baseline, fails.

### Finding the cause of a low score

A film can score low for three reasons: the engine's frames took a different
number of vsyncs, it drew different random numbers, or a routine is ported
wrong. To tell them apart, a film can be run in up to three configurations ([the
probe's options](cast-sequence-oracle.md#running-it), [an example on the Seru
set](cast-sequence-oracle/seru-set.md#the-seru-set-on-three-seats)). Each one
takes one more thing from the recording:

| Configuration | Taken from the recording | A low score can mean |
|---|---|---|
| Plain, as a player runs the game | Nothing. The engine's frame-cost model sets how many vsyncs each frame takes | Timing, random numbers or a routine |
| `--retail-steps` | The length of each frame | Random numbers or a routine |
| `--retail-steps --rand-track` | The length of each frame, and the `rand()` value on each pass | A routine |

The last two are only for testing, and nothing in the game uses them. A film
logs retail's `rand()` value on every vsync, and can also set the engine's to it
at a named phase ([the rand stream](cast-sequence-oracle.md#the-rand-stream)).
Most of the [open battle
questions](../reference/open-rev-eng-threads.md#battle--rendering) are films
that match with `--retail-steps` and score low without it, which points to the
frame-cost model and not to a spell.

### Timing reports

Two tables report timing. They do not fail a commit.

- `film-step-agreement.py` shows, for each part of a cast, how many frames ran
  with retail's frame length ([the step agreement
  table](cast-sequence-oracle.md#the-step-agreement-table)).
- A walk film run with `LEGAIA_RC_WALK_COST=1` records retail's frame time
  beside the counts and price of the engine's [field frame-cost
  model](../subsystems/engine/field-frame-cost.md#the-field-frame-cost-model).
  The model is fitted and tested on these numbers.

**Limits.** A film does not check anything outside the recorded stretch, or
differences smaller than those between two retail recordings of the same cast.

<a id="rung-6-the-full-game-ladder"></a>

## Level 6: the full-game ladder

The [full-game ladder](full-game-ladder.md) plays from New Game to the credits
with pad input and no human. It runs segment by segment, from a retail save at
each story milestone, and also as one continuous run. Its results are ratcheted,
and it is repeated with other random seeds.

**Limits.** This level shows that the game can be finished. It does not compare
anything with retail.

<a id="beside-the-ladder"></a>

## Other checks

These checks answer separate questions and do not depend on the six levels.

| Question | Check | Compared with | Does not cover |
|---|---|---|---|
| Is the engine playing the same sound? | [Audio state sweep](../subsystems/audio/state-sweep.md), [retail audio output](../subsystems/audio/pcm.md) | libsnd's records in a state's RAM; the emulator's recorded output | States with no recording |
| Does a run stay with retail between two states? | [Gate replay](gate-replay.md), [recomp differential](recomp-differential.md) | The engine's button presses played on retail; a recompilation's trace | Reports only |
| How long does a run stay with retail with nothing realigned? | [Free-running comparison](free-run.md) | The engine's button presses played on a cold-booted retail from New Game or a card load | Pictures; anything after the first long drift |
| Does the browser page draw what the window draws? | [Host drift](host-drift.md) checks, the [host pair run](host-drift.md#the-host-pair-run) | The other host, on the same pad script | Retail |
| Does a phone draw what the desktop draws? | [`phone.py compare`](android.md#driving-a-phone-from-the-development-machine) | The desktop game after the same commands, in the same scene with the same random numbers | Retail; audio delay, vibration, touch feel |
| Does the page draw a filmed cast as the window does? | [`film-strict.py --page`](cast-sequence-oracle/page-film.md) | The window's frame of the same game | The page's own tick |
| Does anything from the last scene, fight or minigame stay behind? | `scene_state_leaks_disc` in `engine-session` (disc-gated, about ten seconds) | A second copy of the game on the same clock and random values that did not have the leftover state | Drawing; state held outside `World`; scenes it does not visit |
| Does the same input give the same run? | [Determinism replay](determinism-replay.md#determinism-gate), [frame hash](frame-hash.md) | The same run, twice | Whether the run is right |
| Does a character lose a line, or say one that retail does not? | [Talker sweep](../subsystems/script-vm/dialogue.md#the-interaction-cursor-one-record-two-consecutive-scripts) (`field_talker_sweep_disc`) | Each silent record's own bytes, in every scene from every tile the player can stand on | Talks that depend on anything but position and story flags |
| Does a script op act on the actor it names, whichever runner steps it? | [Routing census](../subsystems/script-vm/scheduling.md#which-context-an-op-runs-on) (`field_route_census_disc`) | The dispatcher's `s5` swap, op family by runner | Ops behind talks and touches that the sweep does not reach |
| Which retail routines run in play, and does the differential use them as play does? | [Execution census](execution-census.md) | Every retail state resumed in the interpreter: entries, hits, branch directions | Code behind a CD read; leaf routines reached by jumps |
| Does anything panic, stall or loop? | [Soak harness](soak-harness.md) | Its own detectors | Differences from retail |
| Did a frame get more expensive? | [Cost ratchet](frame-bench.md#cost-ratchet) | Committed counts of draws, allocations and bundle bytes | Time |
| Did a baseline loosen, or a check not run? | [Ratchet integrity](ratchet-integrity.md) | Baselines at the base revision; skipped tests counted | A value that was wrong when it was accepted |

The full list, sorted by what each check covers, is [the table of
checks](porting-by-reimplementation-checks.md).

<a id="why-the-differential-is-the-hinge"></a>

## Why level 3 matters

Levels 1 and 2 establish what the bytes are and which routine a Rust function
implements. Levels 4 to 6 look at behaviour as a player sees it, in the
situations that were recorded. The differential is the first level that runs the
original's own code, and the only one that can test inputs that appear in no
recording. It also confirms level 2: the provenance checker reports an address
as verified when a differential has run it ([evidence from a differential](port-provenance.md#a-differential-is-evidence)).

It has found errors that the other checks missed. These ports matched their
dumps when read, had the right tag and passed their own unit tests, and still
computed something else ([what it has
found](retail-kernel-differential.md#what-it-has-found)):

- a level-up routine that made none of retail's `rand()` calls
- an arctan table that rounded where retail truncates
- a stat aggregator that was missing its grant scan
- a status tick that read the tracker where retail reads the word

<a id="what-a-gate-does-and-does-not-mean"></a>

## What a passing check means

Each check fails on its own, and its baseline may only improve ([ratchet
integrity](ratchet-integrity.md)). A passing check shows only what that check
measures. Two cases can look like a pass and are not:

- A disc-gated test that skips because the disc is missing has checked nothing.
- A comparison whose retail side comes from the engine's own model cannot
  disagree with it.

[Checking a port against the original](retail-oracle-method.md) describes the
method for use in another project. [The porting
method](../porting-by-reimplementation.md) has the seven porting steps
that these checks belong to.
