# Kernel differential: the tick-body walk and frame steps above 1

Part of [the retail kernel differential](../retail-kernel-differential.md), after [the cast
walks](cast-walks.md): the walk over the summons' tick bodies, and the cast walks run at larger
frame steps. The *frame step* is the number of vsyncs that one battle frame lasts. A *pass* is one
battle frame of a cast; the port runs it as one-vsync *ticks*.

## The tick-body walk

A summon's tick body is the routine that the battle re-enters on every pass while the cast plays.
`cast_theeder`'s walk runs a tick body from arm 0 to its end beside the band's module half
(`World::drive_summon_module_pass`) on retail's phase, like the [summon
walk](cast-walks.md#the-summon-band-shadow).

### Runs

- Each layout runs twice more mirrored. The sides are swapped, so the creature faces the other
  half-turn and every sine and cosine rounding fix-up runs both ways.
- Every layout runs once on the row as a group, and once on one seat with a monster fallen and one
  Stoned.
- Every wait is made to hold: the band's timer runs into the side-band arm, the creature's clip is
  held off its park, each struck monster plays its reaction for 250 passes, and a kill fades
  slowly.
- Each image's drive poll answers busy for its arm's first three passes, with the shadow's drive
  in flight.
- Every body also runs on a solo party: `ctx+0 = 1`, the roster bytes `0x8007BD10` of seats 1 and
  2 cleared (the group aim `FUN_801DCEAC` reads a party seat live on its byte), and the shadow
  seated on one party slot with the monsters straight after it, its target codes and scripted
  rolls mapped between the two seat spaces. This drives the loops over the party after the lead
  (`ctx+0 - 1`, PROT 0919's `0x801F8408`, PROT 0930's `0x801F7C18`).
- PROT 0917 (Barra) runs on two more layouts, its victim on a seat that the rolls leave standing
  and the row off the floor, with the side-band stage raised again once arm 1's TR y climb is
  through and the creature's word held up on arm `0xF`'s first spent passes.
- PROT 0925's arm 8 runs once on a scripted fight, which takes the round tail in place of the flee
  (`0x801F73F0`), over party rows with a member down and item turns with and without a turn left,
  against `spikefish_round_tail`.

### What is compared

After each pass these must match: the port's phase, the shot it builds (`FUN_801D829C`'s arguments
against the run's `camera_shot`), every seat's colour word, render flag, status word and HP, and
each monster's staged reaction and facing.

The walk also compares where the camera is headed. The walk's builder puts each shot on the camera
globals at once, and the shadow's battle camera stands on the globals as each pass opens, so the
directors read retail's live yaw, pitch, TR and focus (`World::feed_seru_cam`). The band's run
(its shot, drift, TR z store and nudge) on the globals that the pass opened on is compared with
the globals that retail's pass leaves. This covers the host's module half as well as the director,
and lets the walk drive PROT 0917 (Barra, whose arm 1 climbs the TR y that arm 0's shot stored)
and PROT 0922 (Puera, whose parts the walk hands out as it spawns them) through to Done.

Left out of the camera comparison (`camera_gaps` in the test) are PROT 0928's roll, PROT 0925's
arm 8 exit and PROT 0908's arm 8, where the creature stands on the victim. Theeder's arm-12 cone
is paced apart on purpose: it is tested on the port's step-4 ticks, so the pass that strikes a
seat is not compared, only that each seat the port strikes retail strikes and that both store the
same.

### Differences found

| Module | Arm | Retail |
|---|---|---|
| PROT 0904 (Theeder) | strike | Stores the full blue flash `0x3FF00000` (`lui 0x3ff0` at `0x801F7DA8`). The port stored `0x03FF0000`. |
| PROT 0904 (Theeder) | 13 | Retracts its trail once a pass. The World marks each battle frame's first tick (`TheederTrail::set_pass`); a fixed count of four ticks a pass had held the arm four times as long in one-vsync passes. |
| PROT 0906 (Gizam) | sweep | Sets its Venom bit on every seat that it reaches (`0x801F749C`) and turns the struck seats. The port set no bit, since the band feeds that body no roll, and turned none. |
| Zenoir | 6 | Turns its creature and its victim |
| PROT 0920 | 10 | Waits for the row. The port ended on the countdown. |
| Spoon | 8 | Reads its yaw as the pass opens (`0x801F84E0`), before the drain at `0x801F8520` |
| Gilium | `0x16` | Pulls on every pass, ahead of the word's test and through the row wait (`0x801F8A74..0x801F8AA0`). The port pulled only while the word ran. |
| PROT 0917 (Barra) | `0xF` | Waits on the creature's word, so the cast does not end before the fade (`0x801F816C..0x801F8174`) |
| PROT 0917 (Barra) | `0xC` | Leaves the focus on arm `0xB`'s cut, twice the victim's drop. The port zeroed it. |
| PROT 0934 (Ozma) | 5 to 9 | Reads the pass word `0x801FA408` for its low bit and bumps it once a pass (`0x801F6FAC..0x801F701C`), so the shake flips on every battle frame. The port flipped it every four vsyncs, which agrees at step 4 alone. |

Facing is compared on every pass over the summon and Seru bodies whose strikes turn their seats
(PROT 0905, 0908, 0916, 0920, 0921, 0923, 0927, 0930, 0932, 0934; [the cast-module page's
table](../../subsystems/cast-module/notes-seru.md#a-strike-turns-the-seat-it-hits)), on runs that
the summon walk's fold does not make.

## Both walks at frame steps above 1

A console's battle CD timing gives battle frames of 2 vsyncs and more, and the engine's own clock
runs Zenoir's arms 8 to 12 at step 4 in a PCSX-paced cast. Both walks therefore run every body at
frame steps 1, 2, 3 and 4: retail's step byte `0x1F800393`, the director's `frame_step` and the
shadow's battle frame clock.

The shadow's pass is the host's (`World::drive_summon_module_frame`, `World::module_pass` over
`delta` one-vsync ticks, stopping on the tick where an arm hands over). The summon walk runs its
director the same way, feeds the live yaw, pitch, TR and the creature's cursor between ticks, and
applies the rest of the pass's drift and nudge after a handing tick, as the host does
(`World::drift_rest_of_pass`). At step 1 every tick is a pass.

### Rules for a pass longer than one tick

The differences that appear only above step 1 are places where the port did on every tick what
retail does once a pass. Each is fixed from the disassembly and falls under one of these rules.

#### Gate words

A gate reads the word that the pass opened on. Retail tests a word once, ahead of its drain
(`if (word > 0) { word -= drain; <push>; busy }`), and takes that branch for the whole pass. Run
per tick, a later tick found the word spent and pushed nothing, or left the arm a pass early. The
host latches the word (`ModuleCamState::latch_pass_word`) and the gates read it (`pass_word`).

| Where | Detail |
|---|---|
| Slippery's arms 1 to 3 and last arm, Iota's drained arms, Gilium's `counted_if_positive`, Puera's drifts, Spoon's and Ultimate Rave's pushes, the poll hold's spent test | read `pass_word` |
| Barra's arm 1 climb | tests its TR y the same way (`pass_tr_y`) |
| Drained pushes of Gimard, Theeder, Gizam, Gola Gola, Palma, Mule and Meta | inside the word's `blez` |
| Puera's arm 4 slide | `0x801F6E40`; carries the creature past `0x80` at step 3 |
| Gilium's arm 4 rise | its pass stores `z = 0x400` and scale `0x1000` (`0x801F718C` / `0x801F71A4`) |
| Puera's arm 8 cursor | a word tested against the pass's whole step decides on the opening tick (`slt` on `scalar * delta` at `0x801F714C`, `Gate::RampDown`) |

Barra's arm 6 arc is the exception and tests the pass's end word (`slti 0xa1`).

#### Aim of a shot

A shot aims on the word as the pass opened it. Ultimate Rave's arm 4 sweep, Barra's arm `0xF`
ease, Puera's arm 12 and Spoon's arm 8 aim on the same word on every tick. Barra's arm `0xF` reads
its word unclamped (`0x801F8084`).

#### Stores owed at a hand-over

The tick that hands over to the next arm owes the rest of the pass. Retail makes a store of the
whole `scalar * delta` in one pass, often ahead of the gate that leaves the arm.

| Cast | Stores owed |
|---|---|
| Mule | arm 3 and 4 anchor and count |
| Zenoir | arm 9, `0xA`, `0xB` and `0xC` lift; arm 7 word ahead of its tween |
| Jedo | arm 5 and 6 creature advance |
| Iota | arm 1 drain; arm 9 sink and shrink |
| Gilium | arm 1 drain |
| Gola Gola | hit-arm yaw (the shot reads the global after the pass's whole drift) |
| Mushura | arms 6 to 8 creature run |
| Puera | arm 4 slide; arm 12 sink; arm `0xB` sink of `2 * scalar * delta` ahead of its gate (`0x801F7330..0x801F734C`) |
| Terra | arms `0x13` / `0x14` creature walk and row turn |
| Juggernaut | arm 19 walk |
| Barra | arm `0xD` ramp and word; arm `0xE` flight |
| Ozma | arms 5 and 8 shake rise |
| Spikefish | arm 8 adds `step << 3` to the creature's shatter word (`spikefish_shatter_add`) |
| Gimard | arm 4 sinks the creature by `step * scalar` (`0x801F6E78..0x801F6E94`). Settle arm 12 adds `2 * step * scalar` to the shatter word on every pass, the one that stores `0xFF` included (`0x801F7698` falls into the add at `0x801F76A4`; `gimard_shatter_add`, run at steps 1 to 4 by `gimards_settle_arm_breaks_the_creature_up_as_retail_does`). |
| Aluru | arms `0x12` / `0x13` band growth |
| Dark Typhoon | arm 3 sinks the vortex records by `-12 * step` a pass ahead of its gate (`0x801F71C0..0x801F721C`) |

Dark Typhoon's handing tick had walked once, which left the vortex `12` short of retail's `-0x300`
and the swirl a row low through the rest of the cast. The part walk of the held ticks
(`ModulePassMoves::parts`, the deltas of `CapturePartWrite` on the axes that it stores no position
of) repeats for the rest of a handing pass beside the seat moves
(`World::repeat_module_seat_moves`). An axis that the handing tick stores takes none: arm 2 parks
the vortex at `(0, 0x300)` on its pass.

#### Stored values

A value that is stored outright is not repeated for the rest of the pass: Aluru's arm 6 yaw store
(`set_yaw`) and Jedo's arm `0x1E` TR y. A poll that holds an arm about to pass had also kept that
tick's rest-of-pass drain (`polled_countdown`), so Slippery's side-band arm 1 drained `3 p` a
pass, where retail drains `2 p`.

#### Routines that run once a pass

These run on one tick of the pass:

- Mule's arm 16 wave walks the front, lifts and rolls the row and strikes once, on the tick that
  ends the pass. Per tick it rolled damage twice a pass at step 2.
- Iota's arm 9 pulls each plane coordinate once a pass, a positive one down a step and then a
  negative one up a step, so a coordinate under one step stands still. Per tick it walked to zero.
- Fatal Decision scales every drain, spin, spread and snap by the step once a pass. Per tick, arm
  7's slowdown spun on each tick's drained word and the wheel could stop on another slot. The host
  runs the body on the pass's opening tick at the pass's step (`World::run_fatal_decision`).

#### Order inside the pass

 Mushura's arms 7 and 8 move the creature before the exit's cut reads it (`sh v1,0x38(s4)` at
 `0x801F72EC`, the cut at `0x801F7400`), so the host runs them ahead of the director. Arm 9 steps
 the victim back `0xCA` (`0x801F7494`) before it turns the creature onto it (`0x801F7578`).

### Other differences by module

- **Meta.** Arm 6's exit stores TR y `0x3A0` and TR z `0x720` (`0x801F70BC..0x801F70C4`). At step
  1 the drift happens to land there.
- **Puera.** Arm `0x13` places the creature off the word that its pass has drained, unclamped
  (`0x801F81C4`), so a pass that overshoots zero carries it past the end. Arm `0x18`'s row wait
  had let go on the port's cap (`SETTLE_TICK_LIMIT`) before a slow fade ended; the cap counts
  battle frames and not vsyncs.
- **PROT 0947.** Arm 3 aims on the pass's drained word off the blade that the pass opened on
  (`0x801F70C4..0x801F7104`), and arm 4 runs the blade by `sin * step >> 6` once a pass
  (`0x801F752C..0x801F7594`). The port's trail was off retail's points above step 1.
- **PROT 0956.** Arm 3 adds `4 * scalar * step` to the parts' level once a pass and leaves on a
  level past `0x1000` (`slti 0x1001` at `0x801F7130`). The port left on reaching it, a pass early
  at any step.
- **Nighto (PROT 0907).** The kill leg, arm `0xE`, drains its halfword by the pass's
  `scalar * step` (`0x801F7E98..0x801F7EB4`). The port drained the whole pass on every tick, so
  above step 1 a resisted instant death ran its wait one and a half to two and a half times too
  fast. It runs on the walk's fallen runs and odd-step live runs: arm 0's fork word `0x801F8534`
  is zeroed, and on the fallen runs the resist word `0x801F853C` too. The leg's hold on the
  victim's fade is the tick body's, so the walk leaves that arm's pace to the band shadow.

### Waits on a dead victim

Aluru's arm `0x14` and Barra's arm `0xF` wait on a dead victim's colour word alone (`lw v0,4(s3)`
/ `bnez` at `0x801F8870` in PROT 0916 and `0x801F81A4` in PROT 0917), and on a live victim's clip
`+0x1D9` reading idle. The word eases out only under the defeat fade, which the commit's
monster-death arm starts at the knockdown's end (`0x8004B66C`). The port had also let both arms go
on the down clip, which above step 1 came before the fade's end.

A dead body left lit outside the fade is put into it by the battle fade pass
(`DEAD_IDLE_FADE_PASSES`), so the wait always ends. `STEP_GAPS`, the test's list of arms that
differ above step 1, is empty.

### Other tests at several steps

| Test | Steps |
|---|---|
| `mule_wave`, 600 rounds; the wave's damage, spirit and XP compared live | 1, 2, 3 |
| `ozma_ladder`, PROT 0934's arm `0x18` hit ladder | 1, 2, 3 |
| `chain_ticks`: summon tick bodies' phase walk, and the chain bodies with every tick's seat writes, the calls that the host stages once a pass and the countdown word that retail's passing pass leaves | 1 to 4 |
| Spoon and Vera heal arms | random |
| `capture_curse`, the single Curse | 1 to 4 |
| `fatal_outcomes`, Fatal Decision's phase chain | 1 to 4 |
| Spikefish's arm 8 on words either side of its drain | 1 to 4 |
| `command_prompts`: the battle open's intro hold, whose per-vsync ticks must end inside retail's last held pass, and the idle orbit | 1 to 4 |

In the capture-side walks each pass runs as the host runs it: `step` one-vsync ticks of the
director with the countdown's rest `step - 1 - i`, stopping on the tick that passes. The step-3
runs drive Mule's backdrop follow on a negative pitch both ways (`0x801F8B80`).

The idle orbit is the battle tick's. On the round prompt, the flee confirm and the commit confirm
the prologue turns the shared yaw `0x8007B792` by `2 * step` (`0x801D078C..0x801D07CC`), and
`BattleCamera`'s Menu phase takes the turn over on the same pass. The ring and the attack-mode
prompt leave the word alone; on their frames the action state machine turns it.

## Case notes by module

The modules below run as paced directors or have comparisons of their own.

### Gimard (PROT 0903)

Its CD word `0x8007BDB0` is idle, so arm 2 stores the creature stream's `7` itself. Its arm 11
range poll `FUN_8004E2F0(7, victim)` answers out of reach on the arm's first calls, and the
shadow's walk-in reads the same answer. Arm 11 skips a Stoned victim (`andi 4` / `bne` at
`0x801F7494..0x801F749C`): no roll, no reaction and no turn onto the creature. The host's fold
struck and turned it; Gimard is in `STONE_SKIPPING_HITS`.

### Kemaro (PROT 0918)

Its part handles are real, so the spear's `+0x16` that arm `0x11` frames on is the part's own. Its
arm `0xE` framing call `FUN_801F0348` runs live, since arm `0x12` and the shots after it read the
depth that it stores.

- The creature grows in. Arm 4's seat leaves the node scale `+0x72` at `0` (`0x801F7204`), and arm
  6 adds `4 * scalar * step` a pass, clamped to `0x1000` (`0x801F7328..0x801F73B0`). The port drew
  it at full size.
- Arm 13 reads its word once a pass, ahead of the drain (`0x801F7C2C`, drain at `0x801F7DA0`). Its
  spawns and its creature walk start on the pass that opens at or under `scalar << 5`, and the
  walk steps the whole pass, the leaving one included. The port started a pass early, ended a pass
  short and spawned the records again on the leaving tick.
- Arm 8's height and pitch read the same opening word at every frame step.
- Arm `0x12`'s hit stages no clip, a kill's knockdown included (`0x801F87A4..0x801F8834`). The
  fold staged the knockdown (`module_fold_unstaged`).
- Arm `0x12` stands monsters `0x4B` and `0xB3` at `z = -0x600` (`0x801F86B8..0x801F86E0`). In a
  scripted fight, arm `0x13` lays a victim that the spear killed half a unit in front of the
  caster (`0x801F89BC..0x801F8A48`).

### Spoon (PROT 0919)

Arm 2's pass seats the creature and its five parts together (`0x801F6DA8..0x801F6E5C`); the port
seated the parts a pass later, on arm 3. It gives the creature its colour word `0xFFFFF` after the
installer's reset (`0x801F6DB0..0x801F6DD4`). Arm 4's twenty eye parts sit on the arm's cut angles
(`a1 = sp+0x20`, `SpawnAnchor::CreatureOnShot`), not on the creature's.

The walk seeds the battle context's five eye poses `ctx[+0x6F4]` with offsets of both signs and
turns the caster off the axis. It then compares every eye part's `+0x14..+0x18` through arms 4 to
7 against `spoon_eye_seat`, the kernel that `World::seat_spoon_eye_parts` places them with.

### Aluru (PROT 0916)

The summon walk runs a lone-monster layout and compares the module's band packets (every `AddPrim`
of arms `0x11..0x13` and the tpage that its `SetDrawMode` takes) against `aluru_band_prims` at the
spread that its director leaves each pass on. Its fallen and odd-step live runs take the kill path
(the verdict word `0x801F9010` at `0`). On a kill, arm `0x12` skips its wrapper (`0x801F8598`), so
the victim plays no hit reaction, takes no spirit and gets no impact store (`0x801F8684`). The
port's fold had run.

### Water Crystals (PROT 0949)

This is a single-body module that runs at its image's own entry. Arm 0 hides the monster row by
its count (`3 .. 3 + ctx[+0x01]`, `0x801F6D98..0x801F6E04`) and arm 5 shows it again, so a fifth
monster at seat 7 hides and shows with the rest. The port's seven-seat walk left it standing. Arm
5 waits on the victim (`0x801F7438..0x801F7478`): a live one idle, a fallen one on clip `8` or
faded out, which the port's victim settle reads (`CaptureVictimSettle::RestOrFaded`). The walk
also drives its hit past the victim's HP and a victim radius past its framing cap.

### Row settles

The chain-body walk holds a row settle as well as the victim's: PROT 0935's arm 6 over the row
that its target names (`0x801F7E2C..0x801F7F50`) and PROT 0936's arm 8 over the party
(`0x801F7B18..0x801F7B90`), one seat busy at a time, with fallen monsters lit until the hold ends.
PROT 0937's arm 7 settles once its fourth hit has landed (`0x801F8098`, `0x801F77AC`). Its step-3
walks run 2, 3, 4, 4, so a word of whole scalars overshoots its gate.

### Thunder Storm, PROT 0933 and Terra

- Thunder Storm's party sweep rolls the seats that are alive and out of Stone (`0x801F74E8` /
  `0x801F74FC`), and the host's fold strikes the same ones. A Stoned seat stays whole and does not
  react, and a roll past HP leaves a seat on `0`. Arm 6's pool level (`0x801F78B8..0x801F78E0`) is
  compared with the director's on a part standing in the pool.
- PROT 0933's two whirl records are seated in the part pool beside the module's own part, with the
  same two in the shadow's scene, and each pass's `+0x7A`, `+0x16` and retire are compared.
- Terra's orbit radius takes `|sin(a) * x| + |cos(a) * z'|` off the seat that its arm 0 copied,
  with `z' = z - 0x613`. Every seat of both seat families stands at `z` from 600 to 1400, so the
  second product's fix-ups never run (`terras_orbit_products_keep_their_sign_on_every_seat`).

### Rumble

The chain-body walk compares the rumble words every pass against `module_rumble_due`, with the
Battles vibration row `0x800845C8` off on the odd-seeded walks. Genocidal Cannon's arms 7 and 9
store arm `0xB`'s rumble, because both leave through its tail (`j 0x801F77E0` at `0x801F73B8` /
`0x801F75A0`). The port shook the pad on one arm of the three.
