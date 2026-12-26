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

The `<TITLE_ID>` is the disc's product code (`SCUS94254` for the USA release). PCSX-Redux writes
one file per quicksave slot when the assigned F-key is pressed. Each probe's documentation says
which game state its save has to be in.

The environment variables `PCSX_REDUX`, `LEGAIA_BIOS`, `LEGAIA_SSTATE` and `LEGAIA_ISO` override
these paths. The repository does not contain the emulator, the BIOS or the disc.

### Two `.sstate` shapes - gzipped and bare

A `.sstate` holds PCSX-Redux's protobuf state either gzipped or bare. Quicksave slots are gzipped.
States that a Lua probe writes are not: they start with the bare protobuf `0a 1b 0a 17 "PCSX"` and
are about 19 MB, like every `captures/**/snap_*.sstate` and `autosave_*.sstate` in this
repository.

A reader that assumes gzip fails on the second kind with `invalid gzip header`, which looks like a
corrupt state; more than half of the corpus is of that kind. `psx_pcsx_redux::SaveState` checks
for the `1f 8b` magic and opens both.

### A `.sstate` carries the scratchpad too

A `.sstate` also holds the scratchpad, as a Mednafen state does in `ScratchRAM.data8`. The state's
`Memory` message has a fourth field beside RAM / ROM / EXP1: a 64 KiB `hardware` blob bound to the
buffer that `PCSX.getScratchPtr()` gives a probe. The scratchpad is at offset `0x000..0x3FF` of
it.

`psx_pcsx_redux::SaveState` exposes only `main_ram()`, so reading the scratchpad needs a live
probe or a new accessor. The layout can be confirmed without a decoder. Take a scratchpad word
with a known value (for example the field-env pointer that a probe read at `0x1F8003EC`), search
the raw state for it, and check that `hit - 0x3EC` starts a 64 KiB run whose first `0x400` bytes
are dense and whose other `0xFC00` are almost all zero. On a `teien` field-run state this finds
one blob, and `+0x3E8` in it holds the visible-tile window that the live probe logged.

### Save-state library (immutable backups)

PCSX-Redux quicksave slots (`<TITLE_ID>.sstate<N>`) and mednafen `mc{N}` cards are overwritten by
the next save. Back up a state that findings depend on into a library where the file name is its
fingerprint:

```
scripts/manage-states.py backup pcsx-redux ~/Tools/pcsx-redux/SCUS94254.sstate6 \
    --label field_walled_collision_pin
scripts/manage-states.py library          # list what's backed up + catalogue status
scripts/manage-states.py library --audit  # scenario-centric: emulator-aware catalogue
                                          # status + PCSX-probe-usability + orphan/missing gaps
```

`library --audit` goes through every manifest scenario and reports whether its state is kept:
CATALOGED (and for which emulator), EPHEMERAL-ONLY (a live slot that was never backed up),
BACKUP-MISSING (a recorded fingerprint without its file) or NO-SAVE (a phase marker only). It also
shows which scenarios a PCSX-Redux probe can use. A state with only a mednafen backup is
catalogued but cannot be loaded by `run_probe.sh`.

`backup` copies the file to `saves/library/<emulator>/<sha256>.<ext>`
(immutable; the sha256 is the filename, so it never collides or gets
overwritten) and records the fingerprint on the named `scripts/scenarios.toml`
scenario as `backup_fingerprint`. The library directory is gitignored (it holds
Sony game RAM); the committed pointer is the manifest's `backup_fingerprint`
field. When a scenario has one, both `scripts/manage-states.py` and
`run_probe.sh --scenario` resolve the library copy in preference to the live
slot - so probes keep working after you've saved over the original slot. From a
git worktree, which has no library of its own, `run_probe.sh` looks in the main
checkout's next. See the field schema + workflow at the top of
[`scripts/scenarios.toml`](../../../scripts/scenarios.toml).

## The harness

[`scripts/pcsx-redux/run_probe.sh`](../../../scripts/pcsx-redux/run_probe.sh) starts every probe.
The Lua script to run is given with `LEGAIA_LUA`:

```bash
LEGAIA_SSTATE=$HOME/Tools/pcsx-redux/<your-saved-state>.sstate \
LEGAIA_LUA=scripts/pcsx-redux/autorun_world_map_fog_probe.lua \
LEGAIA_OUT=/tmp/fog_probe.csv \
LEGAIA_FRAMES=600 \
    bash scripts/pcsx-redux/run_probe.sh
```

The wrapper:

1. Checks that the emulator, BIOS, save state and Lua file exist.
2. Stages the disc. It links the `--iso` image as `disc.bin` in a private temporary directory and
   gives the emulator that path. PCSX-Redux's `PPF::load` (`src/cdrom/ppf.cc`) applies any `.ppf`
   with the image's name beside it and logs only `[+ppf]`, and the randomizer CLI writes its
   `.ppf` beside its input disc by default, so without staging a probe that names the retail path
   could run a patched game. A patch is applied only through `--ppf PATH` (staged as `disc.ppf`).
   The banner names the source image and any `.ppf` that was left out, and the runner warns if the
   log still shows `[+ppf]` without `--ppf`.
3. Starts PCSX-Redux with `-interpreter -debugger -run -bios <SCPH> -iso <bin> -dofile <lua>
   -stdout` and writes the emulator log to `pcsx.log` in the run's output directory, or to
   `logs/pcsx_<probe-stem>.log` when `LEGAIA_OUT` names a single output file. `--log PATH`
   overrides both.
4. On exit, prints the CSV row count and the probe's own `=== probe hits ===` banner from the log,
   as a `=== probe summary ===` block.

The `-stdout` flag is what makes the autorun's `PCSX.log(...)`
calls visible to the parent shell.

If `luajit` is installed, the runner first compiles the probe with `luajit -bl`. It stops the
emulator if the log shows that the probe failed to load. Lua's cap of 60
upvalues per function is the usual cause, and without these a probe that does
not compile idles in the emulator until whatever timeout wraps the run.

## Headless runs

`--headless` runs the emulator with `-no-ui`: no window and no display, the Null
audio backend, a private profile, and private copies of the memory cards. It keeps
the 1x pace and the guest timing of a windowed run, so it is the default for
[`cast-sequence.py`](../cast-sequence-oracle.md) (`--window` asks for the window).
Several run side by side with no display lock. A run that has to write to a memory card must
name the card with `LEGAIA_MCD1`. A shared card still needs the shared lock.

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

<a id="a-recording-is-not-byte-repeatable-at-any-speed"></a>

### Repeatability of a recording

Two recordings of the same run are not byte-identical at any speed. PCSX-Redux's SPU runs on its
own thread, paced by wall-clock time against the audio output (`SPU::impl::MainThread`,
`src/spu/spu.cc`), so the voice table at `0x801CDB4C` differs between two runs at the same vsync.
The likely cause of the rest, not yet traced instruction by instruction, is that the game's sound
driver reads SPU state and its cost per frame depends on what it finds. When a frame crosses a
vsync, the adaptive frame step `*(0x1F800393)` moves a vsync early and the later frames shift.

Two windowed runs of one cast at 1x can therefore differ in half their frames, and so can two
headless runs. These stay the same across runs: the path of action states and module phases, the
HP columns, the sound cue ids, the number of game frames to within one, and most frames when
compared at the same game frame (the `frame` column). Compare recordings on those, and check that
a difference is larger than the one between two runs of the same kind.

The shift grows with speed. At a `Scaler` of 2x to 4x, a cast that is byte-identical at 1x shifts
in about one run out of three. Speeding up the process's whole monotonic clock with an
`LD_PRELOAD` shim, which keeps the SPU's ratio to the emulated clock at 1, reduces this and does
not remove it. Removing it would need an SPU that is stepped from the emulated clock, which is a
change to the emulator.

### Cold boots and fast runs

A headless cold boot (`LEGAIA_NO_SSTATE=1`) runs windowed on a private X server (`xvfb-run -a`)
instead of under `-no-ui`. Without a GL context, the software GPU's vblank
(`SoftGPU::updateDisplay`, `src/gpu/soft/gpu.cc`) calls `glClearColor` through a null pointer
whenever the display is disabled, which the game does during its init, and the emulator crashes a
few frames into the boot. A save state resumes with the display on and is not affected.

`--turbo` is `--headless` with the disc in memory and the scaler at `LEGAIA_SCALER` (default
`2000`). Use it only to make states, where any valid run of the game will do (a door hop or a
harvest), and never for a recording that is compared.

<a id="the-debugger-core-pauses-itself"></a>

### Pauses under the debugger

Under `-debugger`, a read of unmapped memory pauses the emulator (`Memory::read8`,
`src/core/psxmem.cc`) after returning the same `0xFF` as the recompiler, and nothing resumes it. A
probe that writes a game's action queue can cause this, and then hangs at 0% CPU until its
timeout. [`autorun_cast_sequence.lua`](../../../scripts/pcsx-redux/autorun_cast_sequence.lua)
resumes on `ExecutionFlow::Pause` and logs it.
