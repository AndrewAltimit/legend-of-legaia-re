# The retail kernel differential

The retail kernel differential tests whether a Rust port computes the same result
as the original routine. It runs both on the same inputs and compares what they
wrote.

`crates/retail-exec` is a user-mode R3000 interpreter. Its disc-gated tests load `SCUS_942.54` and any overlay off the
user's disc, seed RAM with generated inputs, call the routine, and compare what
it wrote with what the Rust kernel produces. The comparison does not depend on decompiled C or on anyone's reading of the
code. The other checks cover different questions: `port-catalog.py` shows whether a
`// PORT:` routine has a tag and a caller,
[`check-port-provenance.py`](port-provenance.md) whether the address names the right
routine, and the retail-compare corpus whether the result is right in the situations
that a save state shows. No Sony bytes are committed; without
`LEGAIA_DISC_BIN` the tests skip. [The verification ladder](verification-ladder.md) describes its place among the checks
and its limits.

```bash
cargo test -p psx-retail-exec --profile dev-fast --test integration
```

The topic pages under `docs/tooling/retail-kernel-differential/`:

| Page | Covers |
|---|---|
| [Declaring what a test runs](retail-kernel-differential/declaring.md) | The declarations each test makes, what they may name and what reads them. |
| [Branch coverage and checked arms](retail-kernel-differential/coverage.md) | How much of a routine the suite runs and which taken directions a comparison sees. |
| [Findings: battle kernels](retail-kernel-differential/findings-battle.md) | Stats, hits, the round, the bag, the action state machine, casts, Auto and the field VM. |
| [Findings: minigames, shops and menus](retail-kernel-differential/findings-minigames.md) | The slot machine, Baka Fighter, the dance hall, fishing, the Muscle Dome, the shop and the pager. |
| [Findings: field, menu and motion kernels](retail-kernel-differential/findings-field-menu.md) | The bearing, the Use list, the floor sampler, the turn picker, the motion VMs, the walk-on dispatcher and the object sweep. |
| [Findings: cues, records and the field camera](retail-kernel-differential/findings-cues.md) | The battle cue router, the records page, counters, the follow camera, fades and the field VM's stores. |
| [The cast walks and the band shadow](retail-kernel-differential/cast-walks.md) | The GTE kernels, the cast stages, the capture cameras and the band shadows. |
| [The drive poll and host-owned summon arms](retail-kernel-differential/cast-walks-host.md) | The drive poll, the summon arms the host owns and the images the walk does not run. |
| [The tick-body walk and frame steps above 1](retail-kernel-differential/frame-steps.md) | The tick-body walk and both walks run at frame steps above 1. |
| [Findings: spawned records, frameless kernels and the sound tier](retail-kernel-differential/findings-frameless.md) | The spawned records, the battle side's frameless kernels, the sound driver's per-frame tier and the mesh builder. |
| [Findings: battle arms, the move VM and effects](retail-kernel-differential/findings-battle-arms.md) | Battle routines run arm by arm, the projectile, the move VM, the effect pool, the trail, the intro seeders and the crop. |
| [Findings: menu screens, HUDs and the player tick](retail-kernel-differential/findings-screens.md) | The menu sub-screens, minigame HUDs, system leaves, the streak ribbon, the pause painters and the player tick. |
| [Findings: battle init, assets and text](retail-kernel-differential/findings-loaders.md) | Battle init, the card-load seat, the asset dispatcher, CD plumbing, the actor bind, text, the dance lesson and the contest hub. |
| [Findings: streams, swaps, meshes and lists](retail-kernel-differential/findings-late.md) | The equipment selector, the BGM swap, the logo sequencer, the party mesh, the Items screens, scene packets and the list kernel. |
| [Findings: the mutation sample](retail-kernel-differential/findings-mutation.md) | What a mutation sample of the checked arms found, and the arms it led to. |

## What it can run

Integer instructions, `hi` / `lo`, unaligned loads and stores, RAM and the
scratchpad. `Cpu::hardware_zero_div` runs a `div` by zero as the chip does, for a
routine with no `break` guard, where that result is what ships. The GTE runs
every command the hardware defines ([below](#the-gte)). COP0 carries `mfc0` /
`mtc0` as register moves and `rfe` as the status-stack pop. In a differential
test's call any other COP0 operation, a `syscall` or an undefined GTE command
stops with `Stop::Unsupported`. A run resumed from a save state (the
[frame runner](retail-frame-cost.md), the [execution census](execution-census.md))
can also take a `syscall` (`Cpu::syscall_exceptions`) and the vblank, CD and modelled
DMA interrupts (`Cpu::vblank_irq`) through the exception vector `0x80000080` into
the kernel the state holds, writing `EPC`, `Cause` and `SR` as the CPU does. A call can be
replaced with a `Cpu::hook`, which is how `rand()` is scripted so both sides
draw one stream. `Cpu::calls` records the calls made, which is how a test proves
it reached the arm it claims.

### The GTE

`psx_retail_exec::gte` is the coprocessor 2: both register files with their
read and write quirks (halfword sign and zero extension, the `SXYP` push,
`IRGB` / `ORGB`, `LZCS` / `LZCR`, `H` reading back sign-extended), every
command, the 44-bit `MAC1..3` accumulator with its per-step overflow flags,
the `FLAG` saturation bits with bit 31 over `30..23` and `18..13`, the UNR
divider and the MVMVA far-colour bug. It is written from the hardware
documentation (nocash's psx-spx), not from the engine's GTE, so a defect the
two shared could not cancel in a differential. A test seeds and reads it as
`Cpu::gte`; `Cpu::gte_ops` counts the commands a call ran.

Its own evidence is twofold. Unit tests pin spec values worked by hand
(the divider's table and quotients, projection, saturation, the MVMVA bug).
`gte_capture` replays the GTE register files in the PCSX-Redux state library:
where a state's outputs are an `RTPS` / `RTPT` of the vertices still in
`V0..V2`, or an `NCLIP` / `AVSZ` of its FIFOs, re-running the command from the
state's own inputs lands on the captured outputs, projection and divide
included. That is the emulator's GTE, not silicon, so it checks the
interpreter against a second implementation of the same documentation.

`gte_engine` runs the engine's GTE against it with no disc. The live
perspective divide `gte_divide` matches over every `SZ`, and the light-source
rows' `field_light::nccs` matches `NCCS` on random matrices, colours and
normals. The register-file `render_kernels::gte::Gte` matches on `NCLIP`,
`AVSZ3` / `AVSZ4`, `SQR`, `OP` and `MVMVA`; its `RTPS` / `RTPT` keep the
struct's own q19.12 scale and its colour ops do not follow the hardware's MAC,
IR and FIFO steps, which the test reports. Only the `gte-replay` tool runs
that struct.

### Leaves reached by a jump

A dispatcher's table-driven leaf (`FUN_80043390`'s handler banks, entered by
`jr`) is never a `Cpu::call` entry. `Cpu::watched` names such entries: the run
notes each landing on one in the ledger, so a test that drives the dispatcher
can declare the leaf it reaches and the declaration is checked like any other.
`Cpu::probe` observes any instruction without replacing it: the probe sees the
registers, memory and GTE as they stand before it runs, which is how a test reads
what a routine hands the projector (`shatter_draw` reads the vertices at the
shatter renderer's `RTPT`).

## How to add a routine

1. Read the disassembly and find what it reads and writes. Seed those bytes with
   the shapes a game reaches, including the caps and the empty cases.
2. Compare whole regions rather than chosen fields. A write the port does not
   know about is exactly what this is for, and a field-by-field test cannot see
   one.
3. Assert the run reached the interesting arms, so a seed change cannot leave
   the test passing on nothing.
4. Open the test with its declaration, `differential!(scus(VA))` or
   `differential!(prot(ENTRY, VA))`, naming every routine it compares
   ([below](#declaring-what-a-test-runs)). A test with no declaration fails
   the coverage gate.
5. When the test needs a `World` step that is not public, expose it beside the
   arm it drives: a `#[cfg(feature = "test-drivers")] impl World { pub fn ... }`
   block in that arm's own module, not a new method on the shared
   `world::arm_drivers` / `world::field_test_drivers` / `world::test_drivers`
   traits. Those traits are closed to new methods, so tests for different arms
   never edit the same file.

## Declaring what a test runs

- [Kernel differential: declaring what a test runs](retail-kernel-differential/declaring.md) - the declarations each test makes, what they may name and what reads them.

## Branch coverage

- [Kernel differential: branch coverage and checked arms](retail-kernel-differential/coverage.md) - how much of a routine the suite runs and which taken directions a comparison sees.

## Checked arms

- [Kernel differential: branch coverage and checked arms](retail-kernel-differential/coverage.md) - how much of a routine the suite runs and which taken directions a comparison sees.

<a id="what-it-has-found"></a>

## Findings

The findings are grouped by area; each states what the differential compared and what it found.

- [Kernel differential findings: battle kernels](retail-kernel-differential/findings-battle.md) - stats, hits, the round, the bag, the action state machine, casts, Auto and the field VM.
- [Kernel differential findings: minigames, shops and menus](retail-kernel-differential/findings-minigames.md) - the slot machine, Baka Fighter, the dance hall, fishing, the Muscle Dome, the shop and the pager.
- [Kernel differential findings: field, menu and motion kernels](retail-kernel-differential/findings-field-menu.md) - the bearing, the Use list, the floor sampler, the turn picker, the motion VMs, the walk-on dispatcher and the object sweep.
- [Kernel differential findings: cues, records and the field camera](retail-kernel-differential/findings-cues.md) - the battle cue router, the records page, counters, the follow camera, fades and the field VM's stores.
- [Kernel differential: the cast walks and the band shadow](retail-kernel-differential/cast-walks.md) - the GTE kernels, the cast stages, the capture cameras and the band shadows.
- [Kernel differential: the drive poll and host-owned summon arms](retail-kernel-differential/cast-walks-host.md) - the drive poll, the summon arms the host owns and the images the walk does not run.
- [Kernel differential: the tick-body walk and frame steps above 1](retail-kernel-differential/frame-steps.md) - the tick-body walk and both walks run at frame steps above 1.
- [Kernel differential findings: spawned records, frameless kernels and the sound tier](retail-kernel-differential/findings-frameless.md) - the spawned records, the battle side's frameless kernels, the sound driver's per-frame tier and the mesh builder.
- [Kernel differential findings: battle arms, the move VM and effects](retail-kernel-differential/findings-battle-arms.md) - battle routines run arm by arm, the projectile, the move VM, the effect pool, the trail, the intro seeders and the crop.
- [Kernel differential findings: menu screens, HUDs and the player tick](retail-kernel-differential/findings-screens.md) - the menu sub-screens, minigame HUDs, system leaves, the streak ribbon, the pause painters and the player tick.
- [Kernel differential findings: battle init, assets and text](retail-kernel-differential/findings-loaders.md) - battle init, the card-load seat, the asset dispatcher, CD plumbing, the actor bind, text, the dance lesson and the contest hub.
- [Kernel differential findings: streams, swaps, meshes and lists](retail-kernel-differential/findings-late.md) - the equipment selector, the BGM swap, the logo sequencer, the party mesh, the Items screens, scene packets and the list kernel.
- [Kernel differential findings: the mutation sample](retail-kernel-differential/findings-mutation.md) - what a mutation sample of the checked arms found, and the arms it led to.

