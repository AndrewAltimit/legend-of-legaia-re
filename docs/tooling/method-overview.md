# Overview of the method

The port is a new engine that loads the original game's data. It contains none
of the original's code, so nothing makes it behave like the original by itself.
Each behaviour has to be found in the original, written down, written again in
Rust, and compared with the original. This page follows that work once from the
disc to a phone and back. Each step links to the page that covers it in detail.

*Retail* means the original game as it was sold. A *port* is a Rust function
that does the job of one of retail's routines.

The [site page](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/method-overview.html)
has the same text with diagrams.

## The loop

| Step | What it produces |
|---|---|
| 1. The disc | The game's data and machine code, as bytes with a known layout |
| 2. The disassembly | The instructions of one routine |
| 3. The written rule | A page that says what the routine does and how that is known |
| 4. The Rust port | A function that follows the rule, run beside the original routine |
| 5. Recordings | What retail did, from an emulator |
| 6. The difference | Pictures, camera, sound and timing, compared |
| 7. A real device | What the finished app does on a phone |
| 8. The next question | The step that the difference points back to |

Steps 1 to 4 produce code from the original. Steps 5 to 7 test that code against
something other than the author's reading of it. Step 8 starts the loop again: a
subsystem goes round many times.

One small routine serves as the example. `FUN_80019B28` works out the direction
from one point on the ground to another, and battle code calls it whenever a
character turns to face someone. [Worked example: porting one routine](../porting-by-reimplementation.md#worked-example-porting-one-routine) gives it in full.

## Step 1: the disc

Everything starts from a disc image that the user supplies. The tools read it
from the sectors inward: the files, the archive that holds nearly all of the
game's data, the entries in that archive, and the models, sounds, scripts and
code inside them. Each layout is written up byte by byte on a [format
page](../formats/overview.md) and read by one parser.

Two counts show what is still unread: the [bytes that no parser
claims](byte-accounting.md), and the [code that nobody has
listed](disc-coverage.md).

No bytes of the game are committed or shipped, so a check that needs the disc is
skipped where there is none.

## Step 2: the disassembly

Ghidra turns the machine code into a list of instructions. One of the first
instructions of the example routine is four bytes on the disc:

| Reading | Value |
|---|---|
| Bytes at `0x80019B2C` | `23 30 C4 00` |
| The word they form (low byte first) | `0x00C43023` |
| The instruction | `subu a2,a2,a0` |
| What it means here | `dz = p2z - p1z` |

The first three readings are mechanical. The last one is an interpretation: it
depends on knowing what the caller put in `a0` and `a2`.

Ghidra also offers a version of the routine in C. It is useful for finding the
right place, and it is wrong in repeatable ways, so [ports and pages follow the
instructions](ghidra.md#decompiler-artifacts-that-have-produced-false-claims).
Most of the game's logic is in *overlays*, code that the game loads into memory
only while it needs it. A routine with no caller in the executable may still be
called from one.

## Step 3: the written rule

What the instructions do is written on a page before or with the code. For the
example: *the routine returns a direction in 4096ths of a turn, 0 towards +Z and
`0x400` towards +X, from a table of arctangents, rounding towards zero.*

A rule carries its evidence, so that a later reader can judge it:

- **the address** of the routine it was read from
- **[a grade](../porting-by-reimplementation.md#evidence-grades)** for what it
  rests on: the disassembly, a capture of the running game, Ghidra's C, or
  inference

A reading that turns out to be wrong is kept as well, with what disproved it, in
[the register of disproved readings](../reference/re-do-not-re-walk.md).
[Open questions](../reference/open-rev-eng-threads.md) say what would settle
them.

## Step 4: the Rust port

The rule becomes a new Rust function. A comment, `// PORT: FUN_80019B28`, ties
it to the original routine, and the [port catalog](port-catalog.md) uses those
comments to list what is ported and what the running engine can reach.

The function is then tested against the routine itself. The [retail kernel
differential](retail-kernel-differential.md) loads the original routine from the
user's disc into an interpreter for the PlayStation's processor, gives both
sides the same generated inputs, and compares what they wrote.

This is the only comparison that can use inputs which no recording contains. In
the example it showed that the port's first arctangent table was rounded, where
retail's is truncated. The two disagreed on about half of the inputs, by one
4096th of a turn, which nobody would have seen in a picture.

It does not show whether the engine calls the function at the right moment, or
with the right values. That needs the whole game running.

## Step 5: recordings of the original

An emulator runs the retail disc and records what happens. There are three kinds
of recording:

| Recording | Contains | Used for |
|---|---|---|
| Save state | All of the console's memory at one moment, with the picture on the screen | [Stills](retail-compare.md) |
| Film | One row of values for each refresh of the screen, and pictures | [Casts](cast-sequence-oracle.md), [walks and cutscenes](walk-film.md), [minigames](minigame-film.md) |
| Audio | The sound the emulator played | [Sound output](../subsystems/audio/pcm.md) |

A comparison means something only when both sides start alike. The engine is put
into the situation of the save state through its own loading code, and then both
sides get the same button presses. A value that a save state cannot reproduce,
such as the history of the random number generator, is copied from the recording,
and the report names it.

Recordings contain the game's pictures, sound and memory. They stay on the
developer's machine, and only the scores are committed. [Capture
coverage](capture-coverage.md) lists the scenes, monsters and spells that no
recording shows yet.

## Step 6: the difference

Four kinds of difference are measured separately, because a run can be right in
one and wrong in another:

| | Compared | Can miss |
|---|---|---|
| Picture | The frame the engine draws, pixel by pixel, with the frame retail had on the screen | Anything between two compared frames |
| Camera | The position and angles in retail's memory with the engine's | A model or texture that is wrong in a correct view |
| Sound | Which sounds start and when; the notes; the recorded output | Cues outside the recorded stretches |
| Timing | How many screen refreshes each step takes, and the order of random numbers | A wrong picture shown at the right time |

### Two scores for one picture

A picture has two scores. `image` counts the `8 x 8` blocks whose mean colour is
close to retail's, and `exact` counts the pixels that are identical ([the pixel
scores](retail-compare/image.md#the-pixel-scores)). They answer different
questions. When an object stands one pixel out of place, the mean colour of each
block hardly changes, and the wrong pixels along the object's edges show only in
`exact`. `image` finds what is visibly wrong, and `exact` shows when nothing is
left to find. The site page has a drawing in which the object can be moved.

### Baselines

Each measured value is compared with a *baseline*, the best value so far, which
is committed to the repository. A check fails when a value gets worse. Lowering
a baseline needs a written reason ([ratchet
integrity](ratchet-integrity.md)).

[The verification ladder](verification-ladder.md) lists every check in order,
with what each cannot show.

## Step 7: a real device

The comparisons so far run on a desktop. A phone has a different graphics
processor and driver, its own screen shape, and less time for each frame. The
Android test build can be driven from the development machine, over the home
network, by one script, [`phone.py`](android.md#driving-a-phone-from-the-development-machine).

The script can open a scene or a fight, stop the clock, run a chosen number of
game steps, press buttons, change a setting, and fetch the exact picture that
the phone drew. While the clock is stopped, two pictures of the same moment are
identical. The same list of commands runs on a desktop build, and the two sets of
pictures are compared one by one. A pair counts only if both were taken in the
same scene with the same state of the random number generator.

| A real phone shows | A desktop cannot, because |
|---|---|
| A picture that this phone's graphics driver draws wrongly | It has another driver |
| Frame, processor and graphics times on the phone | It is faster, and does not heat up in the same way |
| The picture with the touch controls, on this screen's shape | It has neither |

### Safety

The control exists only in a test build, and it is closed to everyone but the
developer:

- **Test build only.** The code is behind a build option that is off by default.
  The test app has its own package name, `org.legaiaengine.app.test`, so it is
  installed beside the released app and keeps its own saves.
- **No network port.** The app listens on a socket inside the phone, which other
  machines cannot reach. It answers only itself, root and Android's debugging
  shell. `adb forward` carries the connection to the development machine, and
  only after the phone's owner has paired the two.
- **Checked in every release.** The control server carries a marker text. The
  release build fails if a download contains it, and also if the app asks for a
  permission that its manifest does not list. The same check runs the other way
  on the test build, where the marker has to be present.

### What it does not replace

- It compares the port with the port. A phone and a desktop that agree can both
  differ from retail, so steps 5 and 6 are still needed.
- Two graphics processors never draw quite the same picture. A pair passes while
  at most 2% of its pixels differ visibly, and the difference picture has to be
  looked at before a pair is called wrong.
- Audio delay, vibration, controllers and how the touch controls feel still
  need [a person holding the device](android.md#what-needs-a-real-device).

## Step 8: the next question

A difference is a question about one of the earlier steps. Its pattern shows
which:

| What is found | Usual cause | Back to |
|---|---|---|
| Data that makes no sense, such as a wrong model or stat | A layout was misread | Step 1 |
| One routine gives a wrong value | An instruction was misread | Step 2 |
| Every routine is right and the result is not | The port is called late, with other values, or not at all | Step 4 |
| Only the copied start values differ | The recording or its setup, not the engine | Step 5 |
| The phone differs from the desktop | A driver, or a limit of the device | Step 7 |

When nothing differs, the next question is what has not been measured. The
[full-game run](full-game-ladder.md), which plays from New Game to the credits on
button presses alone, finds places where the game stops. The coverage counts of
steps 1 and 5 find the parts that nobody has looked at.

## Where to read next

| To | Read |
|---|---|
| Follow one routine through every step | [Worked example: porting one routine](../porting-by-reimplementation.md#worked-example-porting-one-routine) |
| See one comparison in detail | [Films](verification-ladder.md#rung-5-films) |
| Know what each check can and cannot show | [The verification ladder](verification-ladder.md) |
| Use the method on another game | [Porting by reimplementation](../porting-by-reimplementation.md), [the retail-oracle method](retail-oracle-method.md) |
| Compare this route with the others | [Decompilation, recompilation and reimplementation](../decomp-recomp-reimplementation.md) |
| Drive a phone | [The Android build](android.md#driving-a-phone-from-the-development-machine) |
