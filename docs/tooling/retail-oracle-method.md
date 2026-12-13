# The retail-oracle method

A reimplementation of a console game has one judge: the original running on
its own hardware, or an emulator faithful enough to stand in for it. This page
describes how this project turns that judge into a measurement that runs on
every change, in terms that do not depend on the game, the console or the
engine. Every step names the page where this repository does it, as a worked
example; none of the method needs anything those pages are specific to.

The shape is short to state. Capture moments of the original as emulator save
states. For each one, read what the original was doing out of the state's own
memory, put the reimplementation into the same situation, and score what it
does against what the original did, channel by channel. Commit the scores as a
baseline that may only rise. Around that loop sit the practices that keep it
honest: an evidence grade on every claim, a register of disproved readings, a
coverage denominator taken from the original's data rather than from the work
done so far, and runs that replay bit for bit.

A state is one instant with the inputs it happened to hold, so four kinds of
instrument reach where the loop cannot: the original's routines run beside
their ports, films of what unfolds over time, sound scored against what was
played, and checks of the port against itself. Each has a section below.

A static recompilation inherits retail behaviour by running the original's
translated code, as far as its hardware model is faithful; a reimplementation
runs none of it at play time, so its fidelity exists only as far as it is
measured, and this loop is that measurement. The same
loop also serves a decompilation or a recomp as a regression oracle, since it
asks nothing about how the engine under test was built
([three ways to port a game](../porting-by-reimplementation.md#three-ways-to-port-a-game)).

The parts that read emulator states and disc images are reusable code;
[reusing for other PS1 games](reusing-for-other-ps1-games.md) says which crates
carry and runs them on a made-up game in its worked example.

## Capture retail states

A save state is the unit of evidence. It holds the whole machine at one
instant: main RAM, the GPU's video memory and display registers, the sound
chip's RAM and voice state, the scratchpad. Everything a channel later scores
is read out of it offline, so the emulator does not run during a measurement,
and a state taken once serves every later change.

Four rules make a state corpus trustworthy.

**Name each state by its bytes.** A state file that an emulator slot can
overwrite is not evidence; a copy named by the hash of its contents is. This
project keeps immutable copies under a fingerprint name and a manifest that
maps a human label to the fingerprint, the scene it shows, how it was made and
anything done to it
([save-state library](pcsx-redux-automation/setup.md#save-state-library-immutable-backups),
the manifest schema in `psx_ram_image::scenarios`).

**Record what was done to the machine.** A state made after a debugger poke,
or on a patched disc, is not the original's behaviour. The manifest names the
poke and the patch, and the scoring leaves such states out of the headline.
Two traps make this subtle: a state replays the memory of the disc that booted
it, so loading it onto a different image keeps the old executable resident;
and an emulator may apply a patch file sitting beside the image without saying
so ([patched-disc taint](pcsx-redux-automation.md#patched-disc-taint)). Read
the resident executable out of the state and compare it with the clean one
rather than trusting the file name.

**Capture by script, not by hand, where you can.** A closed-loop probe that
loads a state, drives the pad, waits for a condition and saves a new state
produces captures that can be re-shot when an emulator or a build changes
([the probe pattern](pcsx-redux-automation.md#the-probe-pattern)). A state a
probe derives from another inherits everything the source carried, pokes
included.

**Choose what to capture from a worklist.** A corpus grows where capturing is
easy, which is not where the reimplementation is weakest. The worklist comes
from [taking the denominator from the disc](#take-the-denominator-from-the-disc):
list everything the game's data defines (scenes, enemies, spells), mark what
the corpus already shows, and capture the rest in order of how much depends on
it ([capture coverage](capture-coverage.md)).

## Seed the engine from retail RAM

A captured state is only an oracle if the reimplementation can be put into the
same situation. Seeding is a reading of the original's memory: the scene it is
in, the player's position, the party, the story flags, the camera, the state
of the fight. The reimplementation then enters that situation through its own
code paths and ticks until it settles.

Three choices decide whether the comparison measures the engine or the
seeding.

**Enter through the engine's own load path.** Writing the original's memory
into the engine's structures field by field tests the copy, not the engine.
This project lifts the state's save block, loads it the way a memory-card load
would, enters the scene and only then places the player where the original
stood ([the seeding model](retail-compare.md#the-seeding-model)). The order is
the original's: the game copies the save over its live state before the scene
initialises, so an entry script sees the saved story.

**Seed what is history, and let the engine compute what is not.** Some values
are the result of everything that happened before the capture, which no fresh
entry can reproduce: the camera region the player last walked through, a
random-number stream several hundred draws in, a script paused mid-way. Those
are read from the state and installed. Everything else is left for the engine
to compute, because that is what the channel is there to test. Each installed
value is an admission that the engine is not being measured there, so it gets
named in the report.

**Keep an unseeded state in the report.** A state the seeding cannot reach is
a finding about the instrument. It stays in the output with its reason, so the
corpus never silently shrinks to the states that happen to work.

## Define scored channels

A channel is one observable, read from both sides and scored in `0..1`. Scores
with an explicit tolerance and falloff (exact within a few units, linear to
zero at a stated distance) let a near miss count for something and make the
number stable under small, irrelevant noise
([channels](retail-compare.md#channels)).

Two families of channel do different work.

**State channels** compare values read from memory: scene, mode, position,
camera, music track, flags, the combatants of a fight. They are cheap,
headless and precise, and a channel that fails names the subsystem to look at.
Each needs the address it is read from in the original documented with its
evidence ([retail observables](retail-compare.md#retail-observables)).

**The image channel** compares the frame the original was displaying, cropped
from video memory by its own display registers, against the engine's frame.
It is the channel a player sees, and it catches what no state channel names: a
missing effect, a wrong palette, a mesh drawn that the original culled. Two
rules make it a measurement rather than an impression. Render the engine's
side the way the console did, at its native resolution with its rasterisation
rules, so the comparison is not scored against an upscale
([the native target](../subsystems/renderer-port.md#the-native-target),
[the image channel](retail-compare.md#the-image-channel)). And keep two
scores: a forgiving one that says something is badly wrong, and a strict one
that says whether the frames are the same
([below](#make-a-match-mean-identical)). A mean pixel error is neither, since
one bright object dominates it.

A single frame cannot judge something that unfolds over hundreds of frames. A
time-axis oracle records both sides from the same starting state, pairs frames
on the game's own state machine clock instead of wall time, and scores each
pair ([cast-sequence oracle](cast-sequence-oracle.md#the-pairing-rule)). The
pairing rule is the design problem: the original shows a frame some frames
after it built it, and runs slow frames that the engine does not.

Three things make a film worth more than its picture score.

- **Film movement as well as set pieces.** The same recording under a fixed
  pad schedule, with the player, the camera and the actors logged per pass,
  measures how a walk and a camera ease unfold, which no pair of stills
  brackets ([walk film](walk-film.md)).
- **Log the original's random seed on every frame.** An arm whose look is its
  random draws plays another pattern when the engine reaches it after another
  number of draws. Seating the engine's stream on the original's at a named
  phase separates a wrong routine from a different deal
  ([the rand stream](cast-sequence-oracle.md#the-rand-stream)).
- **Commit numbers, never recordings.** A recording is the original's pixels
  and stays on the machine that made it. What a baseline can hold is a score
  that repeats to the last digit: a sound cue that plays on the same clock or
  does not ([the cue ratchet](cast-sequence-oracle.md#the-cue-ratchet)), and a
  pixel count under one pinned configuration
  ([the strict film score](cast-sequence-oracle.md#the-strict-film-score)).

A recorded input stream cannot run blind on the original for long: the two
sides reach a door a few frames apart and every later press lands somewhere
else. Replay it beat by beat instead, cutting the run at state gates (a scene
change, a dialogue page, a battle command) and waiting for the original at
each one, so a disagreement stays in the beat that caused it
([gate replay](gate-replay.md)).

Read the worst states first. A report sorted worst first, with both sides'
values and the side-by-side image, is the product; the mean is the headline.
For each bad state, decide first whether the divergence is the instrument's
(a seeding gap) or the engine's, and keep a catalogue of the divergence shapes
that recur ([divergence shapes](retail-compare.md#divergence-shapes)).

## Make a match mean identical

Early on, a forgiving image score is the useful one. It counts the small
blocks whose average colour is near the original's, so it ranks a missing
wall above a rounding difference. As the port closes in, that score saturates
and stops ranking anything: here a summon's spear was missing for two drawn
frames, those frames scored `.977` and `.988`, and the film averaged `.9997`. Keep the
forgiving score as an alarm and call only identical pixels a match.

Counting identical pixels is fair only against a predictable oracle. Five
things make it one.

1. **Show that the floor is zero.** Take the draw commands the original left
   in a state's memory, redraw them under the rules of the GPU that drew them,
   and compare with the frame on screen. If that reproduces it to the last
   pixel, there is no rasteriser noise to forgive and every difference has a
   cause ([the pixel scores](retail-compare/image.md#the-pixel-scores)).
2. **Pin one configuration, and read it back.** Native resolution, the
   console's raster rules, every enhancement off, and the rules of the emulator that
   made the recording: two faithful emulators round and dither differently.
   Record what the run really used instead of what it was asked for, and
   refuse to call any other score strict
   ([the one configuration](cast-sequence-oracle/strict-score.md#the-one-configuration)).
3. **Hold the random numbers, and also let them go.** A forced run opens every
   pass on the original's random word, so what differs is drawing and timing.
   A free run draws its own. Both are needed, because forcing hides a routine
   that takes the wrong number of draws; on the free run, the first pass that
   closes on another word names that fault
   ([the rand ledger](cast-sequence-oracle/strict-score.md#the-rand-ledger)).
4. **Prove the pair before judging it.** Two frames one pass apart look like a
   drawing fault. A matching random word, or a neighbouring frame that fits
   better, tells a clock offset from a wrong picture.
5. **Report the worst moments beside the mean.** Group neighbouring weak frames into one entry
   and rank by depth and length, so a short hole in the picture is not averaged away.

Split what is left by kind, because each kind has another owner. One colour
step off is arithmetic. The right colour a pixel away is placement. A colour
the engine does not draw there is an effect, a camera or a missing draw.

Identical is the definition and the direction, not a pass mark. A camera a
pixel off fails most of a frame a player would call the same, so gate on the
count not falling, and on a frame that reaches identical staying there. A
state can also lack what a frame depended on, such as random numbers spent before
it was saved. Such a frame gets a recorded reason, not a looser score. And
this judges the faithful mode alone: a picture meant to look better than the
original has nothing to be identical to.

## Score sound against what was played

Sound needs its own channels, because a picture can be right while the wrong
track plays. Measure it at increasing strictness, and know what each level
cannot disagree about.

- **The sound driver's state.** Read the driver's own records out of each
  captured state (the track, its play flag, volume, tempo, the cue voices) and
  ask whether the seeded engine is playing the same thing
  ([the audio state sweep](../subsystems/audio/state-sweep.md)). It
  runs over the whole corpus and sees no waveform.
- **Registers and notes.** Compare what the sound chip's voices are
  programmed with, and count the notes a score keys
  ([audio-trace oracle](../subsystems/audio/trace-oracle.md)).
  The original's sequencer can also be run in the routine interpreter beside
  the port's, voice by voice
  ([the keying differential](../subsystems/audio/differentials.md#the-keying-differential)).
- **The recorded output.** Record the emulator's audio while it plays on from
  a state, and compare waveforms with the engine's mix of the same bars
  ([real retail PCM](../subsystems/audio/pcm.md)).

The last level exists because of a trap in the others: a "retail" waveform
rendered by the engine's own mixer from a snapshot has no way to disagree with
that mixer. An oracle is only as independent as its retail side.

## Ratchet the baseline with a loosening ledger

Commit the per-state, per-channel scores as a baseline. A check run fails when
any score falls below its baselined value, when a channel that was measured is
no longer measured, or when a state that seeded stops seeding. A rise is
folded in by an explicit, reviewed bless
([the ratchet](retail-compare.md#the-ratchet)). The baseline holds scores and
classes only, never pixels or memory, so it carries none of the original's
data.

Two things defeat a ratchet without tripping it.

**The baseline is edited.** A ratchet compares the measurement with a text
file, and the text file can be changed in the same commit. A second gate reads
every baseline at the base revision and in the working tree, and fails on any
value that moved the wrong way unless a ledger records that exact step with a
reason. Ledger entries match one transition and are never removed, so the
ledger is the history of what the ratchets gave back
([a baseline may not loosen silently](ratchet-integrity.md#a-baseline-may-not-loosen-silently)).

**The measurement never runs.** Oracles need data a continuous-integration
runner does not have, so they skip when it is missing, and a skip reports as
a pass. Count skips by reason on the machine that has the data, and fail a run
in which a test skipped for want of an input that machine is supposed to hold
([a skipped test is not a passed test](ratchet-integrity.md#a-skipped-test-is-not-a-passed-test)).

A third thing defeats a test rather than a ratchet: **the test cannot fail, or
fails for the wrong side.** Show that a passing test catches the defect it
guards by reverting the fix and watching it fail
([checked both ways](soak-harness.md#reproducing-and-triaging-a-finding)). An
invariant (an unchanged total, a sorted list, the same result twice) passes
vacuously when its subject never ran, so give it a precondition that fails when
the subject is skipped, or a positive effect to assert
([a canonical rung that did not reach its code](reach-triage.md#rows-a-refresh-added-and-nobody-has-bucketed-yet)). And
when a fix turns a test red, read the test against the original's instructions
before changing the code back: a test written beside a port encodes the port's
reading, and it may be asserting the defect rather than the original
([one routine, end to end](../porting-by-reimplementation.md#one-routine-end-to-end)).

Two smaller rules follow from the same idea. **No instrument blesses
itself**: a driver's `--propose` writes a candidate baseline to another path,
and the committed file changes only in a reviewed edit. And **a merge can undo
a fix with every test green**, since nothing pins a fix to the commit that
made it; a scan that blames each removed line against the branch's own earlier
commits lists what to read
([the full gate](build-and-test-speed.md#the-full-gate)).

## Run the original's routines beside their ports

A save state answers for the inputs it happened to hold. A rule the original
computes - a damage roll, a status tick, a sort, a camera matrix - also has
inputs no capture reached, and a reimplementation can be wrong only there.
Close that gap by running the original's routine itself.

Load the executable and the overlay the routine lives in off the user's disc
into a user-mode interpreter of the console's CPU (and its coprocessors, where
the routine uses them), seed memory with generated inputs in the shapes the
game reaches, call the routine, and compare every byte of the regions it wrote
with what the reimplementation's kernel produces from the same inputs. Hook the
random-number call so both sides draw one stream. Assert that the run reached
the arms it claims to test, so a seed change cannot leave a test passing on
nothing ([retail kernel differential](retail-kernel-differential.md)).

Three rules make it a gate rather than a test suite:

- **Each test declares the routines it runs, and the run proves it.** The
  interpreter logs every entry it executes with the bytes found there; a test
  fails unless each routine it names was entered and its bytes are the named
  image's. A declaration that names the wrong address, or the right address in
  the wrong overlay, fails the test that carries it
  ([declaring what a test runs](retail-kernel-differential.md#declaring-what-a-test-runs)).
- **Coverage is counted from the declarations, so it needs no disc.** The
  share of the reimplementation's tagged routines that some differential runs
  is computed from the test sources, and ratcheted like any other score.
- **Write the interpreter's coprocessors from the hardware documentation, not
  from the reimplementation.** A model copied from the code under test shares
  its defects, and a defect on both sides cancels in the comparison.

The differential is also the strongest provenance evidence this method has: a
tag claiming a routine is checked by running that routine
([a differential is evidence](port-provenance.md#a-differential-is-evidence)).
[One routine, end to end](../porting-by-reimplementation.md#one-routine-end-to-end)
walks a small one, the bearing `FUN_80019B28`, from its instructions to its
Rust and its test, with the defect the test found.
What it cannot see is when and with what the engine calls the kernel, which is
what the shadow walks below, the state corpus and the films measure. Where it
sits among the other checks is [the verification ladder](verification-ladder.md).

**Count the arms, not only the routines.** Once nearly every ported routine has
a differential, the share of routines entered stops moving, and it never said
how much of each routine ran. Enumerate each entered routine's conditional
branches from its entry, note which way each one goes while the tests run, and
report direction coverage. Then send every direction that is one-way or never
reached to one of two places: a test that drives the original down it and
compares the arm's output with the port, or a scope entry that takes it out of
the count with a verdict (no port implements it by decision, no game state
reaches it, or the interpreter cannot run it) and a reason read from the
instructions. A scope entry is a claim about the game and must never hide an
arm that could be tested; when a driver for its arm appears, the entry goes
([branch coverage](retail-kernel-differential.md#branch-coverage)).

The figure has blind spots worth stating. An arm counts once the original takes
it, whether or not the test compares what the arm wrote. The enumeration stops
at calls, so a routine's figure says nothing of its callees. And an arm whose
effect the reimplementation carries outside the ported kernel, in host code,
reads as covered on the original's side whatever the host does with it.

**Run a whole module beside the engine across a walk.** Between a routine on
generated inputs and a save state at one instant sits a third shape. Load a
whole module of the original into the interpreter and run it from the start of
a sequence (a spell, a summon) to its end, while the reimplementation's own
state, seated off the same records, runs the engine's code for it on the
original's phase. After every pass, compare what both sides wrote: each seat's
colour, status and health, animation rates, the row it hid or showed, what a
poll answered
([the summon band shadow](retail-kernel-differential/cast-walks.md#the-summon-band-shadow),
[the tick-body walk](retail-kernel-differential/frame-steps.md#the-tick-body-walk)).

A shadow finds what per-routine coverage cannot, because its defects are in
composition: the order in which the engine calls its kernels, and the state it
carries from one pass to the next. An arm that misses one step leaves every
later arm a pass late; a tint on a later pass relights a seat an earlier pass
hid; a held poll runs a second countdown. Every kernel involved can match its
own differential. Name in the test whatever the walk stubs or does not stage,
so the comparison claims no more than it runs.

**Expect the yield to move.** Arm tests find defects quickly while most ported
directions are undriven. Once most of them are driven, new
arm tests mostly end as scope entries, while shadows and captures keep finding
defects, since what is left lies in composition and timing rather than in any
one routine. A falling defect rate on one instrument is a signal to move to the
next, not evidence that the port is right.

## Grade every claim by its evidence

Every answered question about the original carries a grade naming what its
evidence rests on, and the grade is the weakest load-bearing piece:

- **disassembly**: instructions at stated addresses, branch and store
  sequences;
- **capture**: a save state, a probe log, a measured oracle;
- **decompiled-C**: a decompiler's rendering, a function signature it
  inferred, a label someone typed into the database;
- **inference**: reasoning from surrounding facts or from absence.

The third grade is not a verdict of wrong; it marks a claim nobody has checked
against the instructions, which makes it a re-audit worklist. It deserves its
own bucket because decompilers fail in specific, repeatable ways: arguments
left in registers vanish from a call, stores are reordered or dropped, labels
inside a large function print as calls, and a module imported at the wrong
base prints every address shifted by a constant while reading plausibly. This
project's catalogue of the ways it has been misled is
[decompiler artifacts](ghidra.md#decompiler-artifacts-that-have-produced-false-claims);
the grades and their definitions are
[the evidence column](../reference/re-settled-threads.md#the-evidence-column).

Port from the instructions, and treat the decompiler's output as a pointer to
where to read. A "no writers found" claim deserves the same bar as a positive
one: a search for one encoding of an address misses the others, and a search
over decompiled files misses every function that was never decompiled
([address reference scan](address-reference-scan.md)).

## Keep a falsified-hypotheses register

Every format without documentation invites the same wrong readings, and each
newcomer finds them plausible for the same reasons. Keep the disproved ones,
with three parts each: the tempting reading and why it tempts, the decisive
instruction, capture or count that disproves it, and what is true instead.
Entries are terminal; new evidence that reopens one moves it back to the open
questions rather than editing the verdict, so the trail stays
([do not re-walk](../reference/re-do-not-re-walk.md)).

The register pays off most on the readings that cost the most to disprove: a
data block that looks like geometry, an opcode whose name came from its least
typical caller, a global named after the most interesting of its readers
rather than the primary one.

## Take the denominator from the disc

Progress counted over the work already done always looks good: the share of
the functions someone documented that are also ported says nothing about the
functions nobody has opened. Count instead against what the original contains.

- **Code**: for each executable image (the main executable and every overlay),
  the bytes covered by analysed functions, with the uncovered runs listed
  largest first and classified by shape (data, padding, code nobody has cut
  into functions) ([disc coverage](disc-coverage.md)).
- **Data**: for each archive entry, the bytes some parser actually consumes,
  and the shape of the rest, so a format nobody has walked shows up as a large
  residue ([byte accounting](byte-accounting.md)).
- **Captures**: for each scene, enemy, spell and formation the data defines,
  whether some corpus state shows it ([capture coverage](capture-coverage.md)).

The same discipline applies to negative results. "Nothing calls this" from a
search over decompiled functions only covers the functions that were
decompiled; a search over the raw bytes of every image, in every encoding an
address can take, is what turns "no caller found" into "no reference exists".

## Make runs replayable

An oracle failure is only actionable if it can be reproduced. Make the engine
deterministic under a recorded input stream: a small text file of pad
transitions per frame, plus the seed, replays to a bit-identical trace of
engine state. A test that runs a stream twice and compares the traces, and
two companions showing that a different stream and a different seed each
change the trace, keep determinism from regressing without any data from the
original ([determinism replay](determinism-replay.md#determinism-gate)).

With that in place, every bug report becomes a replay file, every soak-test
finding reduces to the inputs that matter, and a fixed finding stays as a
regression ([soak harness](soak-harness.md)). A replay that starts from a
captured state ties the engine's trace back to the original's, which is what
the time-axis oracles stand on.

## Check the port against itself

Some gaps have no retail side at all, and the port is its own reference. These
checks say nothing about fidelity, and they catch what the retail oracles
cannot.

- **Two hosts, one engine.** When the same engine runs in a native window and
  in a browser page, run one input script on both, pair them by world frame,
  and compare the picture and a digest of the state. Static gates on the
  source catch a feature wired into one host; only the paired run sees what
  the page actually drew ([host drift](host-drift.md#the-host-pair-run)).
- **One build against the last.** A change meant to move speed alone is
  proved by stepping the same run on both builds and comparing every frame's
  hash ([frame hash](frame-hash.md)). Hashes differ between graphics drivers,
  so both sides come from one machine and none is committed.
- **Count costs, do not time them.** A frame-time gate on a shared machine
  flakes. Draws, allocations and bundle bytes on a tick-locked run do not, so
  those are what a baseline holds
  ([cost ratchet](frame-bench.md#cost-ratchet)); times stay a before-and-after
  report ([frame bench](frame-bench.md)).
- **Random play.** Seeded random input over every scene, with detectors for a
  panic, a softlock, a stalled script and an endless battle, finds the states
  no scripted run reaches ([soak harness](soak-harness.md)).
- **The harness against the hosts.** A scripted playthrough proves the game
  can be finished only on the input path a player has. A harness that writes
  world state directly, or hands the engine a pad the hosts would have gated,
  reaches states no player reaches, and a softlock that shows only on a host
  hides from it: here, a card left up over a scripted beat made the hosts feed
  the field an empty pad while the harness, writing its pad into the world,
  walked on. Send the harness's input through the hosts' own gate, name and
  count every write it still makes past the pad, and keep a mode that refuses
  them all ([shortcuts](full-game-ladder.md#shortcuts)). The policy is that
  the harness plays what players play, options and device timing included.

## Where to start

The pieces have an order, because each makes the next one cheaper:

1. A state reader for your emulator, and a manifest that names states by
   their bytes. Nothing else works without it.
2. One state channel (scene and position) over a handful of states, with the
   report sorted worst first. Its first findings are usually seeding gaps.
3. The ratchet, its loosening ledger and the skip tally, before the corpus is
   large enough for a silent regression to hide in.
4. The image channel at native resolution, with the forgiving score first.
   Add the identical-pixel count when that score stops ranking states, and
   the pinned configuration with it.
5. The routine differential, once the reimplementation has rules worth
   holding to the original's bytes, with its declarations and coverage
   ratchet from the first test. Branch coverage and its scope entries once
   most routines have a differential; module shadows once the engine composes
   kernels into sequences that run over many passes.
6. The evidence grades and the falsified register, which cost nothing to
   start and only grow in value.
7. The disc-derived denominators, once there is enough work for a count over
   done work to start flattering.
8. Determinism replay, as soon as the engine has input.
9. The sound driver's state as a channel, then recorded output, once music
   plays.
10. Films, once stills agree and the play-through still looks wrong: the
    pairing rule first, then the random-stream seat, the cue ratchet and the
    strict score with its worst moments.
11. The self-checks (paired hosts, frame hashes, counted costs) as each
    becomes possible: a second host, a performance round.

## See also

- [Retail comparison corpus](retail-compare.md) - this project's corpus
  oracle, end to end.
- [Cast-sequence oracle](cast-sequence-oracle.md) - the time-axis sibling.
- [Retail kernel differential](retail-kernel-differential.md) - the
  original's routines run beside their ports.
- [The verification ladder](verification-ladder.md) - every check in one
  stack, with what each cannot see.
- [Ratchet integrity](ratchet-integrity.md) - the loosening ledger and the
  skip tally.
- [The coverage map](../porting-by-reimplementation.md#what-is-tested-and-the-gap-each-test-closes) -
  every instrument this project runs, by the gap it closes.
- [Reusing for other PS1 games](reusing-for-other-ps1-games.md) - the crates
  that read emulator states and disc images, and a worked example on a game
  built in code.
