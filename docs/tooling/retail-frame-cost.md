# Retail frame cost

`retail-exec` (the crate `crates/retail-exec`) measures what a frame of the original game costs in
CPU time, broken down by routine and by unit of work (a primitive, an actor, a fog record). The
port's frame-cost models are built from these figures: they decide how many vertical blanks a game
frame takes, and so how fast the game runs in a busy scene.

It runs retail's code in an interpreter and prices it on PCSX-Redux's clock, the scale on which
every PCSX-Redux film and frame-time ring in the library is measured. A routine reports its
instructions and its data accesses by region, and `2 * instructions + accesses` is what the
emulator charges for it. The `frame-cost` runner resumes a library state and prices each pass of
the next frames that way, with the arguments, camera, lists and scratchpad that retail hands them.
Its figures match the emulator's own profile of the same frame to the cycle.

```bash
cargo build --release -p psx-retail-exec
./target/release/retail-exec frame-cost --scenario son_field_door_hop --frames 4
./target/release/retail-exec frame-cost --scenario jou_field_card_walk --frames 1 --calls
./target/release/retail-exec frame-cost --state path/to.sstate --csv --funcs 80043390,8003D2C4
```

| Command | Prints |
|---|---|
| `frame-cost` | [each pass of the next frames](#the-frame-runner) |
| `field-units`, `actor-units` | [cost per repeated unit](#per-unit-costs) of a field frame, or of one actor |
| `actor-draws`, `actor-ticks` | every entry of the render lists or tick lists, with its cost |
| `marks --pcs A,B,..` | the frame's cycle count each time the program counter reaches one of the addresses |
| `ot-dump` | every primitive the frame linked, in draw order: bucket, command, semi-transparency and ABR, vertices |
| `battle-cost --mode ...` | [a battle frame by unit](#battle-frames-by-unit) |
| `first-passes` | when retail's first game frames open after a save |

Costs are in cycles or in hblanks, the time of one scanline (`33868800 / 60 / 263` cycles,
`PCSX_CYCLES_PER_HBLANK`). The frame pacer's ring counts in hblanks.

## What PCSX-Redux charges

| Work | Cycles | Where in PCSX-Redux |
|---|---|---|
| An instruction | `2` | `Emulator::BIAS` added in `InterpretedCPU::execBlock` (`src/core/psxinterpreter.cc`) |
| A data load or store (`lb` .. `lw`, `lwl`, `lwr`, `sb`, `sh`, `sw`) | `1` | `Memory::read8/16/32` with `ReadType::Data` and `write8/16/32` (`src/core/psxmem.cc`) |
| `swl`, `swr` | `2` | a `read32` then a `write32` (`psxSWL` / `psxSWR`) |
| `lwc2`, `swc2` | `1` | `GTE::LWC2` / `SWC2` go through `read32` / `write32` (`src/core/gte-transfer.cc`) |
| An instruction fetch | `0` | `readICache` reads with `ReadType::Instr` |
| A GTE command, a GPU primitive | `0` | no cycle accounting in `gte-instructions.cc`; the soft GPU draws at once |

The access charge is the same in every region: RAM, the scratchpad, the I/O registers and the BIOS
ROM all cost one. `Cpu::accesses` still keeps them apart (`ram`, `scratch`, `io`, `bios`, `other`)
for a timing model that does distinguish them.

The interpreter's calls for pricing:

- `Cpu::cost_pcsx()` is the last call's cycles; `Cpu::call_with_budget` raises
  the instruction budget for one call (a whole pass runs past the default).
- `Cpu::profile(va)` collects a routine's inclusive cost as the emulator profiler does: reaching
  `va` opens a call on the `ra` that it holds there, and reaching that address closes it.
  `Cpu::spent(va)` sums the calls, `Cpu::profile_log` lists each one, and `Cpu::profile_mark`
  takes a reading as each opens and closes.
- `Cpu::resume(pc, halt, n, budget)` continues from the point at which the state was saved until
  it reaches `halt` the `n`-th time.

### The recompiler's clock

PCSX-Redux's recompiler, on which the walk films are recorded, charges the same two cycles an instruction but not every access. A load or store whose base register the block being compiled knows as a constant goes to memory directly (`recompileLoad` and `recSW` in `src/core/DynaRec_aa64/instructions.cc`), with no charge.
A routine that reads globals through `lui` costs less there; a leaf that walks pointers costs the same. `retail-exec frame-cost --recompiler-clock` (also on `actor-draws` and `actor-ticks`) prices that core. The films were recorded on an arm64 host, so this is its arm64 recompiler; the x64 one has not been compared.

With the interrupts, the pad exchange and the GPU's DMA taken, the runner on this clock reads `546` frames of the film states a median of `1` hblank under the films' own ring, `371` of them within `1`. On the interpreter's clock the median is `4` over and `76` are within `1`. The last hblank is the same whether a frame spans zero, one or two vblanks, and its cause is not traced. Grade `capture`.

## The frame runner

`pcsx_state::PcsxState` reads a PCSX-Redux `.sstate` (protobuf, bare or gzipped): RAM, the 64 KiB
hardware blob (scratchpad, then the I/O window), the BIOS ROM, VRAM and the CPU, COP0 and GTE
register files. `frame_runner::FrameRunner` sets a CPU up from it and resumes it at its saved
`pc`. It runs the frame in progress out to the next entry of the field mode's per-frame handler
`0x80025EEC` (`FUN_8001698C`, `FUN_80016444(1)`, `FUN_80016B6C`), then one frame per `frame()`
call. Every library field state is saved inside a frame (mostly in mid decoration pass), so the
first whole frame is the one after the state, which is also the first frame that the emulator
profiles.

The master loop, the mode handler, the kernel's syscalls (taken through the exception vector,
`Cpu::syscall_exceptions`) and libgpu all run as retail runs them, so each pass sees the camera,
lists and packet cursor that its own frame built. Only the I/O window is a stand-in:

| Register | Behaviour |
|---|---|
| `GPUSTAT` `0x1F801814` | the saved status with bits 26..28 set: the GPU always takes a command, a VRAM read and a DMA, as PCSX-Redux's free GPU does |
| DMA `0x1F801080..0x1F8010EF` | hold what is written; a transfer completes at once (CHCR's start and busy bits drop) |
| DMA channel 6 | `ClearOTagR`'s table written as the DMA writes it, so ordering-table walks are sound |
| `I_STAT` / `I_MASK` | live (a write to `I_STAT` acknowledges) |
| Root counter 1 `0x1F801110` | counts scanlines off the clock, so `VSync(1)` reads elapsed time |
| everything else | reads as saved, writes dropped |

VRAM is kept as data only. `LoadImage` and `MoveImage` write the state's VRAM and `StoreImage`
reads it back into RAM as each is entered, and each then runs on and is priced. A routine that
captures VRAM, such as the CLUT-cell cycler `FUN_80019D50`, therefore reads what retail reads on
every frame. Drawing never reaches VRAM.

### Interrupt options

| Option | Effect |
|---|---|
| none | No interrupt is taken. The vblank still counts (`Cpu::vblank_counter` adds one to libetc's counter `0x8007A894` each time the clock passes a vblank), so a `VSync` wait spins until its vblank as it does on the emulator |
| `--interrupts` (`FrameRunner::take_interrupts`) | Takes the vblank interrupt through the kernel that the state holds, as PCSX-Redux does (after a delay slot, with `SR` bits 0 and 10 set). The kernel's dispatch and libetc's callbacks run, and their time lands in the routine that they interrupt |
| `--pad-exchange` (`FrameRunner::answer_pad_exchange`) | Also charges the exchange with the controller once a blank ([the pad exchange](#the-pad-exchange)) |
| `--cd-ack <cycles>` (`battle-cost --mode irq`) | Answers the CD-ROM from `LEGAIA_DISC_BIN`, each command that long after it is written, and the SPU's transfers at once. A pass that waits out its own commands or a sound bank's install runs to its end |
| `--gpu-dma` | Also times the GPU's DMA channel ([below](#a-passs-window-and-its-interrupts)) |
| `--irqs` | With `--interrupts`, lists each interrupt a frame took: its `I_STAT` bits, where it landed and how long it ran |

With `--interrupts` alone the pad driver's verifier (`FUN_8006CFC8`, chained on the vblank)
returns `0` at once. The kernel then never runs its handler `FUN_8006D030`, whose SIO exchange
would wait on a port that nothing answers. That exchange is half of PCSX-Redux's blank: `12658`
cycles of its `24400..26200`.

### Output and options

Each row that the command prints is one routine over one frame: calls, instructions, accesses by
region, cycles, hblanks, and the primitives that it linked into the frame's ordering table
(`linked_primitives` at each call's return less at its entry: the chain that `DrawOTag` takes,
walked from `*(0x1F8003F4) + 4 * len - 4`).

| Option | Effect |
|---|---|
| `--calls` | lists every call |
| `--csv` | writes one row per routine per frame |
| `--funcs` | adds routines to price |
| `--watch name=ADDR:kind,...` | prints RAM words at each frame's end (a cabinet's state word, the step byte `0x1F800393`) |
| `--poke ADDR=VALUE` (or `*PTR+OFF=VALUE`, through the word at `PTR`) | writes a halfword once the state's frame in progress has run out, to try a change on a retail state. `--poke '*8007C364+42=1'` sends the player's model through the object-effect clip arm for every frame after |
| `--skip N` (`actor-draws`, `actor-ticks`) | lists the frame after `N` more whole frames, for a film whose change comes later than the first |

`remaining` prints the CPU time the frame in progress still has to run, from the state to its own
cost read (`0x800174CC`) with no interrupt taken. Two states inside one frame therefore show how
much of the time between them went to its own code.

`first-passes` resumes a state as the census does (vblank interrupt taken, the CD-ROM answered
from `LEGAIA_DISC_BIN`). It prints the state's frame phase and step beside the vblanks to each of
the next frame-handler entries, so it shows from the code where retail's first game frames open
after the save.

## Comparison with the emulator

[`autorun_field_frame_profile.lua`](../../scripts/pcsx-redux/autorun_field_frame_profile.lua) is
the emulator side. It writes the per-vsync `frame_profile.csv` and `calls.csv`, which lists every
call with the cycle counter at its entry (so calls group by game frame on the handler's entries)
and the time that each spent inside the exception handler on an interrupt. That time,
`irq_cycles`, comes from a breakpoint on the vector `0x80000080` with `Cause` code `0`, closed
when the run reaches the `EPC` that it saved. The runner reproduces `cycles - irq_cycles`.

On the first whole frame of `son_field_door_hop`, `stone_field_door_hop`, `jou_field_card_walk`,
`retona_field_card_boot` and `bubu2_field_door_hop` every pass but one matches the profile to the
cycle (hblanks, interrupts out):

| State | Decoration less ground | Ground | Actor draw | Tick | Fog walk |
|---|---:|---:|---:|---:|---:|
| `son_field_door_hop` | `337.9` | `22.3` | `206.9` | `11.9` | - |
| `stone_field_door_hop` | `256.9` | `309.6` | `68.2` | `15.9` | `10.9` |
| `jou_field_card_walk` | `120.0` | `150.6` | `212.9` | `111.6` | - |
| `retona_field_card_boot` | `299.4` | `47.2` | `57.2` | `20.2` | `14.2` |
| `bubu2_field_door_hop` | `202.4` | `120.2` | `199.8` | `44.6` | `11.0` |

The exception is `jou`'s tick passes, `0.7` hblanks (`0.6%`) under the profile. The cycler's own
calls inside them agree: `jou`'s seventeen sixteen-texel rows cost `10502..11145` cycles each on
both sides. On the New Game opening's `opstati` (a state played forward from `s1_newgame_field`),
the narrow strip `(0, 473, 320, 2)` and the wide one `(0, 476, 320, 34)` come to `73.7` and
`1171.0` hblanks, within `0.3%` of the profile. The frames that recolour rows that the frame
before captured and recoloured agree as well, because the runner keeps the VRAM.

Frames after the first differ slightly in the tick passes, by up to a few percent (`son`'s third
frame `11.9` hblanks against `13.0`), while the render passes stay on the profile. Taking the
vblank interrupt does not change this (`son` and `jou` tick alike either way), so something else
that the runner does not model advances what the ticks read. Candidates are the DMA and CD-ROM
interrupts and a DMA's busy window.

The tests need the disc and the library: `crates/retail-exec/tests/frame_cost.rs` (the five
states, every pass within `3%`) and `clut_cell.rs`'s
`the_clut_cell_writer_costs_what_pcsx_redux_measures` (each cycler call within `2%`; the `opstati`
case runs where the library holds its state).

## What the interrupts cost

A frame's measured time is its passes' work plus the interrupts that fall inside it. The runner
leaves the interrupts out by default, and they are a large, steady term on PCSX-Redux (hblanks a
vsync):

| Interrupt | Cost |
|---|---|
| vblank (the kernel's dispatch, libetc's callbacks, the pad exchange over SIO) | `11.4..12.2` (`24400..26200` cycles) on every vblank of these states |
| DMA and CD-ROM (`2081..4500` cycles each) | `0.6..3.8`, mean `2.3` |
| in all | `12.2..15.4` |

`son`'s frame driver, for example, spends `580.4` hblanks of work and `610` with them. A derived
model keeps the term apart from the per-pass work (`field_frame_units::VBLANK_INTERRUPT_CYCLES`,
`OTHER_INTERRUPT_CYCLES_PER_VSYNC`).

## Per-unit costs

`retail-exec field-units --scenario <label>` breaks the first whole frame's decoration pass,
ground emitter, actor render passes and fog records into the units that they repeat, each with its
count and the cycles it ran (`pass,unit,count,cycles,cycles_per_unit`). It times every loop
iteration between two arrivals at the loop's head, names the path that it took by the marks it
passed, and subtracts a nested routine's time from the iteration that called it
(`psx_retail_exec::field_units`, `PASSES` and `LEAVES`). What a pass spends outside its loops is
its per-call cost, so the units add up to the pass to the cycle.

The pooled means over ten library field states (`son`, `stone`, `jou`,
`retona`, `bubu2`, `kor3`, `uru`, `town01`, `doman`, `korb2`) are the table in
[`field_frame_units.rs`](../../crates/engine-core/src/world/field_frame_units.rs),
which the derived frame-cost model (the field default) prices with
([engine](../subsystems/engine/derived-frame-cost.md)). A path that does not depend on the data costs the same
on every state to the cycle; the rest vary by what the path computes:

| Unit | Cycles | hblanks | Engine count it needs |
|---|---:|---:|---|
| decoration call | `1622` | `0.76` | one a frame |
| decoration row | `24` | `0.011` | rows of the pass's window |
| decoration cell outside the walk box | `54` | `0.025` | window cells failing `0x1F800384..87` |
| decoration cell inside the box, no record | `99` | `0.046` | window cells inside the box |
| decoration cell with a record, not drawn | `130` | `0.061` | cells whose record fails `+0x12 & 4` or the reach test |
| decoration cell drawn | `503` | `0.234` | cells the gate draws (`ViewCells::decoration_visible`) |
| dispatcher draw | `200` | `0.093` | one per drawn mesh (decoration cell, placed mesh, model object) |
| dispatcher group | `71` | `0.033` | TMD groups of each drawn mesh |
| leaf group set-up | `40` / `46` | `0.019` / `0.021` | the same groups, tri / quad leaf |
| ground call | `129` | `0.060` | one a frame |
| ground row / window cell | `24` / `35` | `0.011` / `0.016` | the emitter's window, rows and cells |
| ground walk-visible cell | `282` | `0.131` | cells with `0x1000` |
| ... with the sort bit | `314` | `0.146` | those whose sorted path runs (`0x801F6FA0`) |
| ... dropped by the near test | `221` | `0.103` | those whose `(col, row + 1)` corner transforms nearer than `SZ 0x40` (`0x801F6F6C`) |
| actor list entry | `50..61` | `0.025` | every entry of the five lists |
| model actor | `148 + 1297` | `0.67` | each NPC / skinned actor drawn |
| model object | `919` / `1252` on the morph stage | `0.43` / `0.58` | each object of a drawn model; by its path `429`, `+400` blended, `+125..141` a non-zero posed angle ([engine](../subsystems/engine/derived-frame-cost.md)) |
| morph stage | `235..404` + `22` a vertex copied | `0.11..0.19` | each object of an actor whose `+0x10 & 0x1000` is up (`FUN_8001C604`), its vertices |
| morph vertex | `61` | `0.028` | each vertex of an armed lane's VDF records (`FUN_8005B038`), at any lane weight |
| placed actor | `1202` | `0.56` | each placed object drawn |
| placed mesh | `75` | `0.035` | each of its meshes |
| fog record | `635..677` | `0.30` | each live fog record |
| fog half-sheet | `149` culled / `233` kept | `0.069` / `0.109` | each half-sheet the walk emits |

### Primitives by leaf

A leaf is the routine that draws one kind of primitive. A primitive's cost depends on its leaf
(kind `flags >> 1`, and the bank) and on whether it is rejected or drawn. The colour word `+0x74`
picks the bank: a non-zero high byte selects the depth-cued leaves, and bit `0x40000000` the
off-screen test inside them.

| Pass | Leaves |
|---|---|
| decoration | depth-cued, with the test |
| models | opaque |
| placed actor | whichever its descriptor raises: a cull radius (`+0x1E`) sets the test bit, flags `0x800` bit `0x10000000` |

A primitive that the winding test rejects never reaches the off-screen test, so a mesh on the
tested bank averages `190..210` cycles a gouraud primitive where the opaque bank's is `104..152`:

| Leaf | Rejected (back face, near) | Off-screen rejected | Linked |
|---|---:|---:|---:|
| `k19` cued quad (gouraud textured) | `96` | `210` | `331` |
| `k18` cued tri | `81` | `248` | `281` |
| `k17` cued quad (flat textured) | `97` | `217` | `302` |
| `k15` / `k14` opaque gouraud quad / tri | `97` / `66` | - | `159` / `125` |
| `k19` / `k18` opaque gouraud textured quad / tri | `97` / `72` | - | `184` / `151` |
| `k13` / `k12` opaque flat quad / tri | `98` / `73` | - | `142` / `120` |

Every primitive of a drawn mesh is transformed (`RTPT`, then `NCLIP` against the dispatcher's
winding mask), so a mesh costs its whole primitive count and not only its visible part.
`son_field_door_hop`'s decoration pass transforms `2480` primitives in `92` drawn cells (`504`
`k17`, `736` `k18`, `1240` `k19`), rejects `1087` by winding and `1254` past an edge of the screen
(`FUN_80044798`), and links `139`. The engine's count of `2480` decoration primitives is therefore
retail's transformed count and not an overcount.

A derived model needs each draw's primitive count by leaf, and the share that faces the camera and
lands on screen. At the shares in these states, a decoration primitive costs `150..205` cycles
(`0.070..0.096` hblanks) and an actor primitive `115..168` (`0.054..0.078`). The model takes the
decoration share per primitive (`engine-core` `world::field_deco_outcomes`): each drawn cell's
mesh goes through the frame's camera and each primitive down its leaf's path, priced at that
path's row. On `conc3_ceremony_mist_pillar`, which rejects `224` of `240` kind-15 quads, the pass
prices `187` hblanks against the runner's `190`, where a pooled average gives `205`
([engine](../subsystems/engine/derived-frame-cost.md)).

### Table against measured passes

Priced from the table with each state's own counts, every pass is within `4%` of what it ran
(`crates/retail-exec/tests/field_units.rs` allows `5%`, and `2%` for the fixed-path units):

| State | Decoration | Ground | Actor | Fog |
|---|---:|---:|---:|---:|
| `son` | `-0.26%` | `+0.00%` | `+2.99%` | - |
| `stone` | `-0.57%` | `+0.03%` | `+2.68%` | `-1.11%` |
| `jou` | `-0.89%` | `+0.00%` | `+0.50%` | - |
| `retona` | `+0.50%` | `-0.33%` | `-0.65%` | `-2.22%` |
| `bubu2` | `+0.25%` | `+0.00%` | `+1.02%` | `+1.52%` |
| `kor3` | `-1.03%` | `+0.00%` | `+2.06%` | - |
| `uru` | `-0.19%` | `+0.03%` | `-3.85%` | - |
| `town01` | `+2.03%` | `+0.00%` | `-0.47%` | - |
| `doman` | `-1.08%` | `+0.01%` | `-3.03%` | - |
| `korb2` | `-1.01%` | `+0.00%` | `-0.22%` | `+4.04%` |

The actor rows differ most because the table averages them: a model's set-up and its objects vary
with the model (`695..1785` and `777..1084` cycles), and a non-model kind (`gate1+gate2+kind`,
`103..1670`) with what it draws.

### Actor lists

`retail-exec actor-draws --scenario <label>` lists every entry the five actor render lists walk on
the first whole frame: the record, its draw kind (`+0x56`), flags, origin, view-space position and
depth, the dispatcher draws, groups, primitives and cycles its drawing ran, the vertices the morph
blend ran over, and its colour word. The engine's model, placed, bank and morph counts are checked
against it.

`retail-exec actor-units --state <state> --actor <record>` breaks one of those entries into the
actor pass's units, as `field-units` does the whole pass: the model draw, the morph stage, each
dispatcher draw and group decode, and each primitive by its leaf (kind and bank) and its fate
(`linked`, `rejected`, `+offtest`), with the header word of each group the dispatcher read
(`group word <word> k<kind>`, the kind `word >> 17`). `--entry N` takes the actor's `N`-th list
entry, `--skip N` a later frame. A model's priced leaf outcomes are checked against it, one
primitive class at a time.

`retail-exec actor-ticks --scenario <label>` lists every entry that the five tick passes
(`FUN_8002519C`) walk: the record, its tick handler (`+0x0C`), draw kind, sub-mode, flags and the
cycles that its tick ran. Over thirteen states:

| Actor | Cycles a tick |
|---|---|
| script actor (`FUN_8003BC08`) | `485` on the mean |
| player (`FUN_801D1344`) | `3106..6010` standing, `17350..44018` walking or running |
| move-VM part (`FUN_80021DF4`) | `689..3940` without a cycler upload, `10..20k` on one, `1475` on draw kind `4` |
| system actors (the ambient emitter `FUN_801D6058`, `FUN_801DA51C`, `FUN_801D84D0` and the rest) | `2967..24399` together |

The engine's live field-VM channels are within a few entries of the script actors that retail
ticks (`son` `30` against `31`, `town01` `89` against `89`, `concnow` `91` against `97`).

Two kinds of actor are tested against the screen before they are drawn:

- A model actor whose `+0x10 & 4` is up goes through the render dispatcher's probe `FUN_8001B73C`
  (`0x8001AEBC..0x8001AED8`). It projects the eight corners of a box `(r + 1) * 64` either side of
  the origin in X and Z and `(r + 1) * 128` up (`r` is the cull radius `+0x58`). If no corner
  lands at `0..320` across and `0..=240` down the model is not drawn, and its list entry costs
  `533` cycles.
- A move-VM part on draw kind `4` (the sprite emitter) costs `3300` cycles drawn and `705` off
  screen.

The morph stage runs on every object of a gated actor, at any lane weights.
`FUN_8001C604` copies the object's vertices to scratch, then for each armed lane (`+0x6C`) walks
the lane's VDF entry and blends each record that names the object (`FUN_8005B038`), with no test
of the weight (`0x8001C680..0x8001C730`). `rim_elm_zoom_intro_pcsx`'s four tide meshes copy `448`
vertices and blend `1344`; `son_field_door_hop`'s four animated models stage `56` objects, copying
`893` and blending `120`.

### Comparison with the fitted weights

The table below compares these costs with the weights of a model that was fitted to
measured frame times.

| Fitted term | Fitted hb | Derived | Reading |
|---|---:|---|---|
| base | `33` | interrupts `12.2..15.4` a vsync, pass calls `~1.1` | mostly the interrupts a frame's work spans |
| decoration primitive | `0.091` | `0.077..0.103` a transformed primitive with its share of draws and groups (`stone`, many small draws, `0.145`) | close |
| decoration loop cell | `0.054` | `0.046` in the box, `0.025` outside, `0.23 + 0.09` a drawn cell | close; carries the drawn cells' set-up |
| ground cell | `0.158` | `0.131..0.146` a walk cell, `0.016` a window cell | close; carries the window cells and rows |
| placed primitive | `0.118` | `0.054..0.078` an actor primitive | about twice: carries each placed actor's `0.56` and each mesh's draw |
| NPC | `24.8` | about `9.3` set-up for `son`'s models (`12` objects each), the rest its primitives | the fitted NPC carries its mesh |
| fog record / half-sheet | `0.20` / `0.006` | `0.30` / `0.069..0.109` | under: the fog walk's time sits in the base |

## Battle frames by unit

`battle_cost::PartRunner` resumes a battle state as the frame runner does and times every part of
each frame separately. Probes mark where each unit opens and closes:

| Unit | Opens | Closes |
|---|---|---|
| Dispatcher group | the `jr t8` into the leaf (`0x80043614`) | the group head `0x80043580` or the exit `0x8004361C` |
| Primitive | its leaf's loop head | the leaf's `bgtz t3` back edge |
| Walker child step | past the live test `0x801E049C` | the slot advance `0x801E0694` |
| Walker child draw | past the live test `0x801E06F4` | the slot advance `0x801E09B0` |
| A routine's call | its entry | its return address |

A primitive is linked when the packet cursor `t1` moved over its loop pass, off-screen when the
pass entered `FUN_80044798` and wrote nothing, and culled otherwise (the winding test, or the near
floor). A child step that reaches the frame advance `0x801E0594` more than once is a retired child
that reads on past its batch (the overrun). The parts nest. Each one's own cycles are its span
less the spans inside it, so the parts sum to the frame. On every battle frame read, that sum is
within `3` hblanks of the ring entry; the difference is the pacer's own work up to its mark.

`retail-exec battle-cost --scenario <label>` has these modes:

| `--mode` | Prints |
|---|---|
| `parts` | a frame's parts |
| `blanks` | the state, cycles and hblanks of the frame each vertical blank falls in |
| `series` | the routines of each frame beside the pool's live children |
| `walker` | each walker visit |
| `nodes` | each move-VM part's node in the list walk and its tick, with the kind, scale, flags and ops that pick its path |
| `spans` | every reached routine's calls with their clock spans (a routine's own cycles are its span less the spans inside it) |
| `primhist` | each leaf's passes by their cycles |
| `drawctx` | each body draw `FUN_80048A08` beside what its actor holds as the call opens: the seat `+0x5A`, the stream's object count, the cursor `+0x68`, the party record's `+0x16E` flags, the lanes, records and vertices of the entry's [clip morphs](../formats/monster-animation.md#clip-morphs-fun_800495c8--fun_80049858) |
| `console`, `irq`, `dma` | [a pass's window and its interrupts](#a-passs-window-and-its-interrupts) |

The runner takes no interrupts in `--mode parts`, so its own ring can drop to another step than
the recording's, and from that pass on every animation cursor is at another point than the film's.
`--steps 2,2,3,...` runs each frame on the recording's step (`retail-steps.txt`). Use it for any
comparison past the first step change.

### A pass's window and its interrupts

| `--mode` | Interrupts | Use |
|---|---|---|
| `console` | none | runs each pass from the frame end's `VSync(n)` return (`0x800171C8`) to the pass's own `VSync(1)` (`0x800174CC`), the window that the ring entry measures ([cost of a frame on a console](../subsystems/battle-stage-camera/frame-cost-console.md#what-a-real-consoles-frame-costs)). Prints its cycles on PCSX-Redux's clock and on the console clock (`console_clock`, Mednafen's CPU model) |
| `irq` | vblank (`FrameRunner::take_interrupts`) | lists each interrupt's cycles, vector to `rfe` (`Cpu::irq_log`), with the calls that it reached. The window then reads the interpreter's own stored ring entry to the hblank |
| `dma` | vblank and the GPU's DMA channel | times the channel as PCSX-Redux does, a cycle a word, and takes its interrupt (`Memory::gpu_dma`). Lists each pass's transfers as `cycle:words`, and in `calls` the cycle of each call of the frame driver, the party anim tick and the VRAM move |

**Vblank interrupt.** In the interpreter it costs `5.9` hblanks (`12700` cycles) on a sound tick
that dispatches nothing, and `7` to `24` on one where libsnd's sequencer runs events (the note
dispatch `FUN_80066308` and the voice routines under it, `FUN_80061B24` to `FUN_80068B98`). Over
the `65` strike film states, `40` passes each, a fight's mean interrupt reads `6.2` to `7.5`
hblanks (`10.1` on Gobu Gobu's), sd `.5` across fights. `370` of the `2600` passes take a long
one, and with every interrupt priced at `6.0` six passes change step.

**Recording against interpreter.** The PCSX-Redux recordings of the same films read higher than
the interpreter with interrupts in, by a level that is nearly flat inside a fight:

| Compared with | Passes of two blanks | Passes of one blank | Spread |
|---|---|---|---|
| `--mode irq` | `18` to `23` hblanks | `10` to `12` (the lone member's fights) | sd about one hblank a fight, `64` fights |
| `--mode dma` | `15.6` | `9.3` | sd about one over the `74` strike and arts films |

Without the DMA interrupts the level moves with the fight. With them it is a step of `5.9` a
blank, the pad exchange, over a pass level of about `3.5` ([the pad exchange](#the-pad-exchange)).
[Corrections from three strikes](../subsystems/battle-stage-camera/frame-cost-grounded.md#the-three-strikes-against-the-runner)
explains why the count of DMA interrupts differs between fights. Grade `capture` (runner and
recordings).

#### The pad exchange

The game reads the controllers inside the vblank interrupt, and waits while it does. On a pending,
unmasked vertical blank the pad driver's verifier `FUN_8006CFC8` reads `I_MASK` and `I_STAT` bit 0
(`0x8006CFD8..0x8006CFF8`) and returns `1`, and the kernel runs the handler installed beside it
(`FUN_8006CF9C` stores both). The handler `FUN_8006D030` starts each port's transfer
(`FUN_8006D358`: reset, mode `0xD`, baud `0x88`) and walks its bytes (`FUN_8006D470` through
`FUN_8006D4F4`). Each byte is a busy wait: on the ack interrupt, `I_STAT` bit 7 (`FUN_8006D684`),
on `SIO_STAT` bit 7 (`FUN_8006D6D8`), and on root counter 2 against a deadline (`FUN_8006ED34` /
`FUN_8006ED50`). Grade `disassembly`.

On PCSX-Redux (a digital pad in port 1, port 2 empty; its SIO raises the ack `baud * 8` cycles
after a byte) the handler costs nearly the same every blank: `12658` cycles on `36` of `40` blanks
of `battle_kor_spoon_strike` (`12656..12692`), `37` of `45` of `battle_retona_king_frog_strike`,
and `12669` on `37` of `45` of `party_basic_attack_vs_gobu_gobu`
(`autorun_field_frame_profile.lua` with `LEGAIA_PROFILE_FUNCS=8006D030`, recordings in
`captures/film-retail/_w76-s4c/`). The rest of PCSX-Redux's blank is the handler that the
interpreter already runs: `24932..25088` in all on a quiet tick against its `12700`.

With the exchange charged once a blank (`--pad-exchange`), `battle-cost --mode dma` is a few
hblanks under each state's recording:

| State | Passes | Blanks a pass | Recording less runner |
|---|---:|---:|---|
| `party_basic_attack_vs_gobu_gobu` | `18` | one | `+1` to `+2` |
| `battle_kor_spoon_strike` | `12` | two | `+1` to `+6`, mean `3.4` |
| `battle_retona_king_frog_strike` | `14` | two | `+2` to `+4` |

What remains is neither interrupt time nor the pass's work, but the way the ring entry is counted:
root counter 1 read across the window by `VSync(1)`. Two measurements show it.

- The runner's interrupts in those windows are within a hblank of the recording's (Spoon's DMA
  interrupts `1.2` and `1.9` hblanks against `0.97` and `2.3`, its blank `11.8` against `11.7`).
  Grade `capture`.

- On Gobu Gobu's state each routine's cycles, interrupts in, are the recording's to within `10`
  cycles a frame, and the frame handler's span is `525.9` hblanks on both sides. The ring entry
  still reads `2` over on every pass (`329`, `331`, `328` against `331`, `333`, `330`).

The second compares `frame-cost --interrupts --pad-exchange --gpu-dma` with the same profile on
`FUN_80025EEC`, `FUN_80016444`, `FUN_8002519C`, `FUN_8001D140`, `FUN_8001ADA4`, the body draw
`FUN_80048A08`, the dispatcher `FUN_80043390`, `FUN_80028158`, `FUN_80047430`, `FUN_8004C7B4`,
`FUN_80026CE4`, `FUN_800173BC` and `DrawSync` `FUN_80058104`. `--pad-exchange` puts the charge in
the routine that the blank lands in (as accesses), so the per-routine rows include it.

#### Console clock

On the console clock, with the GTE's latency in, a battle pass costs `.93` of its PCSX-Redux
cycles (sd `.02`, `1740` passes of the strike and arts states, `.77` to `.97`). Without the GTE's
latency it reads `.85`, so on Mednafen's model the CPU spends about a twelfth of a battle pass
waiting on the GTE. Grade `capture` (runner).

### A Mednafen frame in the interpreter

A frame of a Mednafen film can be priced too, although `retail-exec` reads no Mednafen registers.
`battle-cost --frame-image <ram+scratchpad>` puts a raw image, taken inside the frame end's
`VSync(n)`, on any battle state's registers. This works because the frame end (`FUN_80016B6C`)
reloads every saved register from its own stack frame after that wait. Only the stack pointer, the
GTE and the kernel's RAM below `0x10000` are the state's, and the tool refuses an image whose
return address differs. The first image of each frame in a film written by
`frame-cost-film.py --ram-out` is such an image. `--console-clock` prices every mode on the
console clock in place of PCSX-Redux's.

Mednafen's battle frame is the console clock's work plus `17.7` hblanks a blank that keys no note
([level of a quiet
blank](../subsystems/battle-stage-camera/frame-cost-console.md#level-of-a-quiet-blank)). Over every
frame of `evil_medallion_rage_battle`, loud blanks in (`184` frames, states `0x0A` to `0x20`), it
reads against Mednafen's own CPU word `gp+0x3A8`:

| Console clock | One blank | Two | Three |
|---|---|---|---|
| interrupts in: hblanks under the word, steady frames, to about one hblank | - | `15` | `24` |
| interrupts out: hblanks under the word | `19.2` | `37.6` | `54.7` |

On `player_steal_skeleton_pre` the frames on which no clip polls the drive read the same, and the
frames under its shouts `1.27` to `1.31` times the clock ([the polls'
share](emulator-timing.md#cd-response-psxcdccpp)). The lone member's idle frames are set by the
GPU (`350` of CPU under a `400`-hblank table).

The ratio of the two clocks depends on the routine. Over the `87` strike and arts states, three
frames each:

| Routine | Console cycles over PCSX-Redux's |
|---|---:|
| The ground grid `FUN_801D02C0` | `.641` |
| The weapon trail `FUN_8002735C` | `.65` |
| The ring builder `FUN_80028158` | `.706` |
| The walker's call and sweeps `FUN_801E0080` | `.732` |
| A linked primitive, by leaf | `.69` to `1.06` |
| An off-screen primitive, by leaf | `.69` to `.98` |
| The pose decode `FUN_8004998C` | `.981` |
| The body draw `FUN_80048A08` | `1.005` |
| The tick pass `FUN_8002519C`, the frame driver `FUN_80046A20` | `1.20`, `1.29` |
| A culled primitive, by leaf | `1.01` to `1.39` |
| The `"ME"` reader `FUN_8002B28C` | `.515` |

A culled primitive costs a console more than PCSX-Redux because the CPU waits for the transform
before it discards the result. Priced unit by unit, the library's frames read the console clock at
rms `2.8` hblanks; at a flat `.926`, at `10.2`. Grade `capture` (runner and films).

### What each unit costs

Measured over `36` battle states (party strikes and arts, enemy strikes and
casts, Seru and flute summons, the menu), `8` frames each, interrupts out. The
table is `legaia_engine_battle_loop::derived_cost`.

| Unit | Cycles | Hblanks |
|---|---:|---:|
| A linked primitive, by leaf | `152..301` | `0.071..0.140` |
| An off-screen primitive | `206..260` | `0.096..0.121` |
| A culled primitive: the winding reject / the near floor | `68` or `92` / `120..152` | `.032` or `.043` / `0.056..0.071` |
| A dispatcher group / call | `226` / `252` | `.105` / `.117` |
| A body draw, fixed / an object | `1412` / `679` | `.66` / `.32` |
| A ghost's drawn object | `1159` | `.54` |
| A body's keyframe decode `FUN_8004998C` | `6241` | `2.9` |
| A draw tick / an actor-list walk `FUN_8001ADA4` | `1703` / `2254` | `.79` / `1.05` |
| A kind-4 mesh build, fixed / a segment | `6386` / `59` | `3.0` / `.027` |
| A kind-4 sprite-arm quad `FUN_8002A5A4` | `472` | `.22` |
| A move-VM part tick `FUN_80021DF4` (mean) | `1578` | `.74` |
| The ground grid, fixed / a visible cell | `145452` / `389` | `67.8` / `.18` |
| A packet of the battle template's tick `FUN_8004DA00` | `266` | `.124` |
| The walker: a call / a sweep | `2820` / `4446` | `1.31` / `2.07` |
| A live child: a step / a draw | `150` / `665` | `.070` / `.310` |
| An overrun advance of a retired child | `150` | `.070` |
| The frame base, fixed / a body | `39760` / `4394` | `18.5` / `2.0` |
| A vblank interrupt inside the work | `24900` | `11.6` |

The leaves the battle frames reach:

| Leaf | Kind, bank | Linked | Off-screen | Culled |
|---|---|---:|---:|---:|
| `0x800448B0` | 12, cued | `152` | - | `112` |
| `0x80044A3C` | 13, cued | `169` | - | `93` |
| `0x80044FDC` | 14, cued | `260` | `226` | `130` |
| `0x80045194` | 15, cued | `301` | `260` | `92` |
| `0x80044C14` | 16, bank 1 | `263` | `243` | `80` |
| `0x80044DC8` | 17, bank 1 | `292` | `221` | `92` |
| `0x800453BC` | 18, bank 1 | `275` | `254` | `92` |
| `0x800457C4` | 18, bank 2 | `269` | `251` | `68` |
| `0x80045584` | 19, bank 1 | `236` | `206` | `92` |
| `0x80045988` | 19, bank 2 | `208` | - | `92` |

A linked primitive varies by a few cycles and a culled one between the winding reject (the cheap
end) and the near reject (up to twice that). Each column is the leaf's own mix of paths, so two
rows do not compare two leaves' prices of the same primitive: bank 1's `92` against bank 2's `68`
comes from its near rejects, and its `236` against `208` from the backdrop's off-screen tests.

Read separately (`--mode primhist`), a triangle leaf's winding reject is `68` cycles on every leaf
and its near reject `127` to `152` (`140` kind `16`, `152` kind `18` bank `1`); a quad's are `92`
and `120..144`. One culled triangle in six on the film states is a near reject, and in a close
shot of the stage most of them are: Death Game's capture band culls `320` triangles a frame, `244`
of them under the near floor. The kind-18 bank-2 leaf enters the off-screen test on triangles as
well as quads (`jal 0x80044798` at `0x80045940`, under no colour-word test).

Over the dispatcher, a linked primitive costs `.202` hblanks on the measured frames: `.116` its
own pass, `.072` its share of the culled and off-screen ones, and `.014` its share of the groups
and calls.

Two units are outside the table and are priced by their own count:

- An art's `"ME"` keyframe decode `FUN_8002B28C` is `95` to `122` hblanks on its commit pass
  (Noa's Frost Breath, Gala's Thunder Punch, Vahn's Slash Kick): `2.27` cycles an instruction with
  its data accesses, `1162` a part-frame at `512` instructions.
- A sinking body's floor-clipped walk (`FUN_8002735C`) costs `445` cycles a primitive with most of
  the body under the floor and `740` as the sink opens. The same body costs `273` a primitive
  through the dispatcher.

### The paths through a leaf

A leaf has several paths for each outcome, and each path has a fixed cost. `--mode primhist` over
the `195` film states (three frames each, about `2.5` million primitives) puts every pass of a
leaf on a handful of cycle counts:

| Leaf | Winding reject | Near reject | Off screen, less the test | Linked, less the test | Linked, no test |
|---|---:|---:|---:|---:|---:|
| `0x800448B0` (12) | `69` | `127` | - | - | `152` |
| `0x80044A3C` (13) | `93` | `144` | - | - | `169` |
| `0x80044FDC` (14) | `63` | `137` | `161` | `184` | - |
| `0x80045194` (15) | `92` | `121` | `200` | `223` | - |
| `0x80044C14` (16) | `68` | `140` | `164` | `187` | - |
| `0x80044DC8` (17) | `92` | `120` | `142` | `215` | - |
| `0x800453BC` (18, bank 1) | `68` | `152` | `176` | `199` | - |
| `0x800457C4` (18, bank 2) | `68` | `146` | `170` | `193` | - |
| `0x80045584` (19, bank 1) | `92` | `125` | `139` | `243` | `223` |
| `0x80045988` (19, bank 2) | `92` | `125` | `139` | `227` | `207` |

On the same path, bank 2 runs `6` cycles under bank 1 on a kind-18 pass past the winding test and
`16` under on a linked kind-19 quad, and takes the same cycles on every reject before that. Over
`427` retail battle states and six inside Garmel's Tornado Flame, every one of the `1.5` million
bank-2 passes has one of these counts plus the test's exit and a second half's `6` cycles (`343`
of the states draw on bank 2, Slippery, Caruban, Gola Gola and Gizam among them). The kind-19
bank-2 leaf's two tested paths are read from its instructions, because no state reaches them.

A quad whose first half fails the winding test, so that the second half decides, runs three
instructions more (`6` cycles: `mfc2` / `and` / the branch at `0x8004565C..0x80045668` on kind
19). The loop's back edge and its delay slot add `4` to every pass outside these counts, and the
tessellating leaf `0x80045BB4` links a quad as sixteen `GT3` in `4890`.

#### Off-screen test

`FUN_80044798` tests one screen edge at a time over the four corners that it is handed. These are
`s3`'s corner, then `SXY0..SXY2`: a quad's four in the order in which the leaf projects them, or a
triangle's last corner ahead of its three (`mfc2 s3,0x7000` at `0x80045534`). It leaves an edge's
test at the first corner inside that edge, at two cycles an instruction:

| Exit | Instructions | Kind 18, bank 1 |
|---|---|---:|
| Every `y < 0` (`0x800447C0..0x800447E4`) | `25` | `226` |
| Every `y >= 240` (`0x800447E8..0x80044810`) | `26 + 2k` | `232..244` |
| Every `x <= 0` (`0x80044814..0x80044860`) | `36 + 2(k + m)` | `256..280` |
| Every `x >= 320` (`0x80044864..0x80044894`) | `39 + 2(k + m + p)` | `266..302` |
| On screen | `30 + 2(k + m + p + q)` | `275..323` |

`k`, `m`, `p` and `q` are the one-based corners that end each edge's test. A primitive off the top
of the screen costs `50` cycles of test and one off the right edge `90` and up, so two stages with
the same off-screen count have different costs if the camera leaves their primitives past
different edges. `legaia_engine_battle_loop::grounded_cost` holds the table (`LEAF_PATHS`,
`off_screen_test`), and the engine's census prices each primitive on it as it decides the
primitive's outcome.

### Body draw by actor

`--mode drawctx` reads `3072` calls of the per-actor draw `FUN_80048A08` over the film states.
Outside its dispatcher calls, its pose decode and its shadow's build, a call costs (rms `82`
cycles a call):

| Part | Cycles |
|---|---|
| fixed | `682` |
| an object of its stream | `296` |
| an object on a party seat, more | `79` (the three equipment-range tests that a seat under `3` runs, `0x80048C0C..0x80048D64`) |
| under the ghost walk, more | `173` |
| the shadow's branch | `171` |

It composes each object's matrix with one call for each axis whose decoded angle is not zero
(`FUN_800461A4` `126`, `FUN_8004629C` `122`, `FUN_8004638C` `134`, each behind a `beq a0,zero`).

Three calls that it makes are priced separately:

- **The pose decode `FUN_8004998C`** costs `397 + 185` an object when the cursor is on a keyframe
  (`1201` calls, rms `14` cycles) and `434 + 544` an object when it is between two (`1871` calls,
  rms `117`).
- **The clip-morph pair** (`FUN_800495C8` before the draw, `FUN_80049858` after) costs `228` on an
  entry that names no lane. On one that names lanes it costs `247`, `122` a lane, `117` a record
  and `173` a vertex, at any lane weight: the blend saves and blends every vertex and the
  restore copies each back. A morphing body is `1` to `18` hblanks of a frame (`286` morphing
  draws, rms `17` cycles; Noa's battle form `10.8`, Caruban `3.3`, Mush Mush `2.9`, Gala `3.3`).
- **The shadow's build** is the ring builder's shape-`0` call on `24`
  columns, `7768` cycles on every call, made whether or not the disc is then
  linked.

### Fixed routines of a frame

These routines have no drawn unit. The table gives each one's own cycles (`--mode spans`, the film
states' frames) by what it walks:

| Routine | Cycles | Rms (hblanks) |
|---|---|---:|
| The tick pass `FUN_8002519C` | a fixed part by action state (`339..3324`), `2923` a seated actor, `5020` a party seat | `.9` |
| The battle frame driver `FUN_80046A20` | a fixed part by action state (`1772..19118`), `1245` an actor, `900` a party seat | `.9` |
| The list walks `FUN_8001ADA4` | `3299`, `2162` a move-VM part's node | `1.6` |
| A part's tick `FUN_80021DF4` | `1074`; `2087` a part the frame's ticks spawn | `.9` |
| The draw ticks `FUN_800480D8` and ghost walks | `2814`, `1249` a body, `42` a ghost | `.4` |
| The template tick `FUN_8004DA00` | `1384`, `231` a packet, `78` more past `85` | `.23` |
| The handler, the master driver, the pacer to its mark | `10500` | `1.8` |

The driver's fixed part depends on the arm of the action state machine: `1772` cycles in the
capture band `0x70` (whose module's own tick is not in the driver), `6100..6900` in a strike's or
a cast's states, `12941` in `0x28` and `19118` in `0x0C`. Priced at one fixed part for every
state, the driver reads rms `2.1` hblanks. The least certain term is the handler's:
`FUN_80067E9C`, the sequence volume walk, runs every frame of a sound fade at `9576..12396` cycles
(`5.4` hblanks, on thirteen of the cast states), and no count in the table covers it.

### Table against measured battle frames

`battle_frame_cost.rs` prices each frame's units with the table and compares the sum with the ring
entry (`the_derived_table_reproduces_the_battle_frames`, each state's mean within `5%`, rms under
`20` hblanks), and each leaf path's mean with its row (`each_leaf_path_costs_what_the_table_says`,
`6%`). Four frames each, without clamped entries and `"ME"` or floor-clip frames:

| State | Ring | Derived |
|---|---:|---:|
| `party_basic_attack_vs_gobu_gobu` | `315.0` | `324.6` |
| `battle_rikuroa_caruban_fire_breath_mid_cast` | `491.5` | `490.1` |
| `battle_nilboa_rock_lizard_earthquake_mid_cast` | `429.0` | `438.4` |
| `battle_jou_gimard_v3_strike` | `570.2` | `565.1` |
| `battle_jou_party_vahn_chain_open` | `483.5` | `485.9` |
| `battle_jou_party_vahn_tri_somersault_super_open` | `570.2` | `572.8` |
| `battle_jou_cort_181_strike` | `655.2` | `651.7` |
| `battle_chitei2_gilium_thunder_storm_mid_cast` | `252.8` | `248.2` |
| `battle_dohaty_dohati_strike` | `583.5` | `582.2` |
| `battle_noaru_songi_strike` | `625.8` | `625.9` |

The rms over those `40` frames is `6.9` hblanks; over all `36` states it is `12`. Most of the
spread is in what the table prices at a mean: a part tick runs its part's bytecode (a frame's mean
varies over `650..28000` cycles with the op mix), and the base and the actor-list walks vary with
the party. The worst states:

| State | Derived against ring |
|---|---|
| `battle_tunnelc_xain_bull_charge_mid_cast` | `7%` under |
| `battle_jou_party_noa_chain_mid` | `5.7%` under |
| `gimard_summon_visible`, the Seru summon close-up (`54` hblanks, no stage) | `23%` over; a fight's base does not fit it |

[Census](../subsystems/battle-stage-camera/frame-cost-census.md#the-census) compares the table
with the fitted census line.

### States from inside a film

A film's own frames can be priced too. `LEGAIA_RAM_AT` (a comma list of vsyncs after the cast
begins, read by `autorun_cast_sequence.lua`) makes the recording write a `state_<vsync>.rawsstate`
beside its `ram_<vsync>.bin`, and `battle-cost --state` runs the frames after it. The runner's
frames follow the recording's for several frames from each state, so the units of a frame deep
inside a strike can be compared with the engine's census of the same pass:

```bash
LEGAIA_RAM_AT=320,329 scripts/ci/cast-sequence.py --physical \
    --state battle_jou_party_noa_dragon_fangs_super_open --hit-trace --strike-deal \
    --out <dir> --retail-only
./target/release/retail-exec battle-cost --state <dir>/retail/state_00321.rawsstate \
    --frames 4 --mode parts
```

#### Interrupt term of a frame

The recorded ring entry is higher than the runner's by the interrupts that the runner leaves out,
and the difference changes in steps with the vblanks that the frame crosses. Measured over the
first frames of every film's own library state (`894` frames, `114` films) and `220` frames from
states inside Dragon Fangs, King Frog, Neo Grude, Caruban's strike and Death Game:

| Vblanks crossed | Recording over runner, hblanks |
|---|---|
| none | `11` (Death Game's capture band, `232` against `243`) |
| one | `18` to `22` |
| two | `33` to `35` |

That is `10.3` hblanks a frame and `11.6` a vblank that the window crosses, the crossing counted
with the interrupts in (`derived_cost::FRAME_IRQ_CYCLES`, `VBLANK_IRQ_CYCLES`). With that term the
runner's work is within rms `4.6` hblanks of the recording; with the vblanks' term alone it is
`12.2`, because every frame reads `11` under.

Over the unclamped frames that the runner reaches from `28` such states across Dragon Fangs
(`jou_noa_dragon_fangs_super_open`, `64` frames) and `21` across King Frog's strike (`27`), the
median difference is `31` to `33` hblanks (`21..49` over frames of `440` to `711`).

The ring entry also includes the `DrawSync(0)` wait (`FUN_800173BC` stores `VSync(1)` before it at
`gp+0x3A8` and after it at `gp+0x3AC`, and the frame driver pushes the second). It is `0` to `2`
hblanks on every Dragon Fangs state and on fifteen through Megaton Press
(`nivora_duel_pre_megaton_press`, its arm 15 among them), because on PCSX-Redux the GPU has drawn
the last table before the CPU finishes the next.

### Command-surface frames

A battle frame with a command surface up (a menu window, the command ring, a target cursor) runs
every pass that an action frame runs: the frame driver `FUN_80046A20` (the menu SM `FUN_801D0748`,
about `2000` cycles, then the action SM), the ground grid, the stage, every body and its shadow,
and the battle template's tick `FUN_8004DA00`, which links the HUD and the surface's windows, rows
and cursors. The surface adds only the template tick's packets, at `266` cycles each. On the
library's full-party menu states (interrupts out, frame `1` of `battle-cost --mode parts`):

| State | Flow | Ring | Template packets | Template hblanks |
|---|---|---:|---:|---:|
| `battle_rugi_barra_strike` (no surface) | - | `506` | `76` | `8.7` |
| `gaza2_card_first_menu`, `battle_menu_rugi_barra_retail` | `0x1E` | `612`, `691` | `156`, `152` | `19.8`, `19.3` |
| the Gaza fight's ring (Cross from the first menu) | `0x28` | `517` | `281` | `33.5` |
| `battle_run_confirm_gaza2_retail` | `0x32` | `618` | `184` | `22.9` |
| `battle_item_window_gaza2_retail` | `0x3C` | `548` | `518` | `63.5` |
| `battle_magic_window_gaza2_retail` | `0x46` | `546` | `501` | `61.1` |
| the Gaza fight's arts entry (Cross from the Auto / Command prompt) | `0x50` | `609` | `278` | `32.6` |
| `battle_target_cursor_gaza2_retail`, `..._rugi_barra_retail` | `0x5A` | `592`, `567` | `137`, `145` | `15.6`, `16.5` |
| `battle_magic_target_gaza2_retail` | `0x5C` | `625` | `412` | `51.4` |
| `battle_item_target_gaza2_retail`, `battle_item_allparty_gaza2_retail` | `0x64`, `0x66` | `545`, `541` | `501`, `456` | `61.7`, `57.1` |
| `battle_commit_confirm_gaza2_retail` | `0x6E` | `640` | `209` | `23.9` |
| `battle_auto_prompt_gaza2_retail` | `0x78` | `502` | `162` | `18.3` |

The rest of each ring entry is the stage and the bodies under the surface's camera framing, which
the census counts. The framing decides which bodies draw. The actor-list walk `FUN_8001ADA4` drops
a body node (kind `+0x56 = 2`) whose origin transforms nearer than `0xA1` before its draw callback
runs (`+0x34`, the `RTPS` depth stored at `0x8001AE2C`; the test at `0x8001AE94..0x8001AEB4`,
`+0x52 & 0x20` exempting).

In Gaza's fight this changes the cost by about `87` hblanks. Under the item window, the magic
window and the Auto / Command prompt Gaza's origin is behind the eye (`-3601`), and three bodies
draw. Under the round prompt, the target cursor and the arts entry it is in front (`9988`,
`9280`), and Gaza's `854` primitives draw too (`475..500` linked).

The port prices these frames on the census line plus the surface's packets over the bare HUD's
(`frame_clock::surface_frame_work`,
[battle-command-flow](../subsystems/battle-command-flow.md#the-flow-reads-the-pad-once-a-battle-frame)).

## Baka Fighter frames

Mode `0x19` runs the same handler, so the runner prices the Baka Fighter cabinet's frames without
changes. On `minigame_baka_fighter_retail_fight` (cabinet state `0x38`, the first rung) and
`..._round2` (the spin `0x35`, then `0x36`), interrupts in:

| Part | Hblanks | Primitives linked |
|---|---:|---:|
| The frame, settled camera (ring entry) | `162..163` | |
| The frame through the spin `0x35` | `135..147` | |
| The cabinet arm `FUN_801CF388` with the arena, settled / turning | `55` / `28..41` | `408` / `173..290` |
| The two fighter draws `FUN_8001B964` | `86..88` | `564..629` |
| The combat tick `FUN_801D3F44` (two calls) | `13.4` | `48` |
| The duel HUD `FUN_801D2AFC` | `2.5` | `21` |
| The attract card's frame | `7` | |

A PCSX-Redux film of the cabinet stores `165..170` for the settled duel frame, the CD and DMA
interrupts' few hblanks over the runner's. The film's frames that cost more than that include the
announcer's CD stop watch, which the runner does not model, because the drive never answers it
([Baka Fighter frame pacing](../subsystems/minigame-baka-fighter.md#frame-pacing)). The runner
reaches no state inside the KO's special; a fighter's mesh on the depth-cued leaves that its
ghosts draw through is priced from the leaf table above.

## Other minigame frames

The other minigame states in the library, twenty frames each with the interrupts in, against the
floor that each venue stores (`_DAT_8007B9D8`). "Law alone" is the step that the frame cost gives
before the floor is applied:

| States | Runner's frames | Law alone | Floor | Step |
|---|---:|---:|---:|---:|
| Dance hall (`minigame_dance_retail_*`, five states) | `458..478` | `2` | `3` | `3` |
| Fishing shore, cast and fight (`minigame_fishing_retail_*`) | `487..620` | `3` | `2` | `3` |
| Fishing landing (`..._catch_lift`) | `632..700` | `3` | `2` | `3` |
| Fishing plate (`..._catch_plate`) | `501..506` | `2` | `2` | `2` |
| Muscle Dome hub cards | `6..11` | `1` | `2` | `2` |
| Baka Fighter attract card | `6..7` | `1` | `1` | `1` |

The dance hall's step is its floor on any machine, so the port's pinned `3` is retail's. The
pond's frames reach `3` from their own work, with the drive idle: on PCSX-Redux's scale the venue
runs above its floor of `2` wherever a frame passes `0x1FF`. The port applies the law to a
per-phase price of each frame (`PondPacer`,
[fishing](../subsystems/minigame-fishing.md#the-venues-game-tick)).

## Limits

- PCSX-Redux states only; a Mednafen state carries no register file this
  reader takes. Its memory does run: `--frame-image` seats a Mednafen frame's RAM and
  scratchpad on a PCSX-Redux state's registers, for a field frame as for a battle's
  (`battle-cost --mode console` reads the pacer's own window on either).
- `frame-cost` and `field-units` total a routine on the clock the run is priced on, so
  `--console-clock` and `--recompiler-clock` print that clock's cycles a routine.
- Frames are cut at the per-frame handler `0x80025EEC`, which twelve of the mode table's per-frame
  modes share, the field and the battle among them. The world map (`0x80025F2C`) and the menu
  (`0x80025F74`) have handlers of their own.
- A battle state runs without changes: on `party_basic_attack_vs_gobu_gobu` the actor render
  passes (`200.2` hblanks), the bodies `FUN_80048A08` (`135.8`) and the field render (`90.4`)
  match the profile to the cycle. Name the battle routines with `--funcs`.
- The GPU and DMA take no time, which is PCSX-Redux's scale and not the hardware's. A DMA's busy
  window (PCSX-Redux keeps a chain busy for as many cycles as it holds words) and any wait on it
  are not modelled.
- Drawing never reaches VRAM, so a routine that reads back rendered pixels
  reads stale ones.
