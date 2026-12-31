# Frame step: a real console's frame cost

Part of [battle stage and camera](../battle-stage-camera.md): what a real console's frame costs, the console clock and the console twin.

## What a play session prices on

A native session and the play page seat the same timing (`play_cd_timing`), and neither reads the
PCSX-Redux side of these pages:

| Question | Default | Override |
|---|---|---|
| Which clock | a console's CPU (`battle_console_frame_cost`) | `LEGAIA_BATTLE_CONSOLE_FRAME_COST=0` |
| Which price | the fitted line on the primitive census, times the frame's own ratio of the grounded table's two clocks (`console_cost::rescale`) | `LEGAIA_BATTLE_CONSOLE_TWIN=1`: the console table alone |
| Which CD timing | a console's (`CdTiming::Console`): a voice clip's polls take about a ninth of the CPU | `LEGAIA_BATTLE_CD_TIMING=pcsx-redux`, the page's PCSX-Redux battle timing |
| The GPU's wait | not priced | - |

`battle_grounded_frame_cost` prices PCSX-Redux's timing alone, so a player's session does not change
with it. The cast-sequence films run on PCSX-Redux's timing; [the player's
timing](../../tooling/cast-sequence-oracle/play-clock.md) has a measure of its own.

<a id="what-a-real-consoles-frame-costs"></a>
## Cost of a frame on a console

On a console, a ring entry is `max(cpu, dma + draw of the previous pass's table)`, both counted
from the same vsync. The window both words measure opens at the frame end's `VSync(n)`
(`0x800171C0`; libetc's `VSync(1)` counts hblanks since the last call that waited). Right after it
the flip puts the display and draw environments and hands the GPU the table the pass just built
(`DrawOTag` at `0x80017288`). The next pass runs while the GPU draws that table; at its own end
`VSync(1)` (`0x800174CC`) is the CPU's finish, `DrawSync(0)` (`0x800174D8`) waits for the table,
and the second `VSync(1)` (`0x800174E0`) is the entry.

How each emulator times both halves, from its source, is in [emulator
timing](../../tooling/emulator-timing.md). On mednafen, use the model with its own rules
(`gpu_cost.py`'s `med_ot_cost`), which read the GPU-bound entries `0.9` hblanks under at the
median over `303` passes; the DuckStation costs below read `20` over.

The GPU half has a model with no free constant
([`scripts/mednafen/gpu_cost.py`](../../../scripts/mednafen/gpu_cost.py), the same in the probe
library's `gpu_cost.lua`). It walks the table and prices each command on the v2 GPU's
measured costs as DuckStation's `gpu.cpp` records them: polygon setup by kind, a cycle a
shaded or textured pixel, half one for a flat one, a per-row term, rectangles by texture
depth, the fill. Each list node costs its DMA header and block (`dma.cpp`). A scanline is
`3413` video cycles, `3413 * 7 / 11` CPU cycles (psx-spx).

On Mednafen the GPU wait is the table's drawing and not an emulator quirk. Measured frame by frame
on mednafen ([`frame-cost-film.py`](../../../scripts/mednafen/frame-cost-film.py)) over seven
states, the GPU bounds `384` passes. On them the entry reads the model `8` hblanks under it at the
median (tenth to ninetieth percentile `-28` to `-1`), and `.86` of them land within `25`. Of the
`390` passes the CPU bounds, the model passes the entry by more than `25` on six.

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

The two emulators differ on the CPU, not on the GPU. A GPU wait only adds (`max`), so mednafen
reading a frame below PCSX-Redux means its CPU is cheaper. It is: the CPU word of a full party's
action reads `460` to `510` on mednafen against the table's `545` to `622` (about `.8`).
PCSX-Redux charges every instruction two cycles (`BIAS = 2` in its interpreter), where mednafen
models the instruction cache and memory waits. The retail interpreter's console clock, Mednafen's
model with the GTE's latency in, runs a battle pass at `.93` of PCSX-Redux's cycles (sd `.02` over
the strike and arts states; [a pass's
window](../../tooling/retail-frame-cost.md#a-passs-window-and-its-interrupts)), and a twelfth of a
pass is the CPU waiting on the GTE. No hardware document gives the game's own cycles per
instruction, so that half stays open ([open threads](../../reference/open-rev-eng-threads.md)).

A CD wait is a third term, and on PCSX-Redux the largest. Guilty Cross's arms 1 to 3 read `1632`
to `1700` hblanks of CPU on PCSX-Redux (step `4`) and `646` to `660` on mednafen (step `3`), with
the GPU near `540` on both. The arms play the cast's voice (`XA22`), and [the clip's stop
watch](frame-cost-cd.md#the-cd-stop-watch) takes the time.

<a id="the-consoles-clock"></a>
## Console clock

On a console's or Mednafen's timing the port prices a frame's CPU on that machine's clock
(`WorldToggles::battle_console_frame_cost` (`LEGAIA_BATTLE_CONSOLE_FRAME_COST=0` lowers it, on by
default)). The census's prices are PCSX-Redux's cycles, and the two machines part by routine, not
by one factor ([a Mednafen frame in the
interpreter](../../tooling/retail-frame-cost.md#a-mednafen-frame-in-the-interpreter)).

`console_cost` holds each of the grounded table's terms on the console clock, with `17.7`
hblanks of interrupts a vertical blank and the notes that blank keys ([below](#blanks-on-the-consoles-clock)); the pricing in force keeps its level and takes the frame's
own ratio of the two tables (`console_cost::rescale`), and the grounded pricing reads the console
table itself. On Mednafen's timing the clip's polls take `.22` of the frame and its entry is the
larger of that and the drawn table's GPU wait (`WorldToggles::battle_mednafen_gpu_wait`). A
console waits on its GPU too, but pricing the drawn table keeps a CPU copy of every mesh, so the
play hosts leave that half off. The PCSX-Redux timing reads none of it.

The Rage and steal recordings that check this are in the [case
notes](frame-cost-case-notes.md#evil-medallion-rage).

Three parts of a Mednafen pass fall away from its edges, each read off `frame-cost-film.py`'s
rows, which log the CD controller's own counters beside the frame:

- A shout loads its own pass. The clip player's `CdlSetloc` goes out `83` hblanks into the steal's
  commit pass (`20` and the `63` of its `"ME"` decode, the interpreter's clock at `FUN_8003D53C`).
  The sequencer `FUN_8003D764` sends nothing while the `CdlSeekL` runs; it completes about `200`
  hblanks later, `52` of them the sled's travel from `XA1` to `XA2`, and from there every command
  goes out of the last one's interrupt, the read's own as the stop watch's after it. Port:
  `battle_cd_drive::mednafen_clip_open_cycles` / `mednafen_clip_load_cycles`,
  `World::time_mednafen_shout`.
- A pass waits on the table before its own. The GPU draws the last pass's table while this one
  runs. The census prices a pass on the frame drawn last, so the wait beside it is the frame's
  before that (`BattleState::waited_table_cost`).
- A cue keys where the work ends. The frame end drains the sound ring before it waits ([the
  drain's vsync](../audio/pcm-cast.md#a-ring-cue-keys-at-its-frames-end)).

With all three the steal's passes run retail's state, step and vsync through both shouts. The
sound scores are in the [case notes](frame-cost-case-notes.md#evil-medallion-rage).

<a id="blanks-on-the-consoles-clock"></a>
### Vertical blanks on the console clock

A frame's window opens where the frame end's `VSync(n)` returns, behind the handler of the blank that
ended the wait. The next blank is therefore a field less that handler away, and the two machines'
edges differ by their handlers:

| Machine | Handler | First, second and third blank |
|---|---:|---|
| PCSX-Redux | `11.5` hblanks | `252`, `514`, `777` |
| Mednafen | `17.7` | `245`, `508`, `771` (`console_cost::FIRST_VBLANK_TENTHS`) |

On `235` unpolled passes of three Mednafen films, each seated in the interpreter, work of `489`
hblanks and up takes its second blank. Priced on PCSX-Redux's edges, frames of `489` to `495` stood a
handler short, on the wrong side of the step-`3` rung. A frame with work added to its price (an
art's decode) takes the handlers of the blanks it reaches as well (`with_added_work`).

The calc costs a console `1.22` times its PCSX-Redux cycles (`25` blanks, both clocks), and each
blank pays its own (`SCORE_CALC_MILLI`, `World::pass_blank_score`). Grade `capture` (Mednafen and
runner) for the levels, `disassembly` for the window.

#### Level of a quiet blank

A blank that keys no note costs `17.7` hblanks. The table gives Mednafen's CPU word `gp+0x3A8`
less the interpreter's console clock over the same pass, on four RAM films. A quiet pass is one
whose own blanks and neighbours' stand at the floor of the interpreter's vblank handler.

| Blanks in the pass | Quiet passes, median | Every pass, mean |
|---|---:|---:|
| one | `16.1` (`39` passes) | `18.3` |
| two | `35.3` (`15`) | `36.8` |
| three | `51.4` (`4`) | `54.2` |

A level read off every pass therefore already holds the score's mean calc, about two hblanks a
pass. The pricing used `18` hblanks a blank and `1.2` a frame, read that way, and charged the
counted notes beside them, so it paid for the average note twice. The constants are now the quiet
passes' (`VBLANK_IRQ_TENTHS`, `FRAME_IRQ_TENTHS`), and only a blank whose notes no host counts
takes the mean. The fitted price holds no second copy: its ratio divides by a PCSX-Redux price with
the mean calc in.

### Pacer and sinking bodies

Two ratios of the two clocks were a whole pass's average, for want of a state that held them:

| Term | Console over PCSX-Redux | Measured on |
|---|---:|---|
| The handler, the master driver and the pacer up to its `VSync(1)` | `1.608` (`20_500` cycles against `12_750`) | some three hundred passes of four RAM films |
| A sinking body's walk, `FUN_8002735C` and `FUN_8001C204` | `.686` | `273` objects of the sink that ends `party_battle_vahn_string_pre` |

At the old `.926` a sink stood `33` hblanks over the interpreter on most of its passes and `59` on
its first. Grade `capture` (runner).

### Work no census counts

Some of a pass's work is an event and not a thing drawn. On this clock each is charged to the pass
that runs it (`World::charge_pass_events`, `World::count_part_births`); PCSX-Redux's timing, whose
prices were fitted without them, charges the queue builder alone. The cycles are the interpreter's
on three Mednafen RAM films (`party_battle_vahn_string_pre`, `party_battle_noa_string_pre`,
`theeder_summon_mid_cast`, `241` passes).

| Event | Console cycles | Read on |
|---|---:|---|
| The seed arm `0x0C`, over the driver's usual pass | `18_200` | Noa's seed; Vahn's holds `3_500` more, the command window's last frame |
| A range poll of the walk onto the member's reach (`FUN_8004AD80`) | `503` | seven commits of `4` to `34` polls, linear to `30` cycles |
| A move-VM part's seating | `2_237` | eight spark bursts of thirteen parts |
| A side-band sector that lands inside the pass's work | `11_840` | `23` streaming passes of two films |

- The seed arm raises the name and target plaques (`FUN_801E6D84`), which measures both strings
  glyph by glyph.
- A burst can open on the pass an older one goes out on. The live count then stays where it was, so
  births are counted part by part.
- An art's commit walks onto its reach too, and its own constant
  (`frame_clock::ART_COMMIT_OWN_HBLANKS`) was read off commits that did. The pass pays the larger of
  the two.
- A sector's place in the pass comes from the stage walk's issue pass and the drive's seek law
  (`console_cost::with_read_sectors`). The three commands that issue a read are not priced.

Grade `capture` (runner) for the cycles, `disassembly` for the routines; the sector's cost is a line
through Mednafen's CPU word less the interpreter's.

### Dispatcher and pacer

The dispatcher `FUN_80043390` costs `428` cycles a call with its groups and `109` more for each group
whose leaf shares its lines of the instruction cache: bank 1's leaves of kinds 18 and 19 do, bank 2's
do not. Over the `241` passes that reads the dispatch to `249` cycles rms of a mean `32_500`. A
primitive loop's back edge is two cycles here and four on PCSX-Redux. The handler and the pacer cost
`21_400` cycles; the table had put the ratio of a `12_750`-cycle window on a term that holds
`10_500`. Grade `capture` (runner).

With these the console table reads Mednafen's CPU word on Noa's string at rms `5.2` hblanks (`10.3`
before), mean `-0.8`, and the fitted price at `11.7`, mean `+5.2`. The fitted price is `13` to `17`
hblanks high on both strings' approach.

### Arts queue builder on the seed pass

The pass that seeds a party member's attack (`0x0C`) runs the queue builder `FUN_801EED1C`, which
holds every group of the character's art bank against the arrows at each of the window's sixteen
starts. Noa's four arrows cost it `89_908` console cycles, `42` hblanks, and the one entry keeps the
ring up for the sixteen passes behind it. Its cost is its walk's steps on both clocks
(`grounded_cost::QUEUE_BUILD_CYCLES`, `legaia_art::BuilderWalk`), within `.4` of a hblank over random
strings held out of the solve. The pass that pays is the one that runs `0x0C`'s arm and leaves it:
seated in the interpreter, Noa's holds `43` hblanks more under the tick and the driver than the
passes beside it. PCSX-Redux's timing charges the pass that arrives in `0x0C`, one ahead. Grade
`disassembly` for the loops, `capture` (runner) for the cycles.

### Capture casts on their own frames

Every enemy cast's band runs on its own frames' cost
([enemy casts](arm-step-table.md#enemy-casts-priced-on-their-own-cost)). With
`WorldToggles::battle_capture_band_cost` down, only the casts `OWN_COST_CAPTURES` names do, on this
clock alone, and Glare (`0x3C`) is the only one named. The console table prices the census's frame, since the fitted price
stands on strike frames, and the clip's polls stretch it. Arm 1 works about `428` hblanks under its
line, on the interpreter over `zora_glare_petrify_pre`'s own frames. Mednafen's polls take that to
`586` and step `3`; a step table read off PCSX-Redux recordings held the arm at `2` on every machine.

On a console's poll share the arm stands on the rung. The interpreter's work comes to about `497`,
and the port prices most passes `495` to `506`, under the `508` at which the second blank opens. A
pass whose blank keys notes crosses it and costs `526`, and one such entry holds step `3` for
sixteen passes, so the arm runs `3` almost throughout. A price ten hblanks lower would run it at `2`,
and no console has been recorded. Grade `capture`, on an emulator.

<a id="the-console-twin"></a>
## Pricing on the console table alone

`WorldToggles::battle_console_twin_cost` (`LEGAIA_BATTLE_CONSOLE_TWIN=1`, off by default) prices a
census frame on the console twin `console_cost::frame_hblanks` alone. The default keeps the fitted
price's level and rescales it, except on a summon's opening and a capture band, which take the twin
([the opening](frame-cost-summon-films.md#sectors-in-the-price)). On the one string measured the fitted level is `6` to `22` hblanks
high. The toggle stays off because it lowers the one cast's `cast_corr` score:
its prices are the nearer ones a pass at a time, and a few hblanks short on the frames at the
step-`4` rung ([measurements](frame-cost-case-notes.md#console-twin-on-the-rage-string)). Grade `capture`.

A full party's quiet passes show the same level. On `noa_levelup_fight_pre` (Mednafen) the three
passes of state `0x0A` read `455` to `464` hblanks of CPU in retail, `457` to `460` on the twin and
`478` to `481` on the fitted price. The seed pass behind them carries `43` hblanks more on both
sides. Retail reads `500`, the twin `506`, and the fitted price `541`: it crosses the second
vertical blank, so that entry holds step `3` for sixteen passes where retail stays at `2`. The
fifty-four played battle films score the same on either pricing.

On those quiet passes the entry is the GPU's wait, not the CPU's: `466` to `468` in retail and `482`
on the port, whichever pricing runs. The cause of that difference is not known.

<a id="the-me-reader-on-the-consoles-clock"></a>
## Keyframe decoder on the console clock

The battle frame clock prices an art commit's `"ME"` decode (`FUN_8002B28C`) by the battle CD
timing (`frame_clock::me_decode_steps_work`).

| Timing | Cycles an instruction |
|---|---|
| PCSX-Redux | `2.275` |
| a console and Mednafen | `1.165` (`ME_DECODE_CONSOLE_CYCLES_PER_STEP_MILLI`) |

The first is the retail interpreter's clock over every `readef.DAT` entry and within `2%` of seven
breakpoint-traced calls in the battle-end films. The results sequencer's two heavy passes
add their own work on either timing.

The two emulators part on the CPU, not on the CD, the DMA or the interrupts. PCSX-Redux's interpreter charges two cycles an instruction and one a data access whatever the region. Mednafen (`1.29.0`, `psx/cpu.cpp`, `psx/psx.cpp`) runs code out of the R3000's 4 KiB instruction cache at one cycle an issued instruction, charges a line fill on a miss, overlaps a main-RAM load with the instructions after it until one reads its register, and charges nothing for a scratchpad load or a store. The reader's loop fits in the cache and its codec works out of the scratchpad, so it runs near one cycle an instruction there.

The retail interpreter's console clock (`psx_retail_exec::console_clock`) follows that model; over every `readef.DAT` entry it reads the reader at `1.153` to `1.186` cycles an instruction (`retail-exec`'s `the_archive_reader_costs_its_console_cycles`).

Mednafen recordings of five decode passes sit `11` to `50` hblanks over the modelled decode, for
reasons outside the decode ([measurements](frame-cost-case-notes.md#decode-passes-on-mednafen)).
Grade `capture` for the passes, the emulator's source for the model.

#### Passes of a battle's end

The voice banks' install and the results frame work `31` and `33` hblanks over the
passes beside them on this clock, without the decode. PCSX-Redux's traces read the same
(`frame_clock::VICTORY_BANK_PASS_WORK`). The interpreter runs them with `--cd-ack`, which answers
the drive and the SPU, so it leaves out one wait. Both passes install a sound bank, and
`FUN_8002630C` ends in `SsVabTransCompleted(1)` (`FUN_8006BBC8`), which spins until the bank's
transfer to the SPU is through. The transfer moves the VAB's VAG bodies in blocks of `0x40` bytes
(`FUN_80069B18`), and Mednafen `1.29.0` holds the channel `47` cycles behind each word it moves
(`psx/dma.cpp`, `RunChannelI`). That is `48` cycles a word: `109.9` hblanks for the `19648` bytes of
Noa's clip and `108.3` for the reward bank's `19344`. Mednafen's frame that installs Noa's clip costs
`546`, against `391` to `398` around it; the work, the transfer and the read's three commands make up
the difference. The port charges it on this clock (`console_cost::spu_bank_transfer_cycles`), off each
bank's own size table. The author's note beside the constant puts the machine's average nearer `69`
cycles, so a console's wait may be longer; none has been timed. PCSX-Redux ends the transfer inside the
call and pays nothing. A field install waits at the same rate ([its rate](../audio/bgm-swap.md#a-seeking-drive)), which the
port charges on Mednafen's timing only, not on a console's.

The transfer moves the fight's step. On `noa_levelup_fight_pre` it puts the install at `0x1FF` or over,
so the ring holds step `3` from there on retail and on the port, and the battle leaves for the map
`440` vsyncs past the end signal on both.

The load hold's two reads run at the drive's own law on this clock (`victory::victory_cd_wait_seeking`): the
clip `27.1` vsyncs for twelve sectors and `24.7` for six, polled at `28` and `26`, and the reward bank
`42.0` behind the clip's transfer, polled at `44` where the passes stay at two vsyncs and at `45` where
they go to three. Three Mednafen recordings read `28` / `28` / `26` and `45` / `45` / `44`. The passes
under the end's reads pay `5.5` hblanks a sector, as under a side-band slot. Grade `disassembly` for the
transfer, the emulator's source for its rate, `capture` for the frames.

A shout's commands load its own pass from its seek's end, and the port times them there. No console has been timed ([its frame cost](#a-real-consoles-frame-cost)): on hardware the rate is Mednafen's model of the cache.

<a id="a-real-consoles-frame-cost"></a>
## What a recording from hardware would settle

The port can price frames on PCSX-Redux's timing or on Mednafen's, and the two differ. No console has been recorded, so which of them hardware matches is an [open question](../../reference/open-rev-eng-threads.md#battle--rendering). A frame's entry is `max(cpu, dma + draw of the previous pass's table)`, counted from one vsync. Grade `capture`.

| Half | State |
|---|---|
| GPU | Modelled on the v2 GPU's measured costs with no free constant. It reads Mednafen's waits to `8` hblanks at the median ([cost of a frame on a console](#what-a-real-consoles-frame-costs)). |
| CD | PCSX-Redux's response time on the films, and psx-spx's average for a console in play ([the CD stop watch](frame-cost-cd.md#the-cd-stop-watch)). |
| CPU | Two cycles an instruction on PCSX-Redux; the R3000's cache, load and GTE timing on Mednafen. Whether hardware runs at Mednafen's rate is not known. |

### Console clock against the emulators

The retail interpreter's console clock prices the GTE as Mednafen does: a command runs its latency beside the CPU, and the next GTE access waits for it to finish. On that clock a battle pass's CPU window reads `.93` of its PCSX-Redux cycles (sd `.02`, `1740` passes of the strike and arts states), and `.85` without the latency ([a pass's window](../../tooling/retail-frame-cost.md#a-passs-window-and-its-interrupts)).

The ratio varies by routine, from `.64` for the ground grid to `1.39` for a culled primitive. A Mednafen film's frames, seated in the interpreter, read Mednafen's CPU word on that clock to about a hblank, with eighteen hblanks of interrupts a blank ([a Mednafen frame in the interpreter](../../tooling/retail-frame-cost.md#a-mednafen-frame-in-the-interpreter)). The engine prices both timings on it ([the console clock](#the-consoles-clock)), so nothing is left to explain on Mednafen's side. Grade `capture`.

### GPU wait

The GPU half counts what retail links. On `player_steal_skeleton_pre` (a Mednafen film, `frame-cost-film.py --ram-out`) the GPU limits the `0x1E` frames after Vahn's first shout. The CPU ends at `495`, `495` and `416` hblanks and the entries read `546`, `520` and `516`. The wait on Mednafen's rules, over a table of `2368..2378` polygons, reads `511..512`.

Retail's table links the bodies' faces whose `NCLIP` is zero, because the leaves cull a negative area only ([the dispatch table](../renderer.md#per-prim-dispatch-table-fun_80043390)). On one frame they are `172` of `1042` body packets. The host's drawn meshes leave them out, so the wait is priced on the census's linked packets ([the GPU wait on the census's packets](frame-cost-gpu.md#the-gpu-wait-on-the-censuss-packets)). The stage, grid and effects are still counted from the host's draws. Grade `capture`.

### Cues of the steal

The steal's ring cues agree with Mednafen's timing. A cue keys on the first blank after its drain. The art commit's pass carries the commit's own work beside its `"ME"` decode, so it takes three vsyncs at step `2`, as retail's does. Every ring cue of the steal keys on retail's vsync on the port's own clock, and its `cast` reads `.986` ([the steal's frames](../audio/pcm-drive.md#the-steals-frames-stand-on-a-rung), [settled](../../reference/re-settled-threads/battle/timing.md#threads)). Grade `capture` + `disassembly`.

### Next step

Log a real console's ring (`0x80084098`) with `gp+0x3A8` / `gp+0x3AC` through a full party's strike and a cast's voice, which decides both the CPU and the CD half. A strike with an art's commit in it would also read the [`"ME"` decode](#the-me-reader-on-the-consoles-clock).
