# PCSX-Redux automation: setup, the harness and headless runs

Part of [PCSX-Redux automation](../pcsx-redux-automation.md): installing the emulator, save-state shapes and the library, the runner script and headless runs.

## Setup

The expected on-disk layout (matches the run-script defaults):

```
~/Tools/pcsx-redux/pcsx-redux                  # locally-built binary
~/Tools/pcsx-redux/<TITLE_ID>.sstate<N>        # PCSX-Redux quicksave (F1..F10 in-emulator)
~/.mednafen/firmware/SCPH1001.BIN              # PSX BIOS, reused from mednafen
~/Downloads/Legend of Legaia (USA)/            # disc image
```

The `<TITLE_ID>` is the PSX disc's product code (e.g. `SCUS94254` for the USA
release of Legaia); PCSX-Redux writes one file per quicksave slot when you
press the assigned F-key in the running emulator. Each probe's documentation
calls out which game state the save needs to be in - pick a save you've
prepared locally that matches.

Override any of these via env vars (`PCSX_REDUX`, `LEGAIA_BIOS`,
`LEGAIA_SSTATE`, `LEGAIA_ISO`). The repo doesn't ship the binary or
BIOS or disc; those stay local.

### Two `.sstate` shapes - gzipped and bare

A `.sstate` holds PCSX-Redux's protobuf state **either gzipped or bare**, and
which one depends on how it was written. Quicksave slots (the F-key saves above)
are gzipped. States a Lua probe writes from a snapshot call are not - they open
with the bare protobuf `0a 1b 0a 17 "PCSX"` and run ~19 MB, and that is what
every `captures/**/snap_*.sstate` and `autosave_*.sstate` in this repo is.

Any reader that assumes gzip therefore rejects most of the capture corpus with
`invalid gzip header` while working fine on the handful of quicksaves - a
failure shaped like "that state is corrupt" rather than "my reader handles one
of two formats". `psx_pcsx_redux::SaveState` dispatches on the `1f 8b` magic and
opens both.

The corpus-wide consequence is worth stating plainly: a gzip-only reader indexes
only the quicksave minority, so the scene index it produces silently under-reports
the corpus by more than half.

### A `.sstate` carries the scratchpad too

"Mednafen states carry `ScratchRAM.data8`, a PCSX-Redux `.sstate` carries main
RAM only" is a statement about **our reader**, not about the format, and it has
been used to route work to the wrong emulator. The state's `Memory` message
carries a fourth field beside RAM / ROM / EXP1 - a 64 KiB `hardware` blob bound
to the same buffer `PCSX.getScratchPtr()` hands a probe - so the scratchpad is
in the file, at offset `0x000..0x3FF` of that blob.

It is easy to confirm on any capture without a decoder: take a scratchpad word
whose value you know (say the field-env pointer a probe read at `0x1F8003EC`),
search the raw state for it, and check whether `hit - 0x3EC` starts a 64 KiB
run whose first `0x400` bytes are dense and whose remaining `0xFC00` are almost
all zero - the scratchpad-plus-I/O-map shape. On a `teien` field-run state that
lands one blob, and reading `+0x3E8` out of it returns the same visible-tile
window the live probe logged. What is missing is only a reader:
`psx_pcsx_redux::SaveState` exposes `main_ram()` and nothing else, so a
scratchpad-dependent question still needs either a live probe (which reads it
directly) or a new accessor.

### Save-state library (immutable backups)

PCSX-Redux quicksave slots (`<TITLE_ID>.sstate<N>`) and mednafen `mc{N}`
cards are **ephemeral** - the next time you save in that slot, the bytes
are gone, and a save you reverse-engineered against has to be recaptured
from scratch. To stop that, back interesting states up into a
fingerprint-named library:

```
scripts/manage-states.py backup pcsx-redux ~/Tools/pcsx-redux/SCUS94254.sstate6 \
    --label field_walled_collision_pin
scripts/manage-states.py library          # list what's backed up + catalogue status
scripts/manage-states.py library --audit  # scenario-centric: emulator-aware catalogue
                                          # status + PCSX-probe-usability + orphan/missing gaps
```

`library --audit` is the inverse view: it walks every manifest scenario and
classifies it as CATALOGED (for which emulator), EPHEMERAL-ONLY (a live-slot
pointer never backed up), BACKUP-MISSING (fingerprint recorded but the file is
gone), or NO-SAVE (a pure phase marker). It flags which scenarios are usable
for a PCSX-Redux breakpoint probe - a **mednafen-only** backup is catalogued
but **cannot** be loaded by `run_probe.sh` (PCSX-Redux needs a `pcsx-redux`
`.sstate`), which is the most common "but it IS backed up" surprise.

`backup` copies the file to `saves/library/<emulator>/<sha256>.<ext>`
(immutable; the sha256 is the filename, so it never collides or gets
overwritten) and records the fingerprint on the named `scripts/scenarios.toml`
scenario as `backup_fingerprint`. The library directory is **gitignored**
(it holds Sony game RAM); the committed pointer is the manifest's
`backup_fingerprint` field. When a scenario has one, both
`scripts/manage-states.py` and `run_probe.sh --scenario` resolve the
**library copy in preference** to the live slot - so probes keep working
after you've saved over the original slot. From a git worktree, which has no
library of its own, `run_probe.sh` looks in the main checkout's next. See the field schema +
workflow at the top of [`scripts/scenarios.toml`](../../../scripts/scenarios.toml).

## The harness

[`scripts/pcsx-redux/run_probe.sh`](../../../scripts/pcsx-redux/run_probe.sh)
is the canonical wrapper. Despite the name, every other Lua autorun
re-uses it via the `LEGAIA_LUA` override:

```bash
LEGAIA_SSTATE=$HOME/Tools/pcsx-redux/<your-saved-state>.sstate \
LEGAIA_LUA=scripts/pcsx-redux/autorun_world_map_fog_probe.lua \
LEGAIA_OUT=/tmp/fog_probe.csv \
LEGAIA_FRAMES=600 \
    bash scripts/pcsx-redux/run_probe.sh
```

The wrapper:

1. Verifies the binary / BIOS / save state / Lua file all exist
   (fails early with a clear error if any one is missing).
2. Stages the disc: it symlinks the `--iso` image as `disc.bin` into a
   private temporary directory and hands the emulator that path, never the
   one you named. PCSX-Redux's `PPF::load` (`src/cdrom/ppf.cc`) replaces the
   image path's extension with `.ppf` and applies that file whenever it
   exists, logging only `[+ppf]`; the randomizer CLI writes its `.ppf`
   beside its input disc by default, so without staging, a patch file sitting beside the
   retail `.bin` patches every probe that names the retail path. A patch reaches a
   run only through `--ppf PATH` (staged as `disc.ppf`). The banner names
   the source image and any sibling `.ppf` it bypassed, and the runner warns
   if the log still shows `[+ppf]` without `--ppf`.
3. Launches PCSX-Redux with `-interpreter -debugger -run -bios
   <SCPH> -iso <bin> -dofile <lua> -stdout` and pipes the emulator
   log to `pcsx.log` inside the run's output directory - or to
   `logs/pcsx_<probe-stem>.log` when `LEGAIA_OUT` pins a single output
   file instead (`--log PATH` overrides either).
4. On exit, prints the CSV row count and greps the log for the probe's
   own `=== probe hits ===`-style banner, echoing it back as a
   `=== probe summary ===` block.

The `-stdout` flag is what makes the autorun's `PCSX.log(...)`
calls visible to the parent shell.

The runner compiles the probe with `luajit -bl` first when `luajit` is installed,
and stops the emulator if the log shows a probe dying at load. Lua's cap of 60
upvalues per function is the usual cause, and without these a probe that does
not compile idles in the emulator until whatever timeout wraps the run.

## Headless runs

`--headless` runs the emulator with `-no-ui`: no window and no display, the Null
audio backend, a private profile, and private copies of the memory cards. It keeps
the 1x pace and the guest timing of a windowed run, so it is the default for
[`cast-sequence.py`](../cast-sequence-oracle.md) (`--window` asks for the window).
Several run side by side with no display lock. A run that has to write a memory
card names its card with `LEGAIA_MCD1`; a shared card still takes the shared lock.

Where a windowed run's time goes:

| Cost | Where | What removes it |
|---|---|---|
| The window | ImGui and GL present on every vsync, on the emulator's thread, sensitive to everything else on the display | `-no-ui` |
| The audio device | `callback` pushes to the real backend (a socket round trip per period); the 1x throttle waits on its clock, and rounds each wait up to a period | `Backend: Null` |
| The throttle | `Counters::update` waits for the audio clock (`Scaler` percent of 1x) | `Scaler`, with the catch below |
| XA feed | `FeedXA` blocks the emulator's thread on a full stream (up to 200 ms): XA plays at 1x whatever the scaler | `Xa: false`; guest-invisible, but only matters above 1x |
| The disc | `UvFile::readAt` hops to the libuv thread per sector and blocks on the reply | `FullCaching`; only matters above 1x |

The probe's own work (RAM reads, CSV writes, the raw frame dumps) does not show up:
a recording with its frame dumps off takes as long as one with them on.

### A recording is not byte-repeatable, at any speed

PCSX-Redux's SPU runs on its own thread, paced by wall-clock time against the audio
output (`SPU::impl::MainThread`, `src/spu/spu.cc`), not by the emulated clock. The
voice table at `0x801CDB4C` differs between two runs at the same vsync. The likely
reading, not yet traced instruction by instruction, is that the game's sound driver
reads SPU state, and its per-frame cost moves with what it finds. When a frame
crosses a vsync the adaptive frame step `*(0x1F800393)` moves a vsync early, and the
frames after it shift.

Two windowed runs of one cast at 1x can therefore differ in half their frames, and
two headless runs by the same amount. What holds across runs of either kind: the
action-state and module-phase path, the HP columns, the sound cue ids, the number of
game frames to within one, and most frames compared at the same game frame (the
`frame` column). So compare recordings on those, and show that a difference is more
than the noise of two runs of the same kind before believing it.

The shift grows with the speed. `Scaler` above 100 is not a free fast-forward: at 2x
to 4x a cast that holds byte-identical at 1x shifts in about one run out of three.
Making the process's whole monotonic clock run fast with an `LD_PRELOAD` shim, which
keeps the SPU's ratio to the emulated clock at 1, lowers that and does not remove it.
A recording that would not differ needs the SPU stepped from the emulated clock,
which is a change to the emulator.

A headless **cold boot** (`LEGAIA_NO_SSTATE=1`) runs windowed on a private X
server (`xvfb-run -a`) instead of under `-no-ui`. With no GL context, the
software GPU's vblank (`SoftGPU::updateDisplay`, `src/gpu/soft/gpu.cc`) calls
`glClearColor` through a null pointer whenever the guest has the display
disabled, which the game does during its init; the emulator segfaults a few
frames into the boot. A save state resumes with the display on and never takes
that branch, so state-loading runs keep `-no-ui`.

`--turbo` is `--headless` with the disc in memory and the scaler at
`LEGAIA_SCALER` (default `2000`). It is for **making states**, where any valid run of
the game is as good as another: a door hop or a harvest. Never for a recording that
gets compared.

### The debugger core pauses itself

Under `-debugger`, a read of unmapped memory pauses the emulator
(`Memory::read8`, `src/core/psxmem.cc`) after returning the same `0xFF` the
recompiler returns, and nothing resumes it. A probe that writes a game's action
queue can send it there. [`autorun_cast_sequence.lua`](../../../scripts/pcsx-redux/autorun_cast_sequence.lua)
resumes on `ExecutionFlow::Pause` and logs it; another breakpoint probe doing the
same hangs at 0% CPU until its timeout.
