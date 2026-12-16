# The retail kernel differential

The retail kernel differential tests whether a Rust port computes the same result
as the original routine. It runs both on the same inputs and compares what they
wrote. A *kernel* is a Rust function that ports one rule of the game.

The original routine runs in `crates/retail-exec`, a user-mode R3000 interpreter. A test
loads `SCUS_942.54` and any overlay from the user's disc, writes generated inputs into RAM,
and calls the routine. It then compares the memory that the routine wrote with the output of
the Rust kernel. The result does not depend on decompiled C or on anyone's reading of the
code.

The other checks cover different questions:

| Check | Question |
|---|---|
| [`port-catalog.py`](port-catalog.md) | Does a `// PORT:` routine have a tag and a caller? |
| [`check-port-provenance.py`](port-provenance.md) | Does the address name the right routine? |
| [Retail comparison corpus](retail-compare.md) | Is the result right in the situations that a save state shows? |

No Sony bytes are committed, and the tests skip without `LEGAIA_DISC_BIN`. [The
verification ladder](verification-ladder.md) describes the limits of this check.

```bash
cargo test -p psx-retail-exec --profile dev-fast --test integration
```

The topic pages under `docs/tooling/retail-kernel-differential/`:

<a id="declaring-what-a-test-runs"></a>
<a id="branch-coverage"></a>
<a id="checked-arms"></a>
<a id="what-it-has-found"></a>
<a id="findings"></a>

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

A test runs a routine and whatever it calls. The interpreter has the integer
instructions, `hi` / `lo`, unaligned loads and stores, RAM and the scratchpad, every GTE
command that the hardware defines ([below](#the-gte)), and COP0 as far as `mfc0` / `mtc0`
as register moves and `rfe` as the status-stack pop. In a differential test's call, any
other COP0 operation, a `syscall` or an undefined GTE command stops with
`Stop::Unsupported`.

A run resumed from a save state (the [frame runner](retail-frame-cost.md), the [execution
census](execution-census.md)) can also take a `syscall` (`Cpu::syscall_exceptions`) and the
vblank, CD and modelled DMA interrupts (`Cpu::vblank_irq`) through the exception vector
`0x80000080` into the kernel that the state holds, writing `EPC`, `Cause` and `SR` as the
CPU does.

| Control | Effect |
|---|---|
| `Cpu::hook` | Replaces a call. `rand()` is scripted this way, so that both sides draw one stream |
| `Cpu::calls` | Records the calls made, so that a test can check which arm it reached |
| `Cpu::hardware_zero_div` | Runs a `div` by zero as the chip does, for a routine with no `break` guard |
| `Cpu::watched`, `Cpu::probe` | Names an entry reached by a jump; observes an instruction ([below](#leaves-reached-by-a-jump)) |

### The GTE

`psx_retail_exec::gte` is the coprocessor 2: both register files with their
read and write quirks (halfword sign and zero extension, the `SXYP` push,
`IRGB` / `ORGB`, `LZCS` / `LZCR`, `H` reading back sign-extended), every
command, the 44-bit `MAC1..3` accumulator with its per-step overflow flags,
the `FLAG` saturation bits with bit 31 over `30..23` and `18..13`, the UNR
divider and the MVMVA far-colour bug. It is written from the hardware
documentation (nocash's psx-spx) and not from the engine's GTE, so that the two
do not share a defect that a differential would miss. A test seeds and reads it as
`Cpu::gte`; `Cpu::gte_ops` counts the commands a call ran.

The interpreter's GTE is itself tested in two ways. Unit tests check values worked out by
hand from the specification (the divider's table and quotients, projection, saturation,
the MVMVA bug).
`gte_capture` replays the GTE register files in the PCSX-Redux state library:
where a state's outputs are an `RTPS` / `RTPT` of the vertices still in
`V0..V2`, or an `NCLIP` / `AVSZ` of its FIFOs, re-running the command from the
state's own inputs lands on the captured outputs, projection and divide
included. The state comes from the emulator's GTE and not from a
console, so this compares two implementations of the same documentation.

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
`jr`) does not appear as a `Cpu::call` entry. `Cpu::watched` names such entries: the run
notes each landing on one in the ledger, so a test that drives the dispatcher
can declare the leaf it reaches and the declaration is checked like any other.
`Cpu::probe` observes any instruction without replacing it: the probe sees the
registers, memory and GTE as they stand before it runs, so a test can read
what a routine passes to the projector (`shatter_draw` reads the vertices at the
shatter renderer's `RTPT`).

## How to add a routine

1. Read the disassembly and find what it reads and writes. Seed those bytes with
   the shapes a game reaches, including the caps and the empty cases.
2. Compare whole regions of memory. A field-by-field comparison misses a write that
   the port does not have.
3. Assert that the run reached the arms the test is for, so that the test cannot pass
   without running them after a change of the seed.
4. Open the test with its declaration, `differential!(scus(VA))` or
   `differential!(prot(ENTRY, VA))`, naming every routine it compares
   ([below](retail-kernel-differential/declaring.md)). A test with no
   declaration fails the coverage gate.
5. When the test needs a `World` step that is not public, expose it beside the
   arm it drives: a `#[cfg(feature = "test-drivers")] impl World { pub fn ... }`
   block in that arm's own module, not a new method on the shared
   `world::arm_drivers` / `world::field_test_drivers` / `world::test_drivers`
   traits. Those traits are closed to new methods, so tests for different arms
   never edit the same file.

