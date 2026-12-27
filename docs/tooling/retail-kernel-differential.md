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
| [The cast walks and the band shadow](retail-kernel-differential/cast-walks.md) | Whole cast modules run pass by pass, with an engine world stepped beside each. |
| [The drive poll and host-owned summon arms](retail-kernel-differential/cast-walks-host.md) | How the summon walk stands in for the CD drive, the host's half of a summon, and the seeds. |
| [The tick-body walk and frame steps above 1](retail-kernel-differential/frame-steps.md) | The walk over the summons' tick bodies, and the rules for battle frames longer than one vsync. |
| [Findings: battle rules](retail-kernel-differential/findings-battle.md) | Stats, rewards, the round, hits, the action state machine, status, items in battle, arts and the command menu. |
| [Findings: casts, effects and battle drawing](retail-kernel-differential/findings-battle-arms.md) | The cast kernel, single cast arms, projectiles, the effect pool, the weapon trail and the battle transition. |
| [Findings: cues, records and cameras](retail-kernel-differential/findings-cues.md) | Battle sound cues, the records page, the battle cameras, and the field's camera and fades. |
| [Findings: field movement, scripts and actors](retail-kernel-differential/findings-field-menu.md) | The walk step, triggers, object spawns, the field VM, the motion and move VMs, fog and the world map. |
| [Findings: menus, windows and shops](retail-kernel-differential/findings-screens.md) | The bag, the Items, Equip, Status and Magic screens, the window and list kernels and the shops. |
| [Findings: text, saves and the front end](retail-kernel-differential/findings-late.md) | The dialog pager, text measure, the naming screen, saves, the card screens, logos and the developer menu. |
| [Findings: minigames](retail-kernel-differential/findings-minigames.md) | The slot machine, Baka Fighter, the dance hall, fishing, the Muscle Dome and the tile board. |
| [Findings: loading and scene set-up](retail-kernel-differential/findings-loaders.md) | Battle init, the battle's loaders, the MAN installer, the asset dispatcher and the CD layer. |
| [Findings: sound, rendering and system](retail-kernel-differential/findings-frameless.md) | The sound driver, sound effects, projection and meshes, movies and the pad. |
| [Findings: the mutation sample](retail-kernel-differential/findings-mutation.md) | How a mutation sample finds arms that no test compares, and what it led to. |

### Common causes of a difference

Most defects that the runs found fall under one of these causes.

| Cause | Examples |
|---|---|
| A word read from one of its two halves | [The status word](retail-kernel-differential/findings-battle.md#two-halves-of-the-status-word) |
| A `rand()` drawn in another order, or not at all | Level-ups before drops, a fallen actor's initiative, the [cast arms](retail-kernel-differential/findings-battle-arms.md#order-of-the-random-draws), battle init |
| Rounding | The [bearing](retail-kernel-differential/findings-field-menu.md#bearing)'s truncated table, shifts that floor in the [battle transition](retail-kernel-differential/findings-battle-arms.md#battle-transition), the [anim cursor](retail-kernel-differential/findings-battle.md#anim-cursor) |
| Integer width | Halfwords that wrap (Spirit fill, strip width, the [camera mover](retail-kernel-differential/findings-cues.md#scripted-camera-mover)'s progress), signed operands read unsigned |
| A division with no guard | The formation roll, the [after-images](retail-kernel-differential/findings-battle-arms.md#after-images), the [fade loader](retail-kernel-differential/findings-cues.md#fade-actor) |
| Retail's seven seats against the port's compacted slots | [Separation](retail-kernel-differential/findings-battle.md#separation), the anim-rate restore, the round sweep |
| A seat tested on HP where retail tests its colour word | Separation, the [cast camera](retail-kernel-differential/findings-cues.md#cast-camera)'s group aim |
| A port that nothing called | The bag's window selector, the cursor auto-repeat, the level-up jitter, Baka Fighter's bonus tables |
| Work done on every tick that retail does once a pass | The [larger frame steps](retail-kernel-differential/frame-steps.md#rules-for-a-pass-longer-than-one-tick) |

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

`psx_retail_exec::gte` implements coprocessor 2: both register files with their
special read and write behaviour (halfword sign and zero extension, the `SXYP` push,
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
`gte_capture` replays the GTE register files in the PCSX-Redux state library.
Some states still have both the inputs and the outputs of an `RTPS` / `RTPT` (the
vertices in `V0..V2`) or of an `NCLIP` / `AVSZ` (its FIFOs). Running the command
again from those inputs gives the captured outputs, projection and divide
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
records each jump to one in the ledger, so a test that runs the dispatcher
can declare the leaf it reaches and the declaration is checked like any other.
`Cpu::probe` observes any instruction without replacing it. The probe sees the
registers, memory and GTE as they are before it runs, so a test can read
what a routine passes to the projector (`shatter_draw` reads the vertices at the
shatter renderer's `RTPT`).

## How to add a routine

1. Read the disassembly and find what it reads and writes. Seed those bytes with
   values that occur in the game, including the limits and the empty cases.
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

