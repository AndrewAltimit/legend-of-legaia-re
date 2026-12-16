# Frame step: a real console's frame cost

Part of [battle stage and camera](../battle-stage-camera.md): what a real console's frame costs, the console clock and the console twin.

## What a real console's frame costs

The window both words measure opens at the frame
end's `VSync(n)` (`0x800171C0`; libetc's `VSync(1)` counts hblanks since the last call that
waited). Right after it the flip puts the display and draw environments and hands the GPU
the table the pass just built (`DrawOTag` at `0x80017288`). The next pass runs while the
GPU draws that table; at its own end `VSync(1)` (`0x800174CC`) is the CPU's finish,
`DrawSync(0)` (`0x800174D8`) waits for the table, and the second `VSync(1)` (`0x800174E0`) is
the entry. So the entry is `max(cpu, dma + draw of the previous pass's table)`, both counted
from the same vsync.

How each emulator times both halves, from its source, is in
[emulator timing](../../tooling/emulator-timing.md). On mednafen the model to use is its own
rules (`gpu_cost.py`'s `med_ot_cost`), which read the GPU-bound entries `0.9` hblanks
under at the median over `303` passes; the DuckStation costs below read `20` over.

The GPU half has a model with no free constant
([`scripts/mednafen/gpu_cost.py`](../../../scripts/mednafen/gpu_cost.py), the same in the probe
library's `gpu_cost.lua`). It walks the table and prices each command on the v2 GPU's
measured costs as DuckStation's `gpu.cpp` records them: polygon setup by kind, a cycle a
shaded or textured pixel, half one for a flat one, a per-row term, rectangles by texture
depth, the fill. Each list node costs its DMA header and block (`dma.cpp`). A scanline is
`3413` video cycles, `3413 * 7 / 11` CPU cycles (psx-spx).

Measured frame by frame on mednafen
([`frame-cost-film.py`](../../../scripts/mednafen/frame-cost-film.py)) over seven states, the
GPU bounds `384` passes. On them the entry reads the model `8` hblanks under it at the median
(tenth to ninetieth percentile `-28` to `-1`), and `.86` of them land within `25`. Of the
`390` passes the CPU bounds, the model passes the entry by more than `25` on six. Mednafen's
GPU wait is the table's drawing, not an emulator quirk.

On PCSX-Redux, whose GPU is free, the same model goes over the CPU's word mostly on a lone
member. A lone Vahn's strike (`0x20`) reads CPU `342` against GPU `396`, both step `2`. In a
summon band's light arms it reads `175` against `254`, which is step `1` against `2`.

[`frame-cost-agreement.py`](../../../scripts/ci/frame-cost-agreement.py) runs the step law over
three costs and scores each against the step the emulator stored. `cpu` is `gp+0x3A8`
alone, `cpu+gpu` is `max(cpu, model)`, and `entry` is the emulator's own ring entry, the
ceiling the pass pairing allows:

| Recording | Emulator | Passes | `cpu` | `cpu+gpu` | `entry` |
|---|---|---:|---:|---:|---:|
| `zenoir_summon_mid_cast` | mednafen | 127 | `.748` | `.991` | `.991` |
| `theeder_summon_mid_cast` | mednafen | 91 | `.800` | `.867` | `.880` |
| `party_battle_gobu_gobu` | mednafen | 102 | `.826` | `.953` | `.988` |
| `cort_guilty_cross_mid_cast` | mednafen | 111 | `.989` | `.989` | `.989` |
| `battle_melee_hit_spark`, `terra_party_battle`, `noa_levelup_fight_pre` | mednafen | 343 | `1.000` | `1.000` | `1.000` |
| `party_basic_attack_vs_gobu_gobu`, Zenoir `0x86` | PCSX-Redux | 547 | `.996` | `.755` | `.996` |
| `party_basic_attack_vs_gobu_gobu`, Theeder `0x82` | PCSX-Redux | 513 | `.998` | `.811` | `.998` |
| `chitei2_cort_pre_guilty_cross`, `0x37` | PCSX-Redux | 296 | `.996` | `.993` | `.996` |
| `battle_tunnelb_gel_frog_strike`, `battle_dolk_drake_ghost_strike` | PCSX-Redux | 199 | `1.000` | `1.000` | `1.000` |

The split between the emulators is the CPU's, not the GPU's. A GPU wait only adds
(`max`), so mednafen reading a frame below PCSX-Redux means its CPU is cheaper. It is: the
CPU word of a full party's action reads `460` to `510` on mednafen against the table's `545`
to `622` (about `.8`). PCSX-Redux charges every instruction two cycles (`BIAS = 2` in its
interpreter), where mednafen models the instruction cache and memory waits. The retail interpreter's
console clock, Mednafen's model with the GTE's latency in, runs a battle pass at `.93` of
PCSX-Redux's cycles (sd `.02` over the strike and arts states;
[a pass's window](../../tooling/retail-frame-cost.md#a-passs-window-and-its-interrupts)), and a
twelfth of a pass is the CPU waiting on the GTE. No hardware document gives the game's own
cycles per instruction, so that half stays open
([open threads](../../reference/open-rev-eng-threads.md)).

A CD wait is a third term, and on PCSX-Redux the largest. Guilty Cross's arms 1 to 3 read
`1632` to `1700` hblanks of CPU on PCSX-Redux (step `4`) and `646` to `660` on mednafen (step
`3`), with the GPU near `540` on both. The arms play the cast's voice (`XA22`). What spends
them is the clip's stop watch, below.

## The console's clock

`WorldToggles::battle_console_frame_cost`
(`LEGAIA_BATTLE_CONSOLE_FRAME_COST=0` lowers it, on by default) prices a census-priced frame
on the CPU a console's or Mednafen's timing names. The census's prices are PCSX-Redux's
cycles, and the two machines part by routine, not by one factor
([a Mednafen frame in the interpreter](../../tooling/retail-frame-cost.md#a-mednafen-frame-in-the-interpreter)).
`console_cost` holds each of the grounded table's terms on the console clock, with
eighteen hblanks of interrupts a vertical blank; the pricing in force keeps its level and
takes the frame's own ratio of the two tables (`console_cost::rescale`), and the grounded
pricing reads the console table itself. On Mednafen's timing the clip's polls take `.22` of
the frame and its entry is the larger of that and the drawn table's GPU wait
(`WorldToggles::battle_mednafen_gpu_wait`). A console waits on its GPU too, but pricing the
drawn table keeps a CPU copy of every mesh, so the play hosts leave that half off. The
PCSX-Redux timing reads none of it.

The case is the Evil Medallion's Rage string (`evil_medallion_rage_battle`), five bodies and
two ghosts in view. Seated in the interpreter, its frames under two ghosts cost `745` to
`757` hblanks on PCSX-Redux's clock with interrupts in, about `765` to `777` as a PCSX-Redux
ring reads them, and the census prices them `767` to `775`: it counts retail's bodies and
ghosts and prices them right, on the wrong machine. Mednafen's entries are `714` to `726`,
on either side of the `0x2D1` rung. Over the string's
`0x1E` the port runs `30` frames of `85` on step `4` to the recording's `30` of `86`, where the
PCSX-Redux price runs `60` of `74`. On the steal (`player_steal_skeleton_pre`) the frames
under the shouts price `469`, `443` and `437` where Mednafen reads `469`, `443` and `431`,
and its three strikes span `248` vsyncs to Mednafen's `249`, where the PCSX-Redux price
spans `240`.

Three parts of a Mednafen pass fall elsewhere than at its edges, each read off
`frame-cost-film.py`'s rows, which log the CD controller's own counters beside the frame:

- **A shout loads its own pass.** The clip player's `CdlSetloc` goes out `83` hblanks into the
  steal's commit pass (`20` and the `63` of its `"ME"` decode, the interpreter's clock at
  `FUN_8003D53C`). The sequencer `FUN_8003D764` sends nothing while the `CdlSeekL` runs; it
  completes about `200` hblanks later, `52` of them the sled's travel from `XA1` to `XA2`, and from
  there every command goes out of the last one's interrupt, the read's own as the stop
  watch's after it. The `Pause` goes out `79.5` vsyncs past that point on a `75`-vsync clip. So the
  commit pass costs `484` and `496` hblanks where its own work is `441` and `444`. Port:
  `battle_cd_drive::mednafen_clip_open_cycles` / `mednafen_clip_load_cycles`,
  `World::time_mednafen_shout`.
- **A pass waits on the table before its own.** The GPU draws the last pass's table while this
  one runs. The census prices a pass on the frame drawn last, so the wait beside it is the
  frame's before that (`BattleState::waited_table_cost`). As the steal's ghosts leave, the CPU word
  falls `495`, `416`, `346` and the entry `520`, `516`, `467`.
- **A cue keys where the work ends.** The frame end drains the sound ring before it waits
  ([the drain's vsync](../audio/pcm-cast.md#a-ring-cue-keys-at-its-frames-end)).

With all three the steal's passes run retail's state, step and vsync through both shouts. Rage's
entries ride the `0x2D1` rung, so its whole-mix row still moves with a hblank of the price (`.71` to
`.85` on two builds a hblank apart).

| `audio-pcm.py` row | PCSX-Redux's price | Mednafen's clock, polls, GPU and drain | On the recording's steps |
|---|---:|---:|---:|
| Rage, `cast_corr` / `cast_core_corr` | `.4228` / `.7129` | `.7137` / `.9903` | `.7466` / `.9769` |
| Steal, `cast_corr` / `cast_core_corr` | `.8002` / `.6530` | `.8367` / `.9040` | `.8367` / `.8967` |

Of the other cast states Mystic Circle's `cast_core_corr` falls `.977` to `.967`, the melee spark's
`cast_corr` `.9996` to `.9970` and Theeder's `.9644` to `.9623`; Final Crisis, Freed, Zenoir and
Slippery rise by up to `.003`. Grade `capture`.

## The console twin

The rescale keeps the fitted price's level, and on the Rage string that
level is the fitted price's own error, not the frame's. Seated in the interpreter
(`retail-exec battle-cost --frame-image --mode console`), twenty frames of a Mednafen RAM film of
the string read Mednafen's CPU word to about two hblanks at their console cycles plus eighteen a
blank (`740`, `721`, `722`, `714`, ... against the interpreter's `739`, `723`, `724`, `717`). On
PCSX-Redux's clock the grounded table's work matches the interpreter's on the same kinds of
frame (one ghost `732` against `736`, a burst's tail `724` against `721..729`, no ghost `641`
against `638`), and the fitted price stands `6` to `22` hblanks over it, most of it in the frame's
base. Rescaled, the step-edge frames price `720..731` where Mednafen runs `709..719`: the port's
`0x1F` strike ran `16` passes over `62` vsyncs to retail's `17` over `65`, and every cue after it
keys early.

`WorldToggles::battle_console_twin_cost` (`LEGAIA_BATTLE_CONSOLE_TWIN=1`, off by default) prices
a census frame on the console twin `console_cost::frame_hblanks` alone. On the string `0x1F` runs
`17` passes over `64` vsyncs, and held half a second at a time against the cast's core recording
the cues' mean lag falls from `1.29` vsyncs to `.82`. The `cast_corr` row, scored at one offset
for the whole cast, falls `.8493` to `.4558` (`cast_core_corr` `.9922` to `.9904`); no other
`audio-pcm.py` row moves, and PCSX-Redux's timing does not read the toggle, so it stays opt-in.
Grade `capture`.

Where the fitted price's excess sits, on a no-ghost frame of the string's `0x1F` (the port's census,
both pricings; the grid against `FUN_801D02C0`'s own `189812` cycles in the interpreter): the ground
grid's `74 + .29` a cell reads `108.8` hblanks over `120` cells where the walk costs `88`, the primitive
units `432.6` against the leaves' paths `414.5`, and the object units `52.6` against `69.8` of dispatch
calls, body draws and decodes, `+17` in all. These are the fit's allocation, not a missing routine: on
PCSX-Redux's clock the fitted total reads the ring, whose interrupt level on this fight the grounded
table leaves out, so the PCSX-Redux films keep the fitted line ([priced unit by unit](frame-cost-leaves.md#priced-unit-by-unit)).
The cues' one-vsync-early stretch from the `0x1F` strike on is the frame step's: on Mednafen's own steps
(`cast_steps`) it keys on retail's vsync, while the `0x1E` strike's cues stay two vsyncs late on either
clock. Grade `capture`.

## The ME reader on the console's clock

The battle frame clock prices an art commit's `"ME"` decode (`FUN_8002B28C`) by the battle CD timing (`frame_clock::me_decode_steps_work`). On PCSX-Redux's it is `2.275` cycles an instruction, the retail interpreter's clock over every `readef.DAT` entry and within `2%` of seven breakpoint-traced calls in the battle-end films. On a console's and Mednafen's it is `1.165` (`ME_DECODE_CONSOLE_CYCLES_PER_STEP_MILLI`), and the results sequencer's two heavy-pass terms are not priced there.

The two emulators part on the CPU, not on the CD, the DMA or the interrupts. PCSX-Redux's interpreter charges two cycles an instruction and one a data access whatever the region. Mednafen (`1.29.0`, `psx/cpu.cpp`, `psx/psx.cpp`) runs code out of the R3000's 4 KiB instruction cache at one cycle an issued instruction, charges a line fill on a miss, overlaps a main-RAM load with the instructions after it until one reads its register, and charges nothing for a scratchpad load or a store. The reader's loop fits in the cache and its codec works out of the scratchpad, so it runs near one cycle an instruction there.

The retail interpreter's console clock (`psx_retail_exec::console_clock`) follows that model; over every `readef.DAT` entry it reads the reader at `1.153` to `1.186` cycles an instruction (`retail-exec`'s `the_archive_reader_costs_its_console_cycles`).

The Mednafen recordings of the victory load-hold measurement (`evil_medallion_rage_battle` and `player_steal_skeleton_pre` played to the battle's end, the frame-cost ring per frame) show a decode pass as the commit frame's cost over the steady frames around it:

| Recording, vsync | Stream | Instructions | Commit / around | Over | At `1.165` |
|---|---|---|---|---|---|
| Rage, `9098` | `0x22` | `171779` | `716` / `612` | `104` | `93` |
| steal, `128936` | `0x19` | `115377` | `484` / `410` | `73` | `62` |
| steal, `129047` | `0x19` | `115377` | `496` / `402` | `94` | `62` |
| steal, `128967` | `0x27` | `111462` | `541` / `431` | `110` | `60` |
| steal, `129078` | `0x27` | `111462` | `543` / `445` | `98` | `60` |

Every pass sits over the modelled decode, by `11` to `50` hblanks, and the decode is not what parts them. Seated in the interpreter, Rage's commit pass costs `709` hblanks on the console clock with its interrupts in, against the `716` recorded: the longer pass reaches one more vertical blank, eighteen hblanks on Mednafen. The steal's first `0x19` commit issues a shout and costs `441` there against the `484` recorded, the clip's polls opening inside it; its first `0x27` runs under those polls whole, `411` against `541` ([the console's clock](#the-consoles-clock)). Grade `capture` for the passes, the emulator's source for the model.

A shout's commands load its own pass from its seek's end, and the port times them there. No console has been timed ([its frame cost](../../reference/open-rev-eng-threads.md#a-real-consoles-frame-cost)): on hardware the rate is Mednafen's model of the cache.
