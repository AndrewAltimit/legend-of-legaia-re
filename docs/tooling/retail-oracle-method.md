# Checking a port against the original

A new engine for an old game contains none of the original's code, so nothing
guarantees that it behaves like the original. It has to be compared with the
original game, running on its own hardware or in an accurate emulator. This page
describes how to do that automatically, on every change. The method does not
depend on the game, the console or the engine, and it also works as a regression
check for a decompilation or a static recompilation.

*Retail* means the original game as it was sold. An
[*oracle*](https://andrewaltimit.github.io/legend-of-legaia-re/reference/glossary.html#t-oracle)
is a check that compares the port with something retail produced. The links lead
to the pages where this project applies each part. [Measuring against
retail](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/measuring-parity.html)
shows one such comparison from start to finish.

The [site
page](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/retail-oracle-method.html)
covers the same material with diagrams.

## How the checks work

The main check is a loop of five steps. A [*save
state*](https://andrewaltimit.github.io/legend-of-legaia-re/reference/glossary.html#t-save-state)
is an emulator's snapshot of the whole console at one instant, and a *channel*
is one quantity that is compared on both sides, such as the camera position.

1. **Capture**: Save moments of the original as emulator save states.
2. **Read**: Read what the original was doing from the state's memory.
3. **Set up**: Put the port into the same situation.
4. **Score**: Compare the two, channel by channel.
5. **Keep the score**: Commit it as a baseline that may only rise.

One save state gives both the values to compare, from its memory, and the
picture that was on the screen, from its video memory. The scores go into a
report, sorted worst first, and into the baseline.

A save state covers one instant and one set of inputs. Other kinds of comparison
cover the rest:

| Compared | What it can see | Does not cover |
|---|---|---|
| [One routine](#run-the-originals-routines-beside-their-ports) (one call, on generated inputs) | Inputs that no recording contains | When the engine calls it, and with what |
| [A whole module](#shadow-walks) (from the start of a spell to its end) | The order of calls, and the state kept from one frame to the next | Anything the test leaves out |
| [One moment](#score-each-channel) (a save state's memory and picture) | The whole engine at one instant, as a player sees it | Order and timing |
| [A stretch of time](#compare-a-stretch-of-time) (a recording, compared frame by frame) | How a spell or a walk unfolds, with its sound | Anything outside the recording |

[Sound](#compare-the-sound) has its own comparisons, and [some checks compare
the port with itself](#check-the-port-against-itself). None of these proves that
the port is right, as a matching decompilation's byte match does. Each measures
only what it samples. [The table of
checks](porting-by-reimplementation-checks.md) lists every check in this
project, with what it covers and what it does not.

## Record the original

An emulator runs the retail disc and records what happens. There are three kinds
of recording:

- **Save state**: The whole machine at one instant: main memory, video memory
  and display registers, the sound chip's memory and voices, and the scratchpad.
  It is used for [stills](retail-compare.md).
- **Film**: One row of values for each refresh of the screen, and pictures. It
  is used for [casts](cast-sequence-oracle.md), [walks and
  cutscenes](walk-film.md), and [minigames](minigame-film.md).
- **Audio**: The sound the emulator played. It is used for [sound
  output](../subsystems/audio/pcm.md).

Everything is read from the files afterwards, so no emulator runs during a
comparison, and one capture serves every later change. Recordings contain the
game's pictures, sound and memory. They stay on the developer's machine, and
only the scores are committed.

### Keeping save states trustworthy

- **Name each state by its contents.** Keep a copy under the hash of its bytes
  that is never overwritten. A manifest maps a readable name to the hash, the
  scene, how the state was made and anything done to it ([capture tiers and the
  state
  library](pcsx-redux-automation/setup.md#save-state-library-immutable-backups);
  the manifest format is in `psx_ram_image::scenarios`).
- **Record any changes to the machine.** A state made after a debugger changed a
  value, or on a patched disc, does not show the original's behaviour. Note it
  in the manifest, and leave the state out of the main score. A state made from
  another state inherits everything that was done to the first one.
- **Check which disc the state was made with.** A save state contains the memory
  of the disc that started it. Loaded with a freshly patched disc, it keeps the
  old executable, overlays and models in memory, so a fix can look absent and a
  fixed defect can look present. PCSX-Redux also applies a `.ppf` patch file
  that lies beside the image, without saying so. Check disc edits from a cold
  boot or a memory-card load, and read the executable out of the state instead
  of relying on a file name ([patched-disc
  taint](pcsx-redux-automation.md#patched-disc-taint)).
- **Capture by script where possible.** A script that loads a state, presses
  buttons, waits for a condition and saves can repeat the capture when an
  emulator or a build changes ([the probe
  pattern](pcsx-redux-automation.md#the-probe-pattern)).

### Choosing what to capture

States are first captured where it is easy to capture them, and a match there
says nothing about the rest of the game. Choose from a list built from the
game's own data instead: every scene, enemy, spell and menu screen, with a mark
for what a recording already shows. [Capture coverage](capture-coverage.md) does
this here and ranks what is missing by how much depends on it. As the engine
comes to match the existing states, new ones are added.

## Put the port into the same situation

A comparison means something only when both sides start alike. Read the scene,
position, party, story flags, camera and fight from the original's memory, enter
that situation in the port, and let the engine run until it settles.

The scene, position, party and flags are entered through the engine's load path.
The camera region, the random number stream and a paused script are copied in
and named in the report. A score says less when more is copied, because a copied
value matches whatever the engine does.

- **Use the engine's own loading code.** Copying memory into the engine field by
  field tests the copy. This project loads the save data in the state the way a
  memory-card load does, and then places the player. The order is retail's: the
  game copies the save into its live state before the scene starts, so the
  scene's entry script sees the saved story ([the seeding
  model](retail-compare.md#the-seeding-model)).
- **Copy only what depends on earlier play.** Examples are the camera region
  that the player last crossed, a random number stream that is hundreds of draws
  in, and a script that is paused halfway. Everything else is left to the
  engine, because that is what the comparison tests. The report names each value
  that was copied.
- **Keep the states that cannot be set up in the report**, with the reason.
  Otherwise the set shrinks to the states that work, and nobody notices.

## Score each channel

A channel is read from both sides and scored from 0 to 1. It has a stated
tolerance, so that a near miss counts for something and noise does not move the
number ([channels](retail-compare.md#channels)). Four kinds of difference are
measured separately, because a run can be right in one and wrong in another:

| Kind | Compared | Can miss |
|---|---|---|
| Picture | The frame the engine draws, pixel by pixel, with the frame retail had on the screen | Anything between two compared frames |
| Camera | The position and angles in retail's memory with the engine's | A model or texture that is wrong in a correct view |
| Sound | Which sounds start and when; the notes; the recorded output | Cues outside the recorded stretches |
| Timing | How many screen refreshes each step takes, and the order of random numbers | A wrong picture shown at the right time |

The four kinds, and what each cannot show by itself.

Values read from memory, such as the scene, the position, the music track or the
story flags, are quick to compare and precise, and need no graphics. When one of
them is wrong, it names the part of the engine to look at. The address each
value is read from has to be documented with evidence ([retail
observables](retail-compare.md#retail-observables)).

The picture catches what no value names: a missing effect, a wrong palette, or a
mesh that the original does not draw. Crop retail's frame from video memory by
the display registers, and draw the engine's frame the way the console did, at
native resolution ([PSX-mode
rasterisation](../subsystems/renderer-port.md#psx-style-rendering)).

### Two scores for one picture

A picture has two scores. `image` counts the `8 x 8` blocks whose mean colour is
close to retail's, and `exact` counts the pixels that are identical ([comparing
the picture](retail-compare/image.md)). When an object is one pixel out of
place, the mean colour of each block hardly changes, and the wrong pixels along
the object's edges show only in `exact`. An average error over all pixels would
do neither job, because one bright object dominates it.

For example, when one object in a picture is one pixel out of place, `image` can
read `1.000` while `exact` reads `0.961`. The site page has a slider that shows
how the two change.

### Reading the scores

Read the worst states first. For each one, decide whether the difference comes
from the measurement, usually a value that was not set up, or from the engine.
Keep a catalogue of the patterns that recur and what each usually means
([divergence shapes](retail-compare.md#divergence-shapes)).

## Compare a stretch of time

A still scores one frame, and a spell runs for hundreds of screen refreshes. A
high score in the middle of a cast says that this frame is close, and nothing
about the order, timing or length around it. On most summons the captured
instant is the white flash, which hides everything under it.

A *film* records both sides frame by frame from one starting state, under the
same button presses:

The start is a save state and a list of button presses. The emulator plays on
from the state with the disc, and the engine enters the same situation through
its own loading code. The frames are matched on the game's own clock.

Pairing the frames is the difficult part. Retail shows a frame some refreshes
after it built it, and some of its frames take longer than others, so the two
sides cannot be paired by time. They are paired on the state of the game's own
script or state machine ([the pairing
rule](cast-sequence-oracle.md#the-pairing-rule)). Film movement as well as
spells: a walk or a camera movement can look right at both ends and still be
wrong in between ([walk film](walk-film.md)).

### Random numbers

Many effects take their look from the game's random number generator. If the
engine reaches an effect after a different number of draws, the effect looks
different even when every routine is right.

To tell this from a wrong routine, log the original's random number state on
every screen refresh, and allow the engine to be set to it at a named point
([the rand stream](cast-sequence-oracle.md#the-rand-stream)). Two runs are then
compared ([the rand
ledger](cast-sequence-oracle/strict-score.md#the-rand-ledger)):

- A *forced* run takes the original's random state at the start of every
  [pass](https://andrewaltimit.github.io/legend-of-legaia-re/reference/glossary.html#t-pass)
  (one run of the game's per-frame logic). What still differs is drawing and
  timing.
- A *free* run draws its own numbers. It shows a routine that takes the wrong
  number of draws, which the forced run hides. The first pass that ends on a
  different random state is where the fault is.

### Which film scores can have a baseline

A film's block score changes a little with every change to the engine, so it is
only reported. Values that repeat exactly are held to a baseline:

- whether a cast plays the sound cue that retail plays, at the same point on the
  game's clock ([`film-cues.py`](cast-sequence-oracle.md#the-cue-ratchet))
- the number of identical pixels and frames under one fixed configuration, with
  the worst moments ranked
  ([`film-strict.py`](cast-sequence-oracle.md#the-strict-film-score))
- a walk film's random numbers, and sets of recordings for the ends of battles,
  field sound and cutscenes ([level 5 of the verification
  ladder](verification-ladder.md#values-with-a-baseline))

### Longer runs

A long recording of button presses cannot simply be played on the original. The
two sides reach a door a few frames apart, and every later press lands in the
wrong place. Cut the run at changes of game state instead, such as a new scene,
a dialogue page or a battle command, and wait for the original at each one. A
disagreement then stays in the stretch that caused it ([gate
replay](gate-replay.md)).

<a id="make-a-match-mean-identical"></a>

## Call only identical pictures a match

The forgiving score is the useful one at first, because it ranks a missing wall
above a rounding difference. Later it gives `1.000` to frames where many pixels
differ, and an average over a film hides a short fault. In one film here, a
summon's spear was missing for two drawn frames. Those frames scored `.977` and
`.988`, and the film averaged `.9997`. At that point, keep the forgiving score
to warn of large errors, and count identical pixels.

### Making the count fair

Counting identical pixels is fair only when nothing but the port can cause a
difference.

1. **Show that a perfect score is possible.** Take the draw commands that the
   original left in a state's memory, redraw them under the rules of the GPU
   that drew them, and compare with the frame on the screen. If the result is
   identical to the last pixel, every difference in the port has a cause ([the
   pixel scores](retail-compare/image.md#the-pixel-scores)).
2. **Fix one configuration.** Use native resolution and the console's drawing
   rules, turn every enhancement off, and follow the emulator that made the
   recording, because two accurate emulators round and dither differently.
   Record the settings that the run really used, not only the ones that were
   asked for, and do not call any other score strict ([the one
   configuration](cast-sequence-oracle/strict-score.md#the-one-configuration)).
3. **Control the random numbers**, with a forced run and a free run [as
   above](#random-numbers).
4. **Check that the two frames belong together.** Two frames that are one pass
   apart look like a drawing fault. If the random state differs, or a
   neighbouring frame fits better, the timing is off and not the picture.
5. **Report the worst moments beside the average.** Group neighbouring weak
   frames into one entry and rank the entries by depth and length.

### Sorting the remaining differences

| The pixel is | Look at |
|---|---|
| One colour step off | Arithmetic: rounding, dither, blending, light |
| The right colour, a pixel away | Placement: vertices, edges, texture coordinates |
| A colour the engine does not draw there | Game logic: an effect, a camera, a missing draw |

### Limits

- Do not require identical pictures everywhere. A camera that is one pixel off
  changes most of a frame that a player would call the same. Require instead
  that the count does not fall, and that a frame which has become identical
  stays identical.
- A state can lack something that a frame depended on, such as random numbers
  drawn before it was saved. Record that reason for the frame, and do not loosen
  the score.
- This applies only to the mode that is meant to look like the original. A
  picture that is meant to look better has nothing to be identical to.

## Compare the sound

A picture can be right while the wrong track plays, so sound needs its own
channels. There are three levels, each stricter than the one before:

1. **The sound driver's state**: Read the driver's own records out of each save
   state (track, play flag, volume, tempo, cue voices), and check that the port
   is playing the same thing ([the audio state
   sweep](../subsystems/audio/state-sweep.md)). This runs over every state, and
   does not look at the waveform.
2. **Registers and notes**: Compare what the sound chip's voices are set to, and
   count the notes that a piece of music plays ([audio-trace
   oracle](../subsystems/audio/trace-oracle.md)). The original's sequencer can
   also run in the routine interpreter beside the port's, voice by voice ([the
   sequencer
   differential](../subsystems/audio/differentials.md#the-keying-differential)).
3. **The recorded output**: Record the emulator's audio while it plays on from a
   state, and compare the waveform with the port's output for the same bars
   ([real retail PCM](../subsystems/audio/pcm.md)).

The last level needs a real recording. If the "retail" waveform is made by the
port's own mixer from a snapshot, the comparison can never disagree with that
mixer. This project's `pcm_oracle` is such a case.

## Keep the scores as baselines

Commit the score of each state and channel. The committed file is the
*baseline*, and a check that compares with it and lets scores move only one way
is a
[*ratchet*](https://andrewaltimit.github.io/legend-of-legaia-re/reference/glossary.html#t-ratchet-baseline)
([the ratchet](retail-compare.md#the-ratchet)). It fails when a score falls,
when a channel that was measured is no longer measured, or when a state can no
longer be set up. The baseline contains only scores, never pixels or memory.

- **A rise** becomes the new baseline after a review.
- **A fall with no ledger entry** fails the check and is not accepted.
- **A fall with a ledger entry** is accepted, and the reason is kept.

A score can fall because a fix is right, when the old score depended on an
error.

A ratchet can pass while a score gets worse, in three ways:

- **The baseline is edited** in the same commit. A second check compares every
  baseline with the previous revision. It fails on any value that moved the
  wrong way, unless a ledger has an entry with the reason for that change.
  Ledger entries are never removed ([the loosening
  ledger](ratchet-integrity.md#edited-baselines)).
- **The measurement never runs.** A test that is skipped because its data is
  missing is reported as a pass. Count the skipped tests by reason on a machine
  that has the data, and fail if one was skipped there ([skipped
  tests](ratchet-integrity.md#skipped-tests)).
- **A tool updates its own baseline.** Here, `--propose` writes a candidate
  beside the committed file, and a person reviews it.

A merge can also undo a fix while every test passes, because nothing ties a fix
to the commit that made it. A script that checks whether a branch removes lines
added by its own earlier commits lists what to look at ([the full
gate](build-and-test-speed.md#the-full-gate)).

### Scores that fall after a correct fix

The `0x2A` chain-exit fix lowers the score of two Tail Fire frames and looks
like a regression. The old scores depended on the error, as the state's own RAM
shows ([measurement
readings](../reference/re-do-not-re-walk.md#measurement-readings)). Find out why
a score moved before reverting the change or accepting the new score, and record
the reason in the ledger.

## Run the original's routines beside their ports

A rule that the original computes, such as a damage roll, a sort or a camera
matrix, has inputs that no recording reached, and a port can be wrong only
there. To test those, run the original's routine beside the port:

1. **Load**: Load the executable and the routine's overlay from the user's disc
   into an interpreter for the console's processor and coprocessors.
2. **Fill memory**: Generate inputs in the shapes that occur in the game, and
   give both sides the same stream of random numbers.
3. **Call**: Call the routine, and call its port.
4. **Compare**: Compare every byte of the memory regions that the routine wrote.

In this project it is called the [retail kernel
differential](retail-kernel-differential.md), and the interpreter is
`crates/retail-exec`. The original's code executes there, but only inside a
test. This check comes closest to the proof that a matching decompilation gives.
A byte match proves that a function computes what the original computes, and the
differential tests it on sampled inputs.

### Rules for a reliable differential

- **Each test declares the routines it runs.** The interpreter logs every
  routine it enters with the bytes found there. The test fails unless each
  declared routine was entered and its bytes come from the declared program
  file, so a wrong address, or the right address in the wrong overlay, is
  noticed ([declaring what a test
  runs](retail-kernel-differential.md#declaring-what-a-test-runs)). The tests
  also check that the run reached the branches they claim to test.
- **Coverage is counted from the declarations**, so the count needs no disc.
  `differential-coverage.py --check` fails when the number of ported routines
  with a differential falls. A test that runs no retail routine is marked
  `not_a_differential!` with a reason, and is not counted.
- **The coprocessors are written from the hardware documentation** and not from
  the port. A model copied from the port has the same defects, and a defect on
  both sides does not show in the comparison. The interpreter runs every GTE
  command that the hardware defines, and COP0's register moves and `rfe`. In a
  test, a `syscall`, an undefined GTE command or any other COP0 operation stops
  the run ([what it can run](retail-kernel-differential.md#what-it-can-run)).

A differential is also the best evidence that a port is tagged with the right
address, because the test runs the code at that address ([evidence from a
differential](port-provenance.md#a-differential-is-evidence)). It does not show
when the engine calls the port, or with what values. [Worked
examples](../porting-by-reimplementation-example.md) shows one differential test
in full.

### Branch coverage

A test that takes one path through a routine counts as running the routine. Once
nearly every ported routine has a differential, that count stops being useful,
and [branch coverage](retail-kernel-differential.md#branch-coverage) measures
the rest. The interpreter lists each routine's conditional branches and records
which way each one went during the tests. `branch-coverage.py` reports how many
directions were taken. An
[*arm*](https://andrewaltimit.github.io/legend-of-legaia-re/reference/glossary.html#t-arm)
is one of the paths at a branch: one side of a conditional, or one case of a
dispatcher.

A direction that was not taken is handled in one of two ways:

- A test makes retail take it and compares the result with the port.
- A *scope row*, an entry in `scripts/ci/branch-coverage-scope/`, leaves it out
  of the count. It has a verdict and a reason read from the disassembly. The
  verdict is `unported` (left out of the port on purpose), `unreachable` (no
  state of the game reaches it) or `cannot-drive` (the interpreter cannot run
  it). The reason names, for example, the callers, the value range that never
  occurs, or what the interpreter would need.

A scope row is a claim about the game and needs the same evidence as any other
claim. It must not leave out an arm that could be tested. `--check-scope` checks
only its form: a verdict, a reason, a range that contains a recorded branch, and
no range claimed twice. Whether the reason is true is checked in review, and the
row is deleted when a test later reaches its arm.

Branch coverage is a report without a baseline, and it has limits:

- A branch counts once retail takes it, whether or not the test compares that
  arm's output with the port.
- The count does not follow calls, so a routine's figure says nothing about the
  routines it calls.
- A routine that no differential enters has no branches to count.
- In some cases the port does an arm's work in the engine code around the ported
  function. The arm then counts as covered whatever that code does ([host-owned
  arms](retail-kernel-differential/cast-walks-host.md#host-owned-summon-arms)).
  Shadow walks check that part.

### Shadow walks

A *shadow walk* covers the range between one routine and the whole engine. A
whole retail module runs in the interpreter, for example a [cast
module](https://andrewaltimit.github.io/legend-of-legaia-re/reference/glossary.html#t-cast-module)
from the first pass of a spell to the last. Beside it, an engine `World` set up
from the same records runs the engine's own code for the same phase. After every
pass, the test compares what each side wrote, such as each fighter's colour,
status and health, the animation rates, which rows are shown and what each poll
returned ([the summon band
shadow](retail-kernel-differential/cast-walks.md#the-summon-band-shadow), [the
tick-body walk](retail-kernel-differential/frame-steps.md#the-tick-body-walk)).

This finds defects in the order in which the engine calls its routines, and in
what it keeps from one pass to the next. In each of these examples, every
routine can match its own differential. A
[*poll*](../subsystems/cast-module/notes-summon-holds.md#the-side-band-poll-arm)
is a check that an arm repeats once per pass until something has finished:

- An arm that does not advance after its poll makes every later arm one pass
  late.
- A tint on a hit makes an actor visible again that an earlier pass had hidden
  or defeated.
- A poll that was held runs a second countdown when it is released.
- A trail that retracts after a fixed count of ticks moves at a different rate
  from retail's, which retracts once per pass.

Name in the test whatever the walk leaves out, such as a wrapper whose finisher
never runs, or a camera that the test does not have.

<a id="where-the-yield-moves"></a>

### Diminishing returns

A new kind of check finds the most defects at first. Tests of single arms find
defects quickly while most of them are untested. Later, a new arm test mostly
ends as a scope row, because the arm is unreachable or deliberately unported.
Shadow walks and recordings keep finding defects after that, because what is
left is mostly in how the engine combines its routines, and in timing.

When one check finds fewer defects, move to the next one. It does not mean that
the port is right in the places which that check cannot test.

## Check the port against itself

Some questions have no retail side, and the port is compared with itself. These
checks say nothing about whether the port matches retail. They find faults that
a comparison with retail does not. A *host* is a program the engine runs inside,
such as the native window or the browser page.

### Repeatable runs

Make the engine deterministic: a text file of button presses for each frame (the
`j-replay-v1` format here), plus the random seed, always gives a bit-identical
trace of the game's state. One test runs the same file twice. Two more show that
a different file and a different seed each change the trace. They need no data
from the original ([determinism check](determinism-replay.md#determinism-gate)).

Every bug report can then be a replay file, and a fixed fault stays as a test. A
replay that starts from a save state also connects the engine's trace to the
original's, which the films rely on.

### Playing the game

- **The whole game.** A scripted player goes from New Game to the credits on
  button presses alone. This shows that the game can be finished ([step 5 of the
  method](../porting-by-reimplementation.md#step-5-play-the-whole-game-on-pad-input)).
- **Random play.** Seeded random input over every scene finds states that no
  scripted run reaches. Detectors look for a panic, a softlock, a stalled script
  and an endless battle, and each finding is reduced to the inputs that matter
  ([soak harness](soak-harness.md)).

### Two programs, two builds

- **Two hosts.** When the same engine runs in a native window and in a browser
  page, run one input script on both and compare the picture and the state for
  each frame of the game. Checks on the source find a feature that is connected
  in only one of them. Only running both shows what the page drew ([host
  drift](host-drift.md#the-host-pair-run)).
- <a id="speedup"></a>**Two builds.** A change that is meant to affect only
  speed must not change the result. Step the same run on both builds and compare
  a hash of every frame ([frame hash](frame-hash.md)). Hashes differ between
  graphics drivers, so both sides come from one machine and none is committed.
  Look at caches in particular: a cache that leaves out one of its inputs
  returns an old answer to a new question.
- **Cost.** A limit on frame time fails at random on a shared machine. The
  number of draws and memory allocations on a fixed run, and the size of the
  browser bundle, do not vary, so those can have a baseline ([cost
  ratchet](frame-bench.md#cost-ratchet)). Times are compared before and after a
  change ([frame benchmark](frame-bench.md)).

### A real device

The comparisons above run on a desktop. A phone has a different graphics
processor and driver, its own screen shape, and less time for each frame. The
Android test build can be driven from the development machine, over the home
network, by one script,
[`phone.py`](android.md#driving-a-phone-from-the-development-machine).

One script drives both the phone, through `adb forward` over home Wi-Fi, and a
desktop game built with the same control. It opens a fight, stops the clock,
steps and takes the picture, and the two pictures of the same moment are
compared pixel by pixel. A pair counts only if both pictures were taken in the
same scene with the same state of the random number generator.

The script can open a scene or a fight, stop the clock, run a chosen number of
game steps, press buttons, change a setting, and fetch the exact picture that
the phone drew. While the clock is stopped, two pictures of the same moment are
identical.

A real phone shows things that a desktop cannot:

- a picture that this phone's graphics driver draws wrongly;
- frame, processor and graphics times on the phone, which is slower and heats up
  in a different way;
- the picture with the touch controls on it, at this screen's shape.

<a id="device-safety"></a>

The remote control exists only in a test build, and it is closed to everyone but
the developer.

- **Test build only**: The code is behind a build option that is off by default.
  The test app has its own package name, `org.legaiaengine.app.test`, so it is
  installed beside the released app and keeps its own saves.
- **No network port**: The app listens on a socket inside the phone, which other
  machines cannot reach. It answers only itself, root and Android's debugging
  shell. `adb forward` forwards the connection to the development machine, and
  only after the phone's owner has paired the two.
- **Checked in every release**: The control server contains a marker text. The
  release build fails if a download contains it, and also if the app asks for a
  permission that its manifest does not list. The same check runs the other way
  on the test build, where the marker has to be present.

<a id="device-limits"></a>

The comparison has limits:

- It compares the port with the port. A phone and a desktop that agree can both
  differ from retail.
- Two graphics processors never draw quite the same picture. A pair passes while
  at most 2% of its pixels differ visibly, and the difference picture has to be
  looked at before a pair is called wrong.
- Audio delay, vibration, controllers and how the touch controls feel still need
  [a person holding the device](android.md#what-needs-a-real-device).

## Mistakes with tests and searches

Each of these led to a wrong conclusion in this project. Mistakes that belong to
one kind of check are described with it: [save states and patched
discs](#keeping-save-states-trustworthy), [judging a spell by a
still](#compare-a-stretch-of-time), [scores with a
tolerance](#call-only-identical-pictures-a-match), [scores that fall after a
correct fix](#scores-that-fall-after-a-correct-fix), and [speedups that change a
result](#speedup).

### Tests that pass without showing a match

A test can only fail on what its author thought to check. Besides the skipped
tests and the mixer comparison described above, a channel may measure less than
its name suggests. `party` and `inventory` are copied from the retail state, so
on their own they only check the copy ([channels](retail-compare.md#channels)).

### Tests that could not have failed

Check that a passing test finds the defect it guards. Revert the fix, watch the
test fail, and restore the fix. The soak harness does this with its replays: the
replay of a fixed fault must pass on the fixed engine and still fail without the
fix, because the detector may have changed in the meantime ([checked both
ways](soak-harness.md#reproducing-and-triaging-a-finding)).

A test of a general property (the same result twice, an unchanged total, a
sorted list) passes when there was nothing to test. One ladder check was meant
to show that applying an inventory Arrange twice leaves the bag unchanged, but
it compared two empty bags, because an earlier step had emptied them
([measurement and
corpus](../reference/re-settled-threads/measurement-corpus.md#threads)). Give
such a test a condition that fails when there was nothing to test, or an effect
that it has to see ([an
example](reach-triage.md#rows-a-refresh-added-and-nobody-has-bucketed-yet)).

### Tests that expect the defect

A test written together with a port contains the port's reading of the original.
When a fix makes it fail, compare the test with the disassembly before undoing
the fix. Two cases here are a direction test that expected a mirrored angle
([what the worked example
found](../porting-by-reimplementation-example.md#what-it-found)), and a
byte-accounting test that required a label which was true of the tool and false
of the disc ([byte accounting](byte-accounting.md#tests)).

### Test players that can do what a person cannot

A playthrough test can reach a state that no player can, by writing the game's
state directly or by sending button presses past a check that the hosts apply.
It then misses a softlock that a person would hit. This happened when a help
message stayed up during a scripted scene. The hosts gave the field an empty
controller while the message was up, so a person could not continue, but the
test wrote its presses straight into the game and passed.

The test's presses therefore go through the hosts' own check
(`BootSession::world_holds_field_pad`, in the order in which
`BootSession::claim_tick` decides who handles a tick). With the engine fix
reverted, the test stops at that scene ([input
conventions](full-game-ladder.md#input-conventions-in-both-passes)). The other
writes of this kind that it still makes are a position beside a prop, a facing
set by hand, a teleport back, and an option set without its screen. They are
named and counted in `full_game_ladder/shortcuts.rs`, and a run can refuse them
all and play on the controller alone
([shortcuts](full-game-ladder.md#shortcuts)).

The test is meant to play what players play, including the hosts' options and CD
timing. Some differences remain and are listed on the ladder's page: it uses the
engine's default way of reading movement where the hosts use precise movement,
and PCSX-Redux's CD timing where the hosts use a console's.

### Functions with no visible caller

A function that nothing seems to call is not necessarily unused. Most of the
game's logic is in overlays loaded at runtime, and much of it is reached through
pointer tables and actor templates. A search of decompiled files also misses
every function that was never decompiled. The function is unreferenced only if a
search of every program file's bytes, in every encoding an address can take,
finds nothing ([address reference scan](address-reference-scan.md)). The search
command can fail as well: `grep` through `| head` looks empty when the pipe
closes before the first hit ([shell observer traps](shell-observer-traps.md)).

## Where to start

This order works because each part makes the next one easier.

1. A reader for your emulator's save states, and a manifest that names states by
   their bytes. Everything else needs it.
2. One channel (scene and position) over a handful of states, reported worst
   first. Its first findings are usually values that were not set up.
3. The baseline, its ledger and the count of skipped tests, before there are
   enough states for a regression to go unnoticed.
4. The picture at native resolution, with the forgiving score. Add the count of
   [identical pixels](#call-only-identical-pictures-a-match), and the fixed
   configuration, when that score no longer ranks the states.
5. The routine differential, once the port has rules to test, with its
   declarations and coverage count from the first test. Add branch coverage once
   most routines have a differential, and shadow walks once the engine runs
   sequences that last many passes.
6. [Evidence grades](../porting-by-reimplementation.md#evidence-for-each-claim)
   and the register of disproved readings. They cost nothing to start.
7. [Coverage counted against the disc](../porting-by-reimplementation.md#check),
   once a count over finished work starts to look too good.
8. Repeatable runs, as soon as the engine takes input.
9. The sound driver's state, and then the recorded output, once music plays.
10. Films, once stills agree and the game still looks wrong in play: the pairing
    rule first, then the random numbers, the sound cues, and the count of
    identical pixels with its worst moments.
11. The checks of the port against itself, when there is a second host or a
    round of performance work.

## See also

- [Table of checks](porting-by-reimplementation-checks.md)
- [The verification ladder](verification-ladder.md)
- [Measuring against
  retail](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/measuring-parity.html)
- [The porting method](../porting-by-reimplementation.md)
- [Reusing the code for another PS1 game](reusing-for-other-ps1-games.md)
