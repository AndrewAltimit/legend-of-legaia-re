# Frame step: summon frames

Part of [battle stage and camera](../battle-stage-camera.md). Case notes on three questions about the length of a summon's frames: what a full party adds to them, what the opening costs on Mednafen's timing, and which frames outlast their step.

Terms: a *hblank* is the unit of cost, `263` to a vsync. A *pass* is one run of the battle's per-frame logic, and its *step* is the number of vsyncs it lasts. The step is set by the dearest of the last sixteen frame costs (the *ring*), at thresholds of `0xF1`, `0x1FF` and `0x2D1` hblanks. The rest are defined in [frame cost vocabulary](frame-cost-census.md#words-the-pricing-passages-use).

## A full party's cost on a summon arm

A summon's band is priced on its frames' counted work, which holds the hidden members' ticks
([summons on their own cost](arm-step-table.md#a-summon-on-its-own-cost)). What follows measures what
the party adds and why no separate term is added to a recorded step.

Each hidden party member adds work to every frame of a summon: together `8` to `9` hblanks, which a voiced arm stretches about threefold. A summon that runs at the lone caster's cost can play some of its arms a step too fast in a full party. An *arm* is one state of the cast module's script.

### Work of the hidden members

Hidden members are not drawn, but their per-frame ticks still run. Six full-party recordings were compared with the lone caster's. Every clamped arm reads the same. Some arms under the clamp cost `14`..`25` hblanks more, and four cost `29`..`135` more: Barra's arms 3 and 4 in both fights, Gimard's arm 6 and Iota's arm 3 ([the arm step table](arm-step-table.md#what-the-arm-step-table-is)). An arm that runs past the lone recording's length in a longer fight also runs its tail on the closing frame's row (Gimard's arm 12). Grade `capture`.

The extra work is the bodies' own ticks. The retail runner priced states from inside Barra's arm 3 (`retail-exec battle-cost --mode parts` / `spans`, the lone caster's and Gala's on `battle_kor_spoon_strike`). The two frames call every routine and link every primitive the same number of times, except for these two, which add `8` to `9` hblanks of interrupt-free work:

| Routine | Runs | Lone | Full party |
|---|---|---|---|
| Battle anim tick `FUN_80047430` | once a body | `2` | `5` |
| Facial animator `FUN_8004C7B4`, with its MoveImages | once a party member, inside the tick | `1` | `3` |

The voice clip multiplies that work by about three. A `--cd-trace` recording of each cast has the clip's stop watch at `.64` to `.67` of every frame of arms 3 to 6 on both sides, so the work is about a third of the frame's cost. Arm 4 works `84` hblanks alone and `95` in a full party, and costs `235` and `277`. The dear first frames of arm 3 also carry the fight's stage. Grade `capture`.

Drawing is not the source: hiding the members stops their draws and leaves their ticks running ([the arm table](arm-step-table.md#what-the-arm-step-table-is)).

### The party on the console clock

Eight summons are recorded on Mednafen with a full party
([play-clock films](../../tooling/cast-sequence-oracle/play-clock.md#cost-of-a-summons-arms)), so the
hidden members' ticks are in those costs. Of `28` arms, sixteen read the step the console's table
holds and seven straddle a rung. Swordie's arms `2`, `4` and `5` and Orb's `5` stood a rung off and
take the recording's step. The other modules have no such recording. Grade `capture`.

<a id="next-step-for-the-partys-cost"></a>
### The party's cost as a price

The port does not add the hidden members' work on PCSX-Redux's timing. Tables with the lone caster's costs were built from the lone recordings and the term added to them: `8` to `9` hblanks, about `25` under a voice line, on every pass that stands that close under a threshold. Five full-party recordings do not support it: Barra, Zenoir and Iota on `battle_tower_swordie_strike`, and the lippian and spikefish flutes. *Change* is an arm's median cost in the full party's recording less the lone one's.

| Arms | Change | What moves it |
|---|---|---|
| The stage hidden, a voice line playing (Barra `3`, `4`; lippian `3` to `6`; spikefish `3`, `4`) | `+31` to `+61` | the ticks, about `25` of it |
| The stage shown (Barra `5` to `11`; Zenoir `6`, `7`; lippian `9`, `10`) | `-32` to `-62` | the fight's stage and enemies |
| Iota's `3` and `11` | `+33` and `+78` | untraced |

The recordings are of other fights than the lone ones, so the stage's share outweighs the party's. Barra's share of passes on retail's step falls from `.908` to `.870` with the unvoiced term, and to `.734` with the voiced one. Added only where the stage is hidden, the term corrects `3` of `2311` passes. Pricing each arm on the port's own census, with the lone recording's remainder added, lifts the spikefish flute (`.908` to `.980`) and lowers the other four (Zenoir most, `.924` to `.838`). A summon with its own price ([Gimard's](frame-cost-cd.md)) counts the bodies as every other frame does. Grade `capture`.

The arms that draw nothing of the module's need no added term. Their frames are the stage, the
enemies and the ticks, which the census prices whole, and with a full party up they run on that price
([the floor](arm-step-table.md#floor-under-an-arms-step)).

The arms that do draw the module's own effects are priced the same way, on the effects' counted
cycles.

## A summon's opening on Mednafen

The opening states of a summon are `0x33` (the close-up), `0x34` (the flash) and `0x35` after it. Mednafen models the CPU's cache, load and GTE timing, so its openings test the port's price on a clock PCSX-Redux does not have. A wrong step here also moves everything after it in the cast.

The retail interpreter accounts for Mednafen's frames, and the port's census counts what retail links. Priced on that census, the port runs retail's steps on Nighto and Swordie. The opening is priced on the [console table](frame-cost-console.md#pricing-on-the-console-table-alone) itself, which carries the end of Theeder's close-up over the second vertical blank as retail's does.

### Retail's frames

Frame-stepped Mednafen recordings of Theeder's and Nighto's openings (`frame-cost-film.py --ram-out`, `captures/film-retail/_w76-s4c/mednafen-0x34/`) were seated frame by frame in the retail interpreter (`battle-cost --frame-image --console-clock --mode irq`). It reads Mednafen's CPU word `gp+0x3A8` through `0x34` to within `5` hblanks on one-blank frames and `20` under on two-blank ones; Mednafen adds eighteen hblanks a blank ([a Mednafen frame](../../tooling/retail-frame-cost.md#a-mednafen-frame-in-the-interpreter)). Grade `capture`.

| Summon | Cost of the flash | Steps |
|---|---|---|
| Theeder | `371` falling to `149` | `3` for sixteen passes past the close-up's last `531`, then `2` |
| Nighto | `202` falling to `86` | `3` for a pass, then `2`, ending on `1` |

### What the flash links

The census links what retail links under the flash. Held at the same place in the cast, the port's census and retail's table read:

| Source | Packets linked, pass by pass |
|---|---|
| Port | `506`, `505`, `498`, `462`, `449`, `437`, `422` |
| Retail | `507`, `471`, `461`, `444`, `428`, `398` |

Both drop to the backdrop's `40` / `41` on the same pass, when the caster's body leaves the draw tick (`FUN_8001ADA4` stops calling the body draw `FUN_80048A08`; seated in the interpreter, `--mode groups`), and both fall to `24` / `25` by `0x35`.

The place matters because the Mednafen state is saved about `22` vsyncs into `0x34` and not on its first pass. The caster's cast clip loops on cursors `128..136` and leaves the loop `20` vsyncs before `0x35` on Mednafen, the port and PCSX-Redux alike, and `0x34` runs `60` vsyncs on the port and on PCSX-Redux's Nighto film (`_w69-seru/films/s85`). Before that place the port's `1031` packets are three bodies the close-up still frames, and the recording has no frame of them. From it on, retail draws the caster's body alone. Every other body keeps its lit word (`0x20080200` until `0x35`'s hide) and the draw tick leaves it out, as the port's draw plan does a pass or two later. Grade `capture`.

### The port's steps

The census prices the opening on the console clock by default (`WorldToggles::battle_summon_opening_census`; `LEGAIA_BATTLE_SUMMON_OPENING_CENSUS=0` turns it off). The table gives the share of vsyncs through `0x33..0x35` on retail's step, against the four Mednafen recordings (`_w73-s21/mednafen-summons`, aligned on `0x35`'s entry). Grade `capture`.

| Summon | Census | The band's table row | Flash |
|---|---|---|---|
| Nighto | `.797` | `.464` | `3` to `33` vsyncs before `0x35` (retail `34`), then `2`, entering `0x35` at `1` |
| Swordie | `.895` | `.737` | falls to `1` `13` vsyncs before (retail `16`) |
| Theeder | `.688` | `.645` | falls to `2` `44` vsyncs before (retail `16`) |
| Orb | `.942` | `.942` | |

With the band's table row (`measured_frame_cost`'s full-party row, read off PCSX-Redux's steps), a plain run on Mednafen's drive (`LEGAIA_BATTLE_CD_TIMING=mednafen`, the cast-sequence recorder `LEGAIA_DIAG_CAST_SEQ`) prices both close-ups `505` then `460` and both flashes a flat `460..462`: Theeder's flash runs `3` for four passes and then `2`, and Nighto's `2` throughout.

On a seeking drive, the side-band stage drops `-1` to `5` vsyncs past the module's arm 1 on Orb, Theeder, Nighto and Swordie, where retail drops it `-1` to `9` past ([the side-band token](../cast-module/cast-voice.md#the-side-band-token)). Grade `capture`.

The default ladder seed plays the same with the census pricing and without it: part C reaches `35` of `35` milestones on its first attempt with no reload either way, and part B `140` of `140`. The `rand()` stream differs from the Caruban fight on, so the frames differ (the credits at `17598124` against `18041330`). Grade `capture`.

### The end of Theeder's close-up

Retail's last close-up passes climb `488`, `499`, `505`, `506` and `531`, and the `531` holds step `3` for sixteen more passes, to `16` vsyncs before `0x35`. The census prices the same passes `476..489` on the console clock (`501..509` on PCSX-Redux's), and its last dear pass is the close-up's first. The linked counts agree there (`1574` and `1351` against retail's `1591` and `1350`), so the difference is work the census does not count. It has three parts. Grade `capture`.

| Part | Size | Evidence |
|---|---|---|
| The `summon.dat` read | about `1.9` hblanks a sector, at `2.5` sectors a vsync | The interpreter, which has no drive, is `13`, `15`, `19` and `14` hblanks short on passes while the drive streams the slot's sectors (`DriveStatus 5`), and `-7..+0` on passes with the drive paused or seeking (`2911`, `2912`, `2916`, `2922`). |
| One more vertical blank, on the last pass | eighteen hblanks | The word `530` is `37` over the interpreter's `493`, where the streaming passes before it are `13` to `19` over. Those are caught working on one vsync edge and waiting in `VSync` on the next; the `530` pass is caught working on two (`23840`, `23841`). The `19` hblanks of streaming carry it past the second edge. |
| The census's own price | about `10` hblanks | `476..480` against the interpreter's `486..493` on the same passes. |

The measurements come from a frame-stepped recording of those passes with RAM images (`captures/film-retail/_w76-s4d/mednafen-theeder-tail/`), each image seated in the interpreter (`battle-cost --frame-image --console-clock --mode irq --pad-exchange`).

A sector term alone would not change the step. It lifts the port's passes to about `495`, under the `512` threshold and short of the second edge. The port crosses both only with the census's ten hblanks added as well.

### Explanations ruled out

- The port's price as the source of the opposite steps that the still comparison showed. The retail-compare child seats the capture's step (`LEGAIA_BATTLE_FRAME_STEP='3,51'` on Theeder, `'3,52'` on Nighto) with the party cost step off, and those seats are the `2` and `3` it reported. Grade `capture`.
- The `CdlPause` behind the slot's last sector. At vsync `23842` the `530` word is already written and the CPU waits in `VSync`, with the drive still reading (`DriveStatus 5`, command `6`) and the cast still in `0x33`; the pause appears in the next row, with the next pass drawing. That pass reads `454` against the interpreter's `451`, and the second slot's last pass `8` over, so neither the command nor its first response costs a visible wait. Grade `capture`.
- Mednafen as a source for the pause's completion time. `Command_Pause` (`src/psx/cdc.cpp`) writes the first response and returns the delay to the second as `1124584` cycles, plus `CurSector * 42596 / 4500` for the head's place on the disc, plus a random `0..100000` (`PSX_GetRandU32`), doubled at single speed. The source marks it as an approximation. The figure can move by up to `100000` cycles (`0.18` vsyncs) between two runs of one frame, and only a console can price it. Grade `docs`.

### The blank that decides Theeder's step

Theeder's step followed from where the port put the second vertical blank. It stood at PCSX-Redux's `514` hblanks, where a console's clock puts it at `508` ([blanks on the console clock](frame-cost-console.md#blanks-on-the-consoles-clock)). With the blank there, Theeder's flash runs `22` passes at a mean step of `2.90`, where retail runs `23` at `2.75`; on the old edge it ran `28` at `2.30`. Nighto's steps do not move. The shares in the table under [the port's steps](#the-ports-steps) were measured on the old edge. Grade `capture`.

### Theeder's opening on the player's-timing film

`theeder_summon_mid_cast`, filmed on from the state's gate with the close-up moving as it does in
play, prices its last eleven `0x33` passes `451` to `506` hblanks where Mednafen's eight cost `482`
to `531`. No pass reaches the `512` rung near the flash, so the ring falls to step `2` after seven
passes of `0x34`, where Mednafen's `531` holds `3` for sixteen. The two parts of that
gap are the ones [above](#the-end-of-theeders-close-up), the sectors and the census's own level, and
either alone leaves the pass under the rung. Grade `capture`.

### Sectors in the price

A console's and Mednafen's timing price each sector that lands inside a pass's own work at `11_840`
cycles, `5.5` hblanks
([work no census counts](frame-cost-console.md#work-no-census-counts)). The `1.9` above is the same
time over every sector of the pass, those that land in its wait included.

With the sectors the fitted price reads the last close-up passes `504` to `507`, a hblank or two
under the `508` at which the second blank opens, and the flash falls early. The fitted price's level
was fitted on strike frames, and a close-up is not one: three bodies fill the view. The port
therefore prices `0x33` and `0x34` on the console table, whose units are the routines' own cycles.
Theeder's film reads `.915` of vsyncs on retail's step against `.617` on the fitted price, with
the flash at retail's `23` passes (`28` before) and the camera on retail's throughout. A second,
longer recording of the cast gains `.07` on either timing, and no other play-clock film moves. What is left is the arrival arm behind the flash, three vsyncs
short. Grade `capture`.

## Frames that outlast their step

A frame lasts longer than its step when its work is not done by the step's last vertical blank. `VSync` waits on the step the frame before stored (`0x8001719C..0x800171D8`), so this happens on the first frame of a costlier run: its own cost lifts the step, and that step applies to the next frame. The length is the [span law](frame-step.md#frame-span)'s, `max(step, (cost + 6) / 263 + 1)`. Grade `disassembly`.

Two films show it on an ordinary frame. Costs are in hblanks. Grade `capture`.

| Film | State | Step | Cost | Vsyncs |
|---|---|---|---|---|
| Nighto's Eye Beam | `0x2B` | `2` | `537` | `3` |
| | `0x2B` | `3` | `814` | `4` |
| Songi's Genocidal Cannon | the pass that leaves `0x70` | `1` | `532` | `3` |
| | the pass that leaves `0x71` | `2` | `545` | `3` |

A step track names each such frame with `over=n`. `cast-sequence.py` writes the word (`over_vsyncs`) where the frame's cost and its length on the recording agree. The length has to be timed off the frame driver's `rand()` draw, which follows the wait: the frame counter moves ahead of the wait, so a length read off the counter shows a vsync long and then a vsync short at every change of step. The ring clamps an entry of `0x2D0` or more to `0x2BC`, which hides its cost. Such a frame is marked where it ran one vsync over a step under `4`, as Eye Beam's second does.

With the marks, Eye Beam's `0x2B` runs retail's `113` vsyncs, every pass of Genocidal Cannon from `0x71` on starts on retail's vsync, and both films read `1.0000`. None of the `148` gate films that gain a mark falls.

The camera counter `ctx[+0x6DA]` steps once in a frame however long the frame lasts: over the three vsyncs of Genocidal Cannon's `532` it holds `1920`, and the next pass stores `1924`. The port holds it on a step-`1` frame's later vsyncs too (`BattleCamera::sync_step_phase`).

When the pass is priced by the port, the length depends on the price. A frame that the [per-fight offset](frame-cost-fight-offset.md) puts on the other side of `520` or `783` hblanks gets the wrong number of vsyncs.
