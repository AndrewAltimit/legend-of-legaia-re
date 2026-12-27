# Kernel differential: the tick-body walk and frame steps above 1

Part of [the retail kernel differential](../retail-kernel-differential.md), after [the cast
walks](cast-walks.md): the walk over the summons' tick bodies, and the cast walks run at larger
frame steps. The *frame step* is the number of vsyncs that one battle frame lasts. A *pass* is one
battle frame of a cast; the port runs it as one-vsync *ticks*.

## The tick-body walk

A summon's tick body is the routine that the battle calls on every pass while the cast plays.
`cast_theeder`'s walk runs a tick body from arm 0 to its end beside the band's module half
(`World::drive_summon_module_pass`) on retail's phase, like the [summon
walk](cast-walks.md#the-summon-band-shadow).

### Runs

- Each layout also runs twice mirrored. The sides are swapped, so the creature faces the opposite
  way and every rounding correction of a sine or cosine is tested with both signs.
- Every layout runs once with the whole row as the target, and once with a single target, one dead
  monster and one Stoned.
- Every wait is made to last: the band's timer keeps running into the side-band arm, the
  creature's clip ends late, each struck monster plays its reaction for 250 passes, and a killed
  monster fades slowly.
- Each image's drive poll returns "busy" for its arm's first three passes, and the shadow's drive
  is busy for the same time.
- Every body also runs with a party of one. `ctx+0` is `1` and the roster bytes `0x8007BD10` of
  seats 1 and 2 are cleared, because the group aim `FUN_801DCEAC` treats a party seat as occupied
  if its byte is set. The shadow has one party slot with the monsters directly after it, so its
  target codes and scripted rolls are converted between the two seat numberings. These runs test
  the loops over the party after the lead (`ctx+0 - 1`, PROT 0919's `0x801F8408`, PROT 0930's
  `0x801F7C18`).
- PROT 0917 (Barra) runs on two more layouts, one with its victim on a seat that survives the
  rolls and one with the row off the floor. In these the side-band stage is set again after arm
  1's TR y climb, and the creature's word stays set for the first passes of arm `0xF` after its
  countdown.
- PROT 0925's arm 8 runs once in a scripted fight, where it runs the end of the round
  (`0x801F73F0`) instead of the flee. It is compared with `spikefish_round_tail`, over party rows
  with a dead member and item turns with and without a turn left.

### Compared values

After each pass these must match: the port's phase, the shot it builds (`FUN_801D829C`'s arguments
against the run's `camera_shot`), every seat's colour word, render flag, status word and HP, and
each monster's staged reaction and facing.

The walk also compares the camera's target position. The walk's builder writes each shot to the
camera globals at once. The shadow's battle camera is set to the globals at the start of each
pass, so the directors read retail's current yaw, pitch, TR and focus (`World::feed_seru_cam`).
The band then applies its shot, drift, TR z store and nudge to these globals, and the result is
compared with the globals after retail's pass. This covers the host's module half as well as the
director. It also allows the walk to run two more modules to Done: PROT 0917 (Barra), whose arm 1
climbs from the TR y that arm 0's shot stored, and PROT 0922 (Puera), whose parts the walk
provides as they are spawned.

The camera comparison leaves out PROT 0928's roll, PROT 0925's arm 8 exit and PROT 0908's arm 8,
where the creature stands on the victim (`camera_gaps` in the test). The timing of Theeder's
arm-12 cone differs from retail's on purpose, because the port tests the cone on its step-4 ticks.
For this arm the test does not compare the pass on which a seat is struck. It checks that retail
strikes each seat that the port strikes and that both store the same values.

### Differences found

| Module | Arm | Retail |
|---|---|---|
| PROT 0904 (Theeder) | strike | Stores the full blue flash `0x3FF00000` (`lui 0x3ff0` at `0x801F7DA8`). The port stored `0x03FF0000`. |
| PROT 0904 (Theeder) | 13 | Retracts its trail once a pass. The World marks each battle frame's first tick (`TheederTrail::set_pass`). The port used a fixed count of four ticks a pass, so the arm took four times as long in one-vsync passes. |
| PROT 0906 (Gizam) | sweep | Sets its Venom bit on every seat that it reaches (`0x801F749C`) and turns the struck seats. The port did not set the bit, because the band gives that body no roll, and did not turn the seats. |
| Zenoir | 6 | Turns its creature and its victim |
| PROT 0920 | 10 | Waits for the row. The port ended on the countdown. |
| Spoon | 8 | Reads its yaw at the start of the pass (`0x801F84E0`), before the drain at `0x801F8520` |
| Gilium | `0x16` | Pulls on every pass, before the word's test and during the wait for the row (`0x801F8A74..0x801F8AA0`). The port pulled only while the word ran. |
| PROT 0917 (Barra) | `0xF` | Waits on the creature's word, so the cast does not end before the fade (`0x801F816C..0x801F8174`) |
| PROT 0917 (Barra) | `0xC` | Keeps the focus of arm `0xB`'s cut, twice the victim's drop. The port set it to zero. |
| PROT 0934 (Ozma) | 5 to 9 | Uses the low bit of the pass word `0x801FA408` and adds one to the word each pass (`0x801F6FAC..0x801F701C`), so the shake changes direction on every battle frame. The port changed it every four vsyncs, which is right only at step 4. |

Facing is compared on every pass for the summon and Seru bodies whose strikes turn the struck
seats (PROT 0905, 0908, 0916, 0920, 0921, 0923, 0927, 0930, 0932, 0934; [the cast-module page's
table](../../subsystems/cast-module/notes-seru.md#a-strike-turns-the-seat-it-hits)), on runs that
the summon walk's fold does not make.

## Frame steps above 1

On a console, CD timing gives battle frames of 2 vsyncs and more, and the engine's own clock runs
Zenoir's arms 8 to 12 at step 4 in a PCSX-paced cast. The summon walk and the tick-body walk
therefore run every body at frame steps 1, 2, 3 and 4. The step is set in retail's step byte
`0x1F800393`, the director's `frame_step` and the shadow's battle frame clock.

The shadow runs its pass with the host's code (`World::drive_summon_module_frame`):
`World::module_pass` runs `delta` one-vsync ticks and stops at the tick on which an arm ends. On
this page that tick is the arm's *last tick*. The summon walk runs its director the same way and
gives it the current yaw, pitch, TR and the creature's cursor between ticks. After an arm's last
tick it applies the rest of the pass's drift and nudge, as the host does
(`World::drift_rest_of_pass`). At step 1 every tick is a pass.

### Rules for a pass longer than one tick

The differences that appear only above step 1 are places where the port did something on every
tick that retail does once a pass. Each was fixed from the disassembly and falls under one of
these rules.

#### Gates test the word from the start of the pass

A gate is the test that decides whether an arm goes on or ends. It uses the value that the word
has at the start of the pass. Retail tests the word once, before it drains it (`if (word > 0) {
word -= drain; <push>; busy }`), and that decision is valid for the whole pass. When the port
tested on every tick, a later tick could find that the word had run out. It then moved nothing, or
ended the arm a pass early. The host now saves the word at the start of the pass
(`ModuleCamState::latch_pass_word`), and the gates read the saved value (`pass_word`).

| Where | Detail |
|---|---|
| Slippery's arms 1 to 3 and last arm, Iota's arms with a drain, Gilium's `counted_if_positive`, Puera's drifts, Spoon's and Ultimate Rave's pushes, the poll wait's test for a finished word | read `pass_word` |
| Barra's arm 1 climb | tests its TR y the same way (`pass_tr_y`) |
| Pushes of Gimard, Theeder, Gizam, Gola Gola, Palma, Mule and Meta that go with a drain | inside the word's `blez` |
| Puera's arm 4 slide | `0x801F6E40`; moves the creature past `0x80` at step 3 |
| Gilium's arm 4 rise | its pass stores `z = 0x400` and scale `0x1000` (`0x801F718C` / `0x801F71A4`) |
| Puera's arm 8 cursor | the word is compared with the pass's whole step, so the first tick decides (`slt` on `scalar * delta` at `0x801F714C`, `Gate::RampDown`) |

Barra's arm 6 arc is the exception and tests the word at the end of the pass (`slti 0xa1`).

#### Camera shots also use the word from the start of the pass

In Ultimate Rave's arm 4 sweep, Barra's arm `0xF` ease, Puera's arm 12 and Spoon's arm 8, the shot
is aimed with the same word on every tick of the pass. Barra's arm `0xF` reads its word unclamped
(`0x801F8084`).

#### Movement on the last pass of an arm

In retail, one pass moves a value by the whole `scalar * delta`, often before the gate that ends
the arm. When an arm of the port ends in the middle of a pass, its last tick therefore has to add
the movement of the ticks that no longer run.

| Cast | Movement to complete |
|---|---|
| Mule | arm 3 and 4 anchor and count |
| Zenoir | arm 9, `0xA`, `0xB` and `0xC` lift; arm 7 word before its tween |
| Jedo | arm 5 and 6 creature advance |
| Iota | arm 1 drain; arm 9 sink and shrink |
| Gilium | arm 1 drain |
| Gola Gola | hit-arm yaw (the shot reads the global after the pass's whole drift) |
| Mushura | arms 6 to 8 creature run |
| Puera | arm 4 slide; arm 12 sink; arm `0xB` sink of `2 * scalar * delta` before its gate (`0x801F7330..0x801F734C`) |
| Terra | arms `0x13` / `0x14` creature walk and row turn |
| Juggernaut | arm 19 walk |
| Barra | arm `0xD` ramp and word; arm `0xE` flight |
| Ozma | arms 5 and 8 shake rise |
| Spikefish | arm 8 adds `step << 3` to the creature's shatter word (`spikefish_shatter_add`) |
| Gimard | arm 4 sinks the creature by `step * scalar` (`0x801F6E78..0x801F6E94`). Arm 12 (the settle) adds `2 * step * scalar` to the shatter word on every pass, including the one that stores `0xFF` (`0x801F7698` falls into the add at `0x801F76A4`; `gimard_shatter_add`, run at steps 1 to 4 by `gimards_settle_arm_breaks_the_creature_up_as_retail_does`). |
| Aluru | arms `0x12` / `0x13` band growth |
| Dark Typhoon | arm 3 sinks the vortex records by `-12 * step` a pass before its gate (`0x801F71C0..0x801F721C`) |

In Dark Typhoon, the last tick of the arm moved the vortex only once. This left it `12` short of
retail's `-0x300`, and the swirl was a row too low for the rest of the cast. The host now repeats
the movement of the effect parts for the rest of the pass (`ModulePassMoves::parts`), together
with the seat moves (`World::repeat_module_seat_moves`). It uses the deltas of `CapturePartWrite`,
on the axes for which no position is stored. If the last tick stores a position on an axis, no
movement is added there. Arm 2, for example, puts the vortex at `(0, 0x300)` on its pass.

#### Stored values

A value that is stored directly is not repeated for the rest of the pass. Examples are Aluru's arm
6 yaw store (`set_yaw`) and Jedo's arm `0x1E` TR y. There was a similar error where a poll makes
an arm wait that was about to end: the port still applied that tick's drain for the rest of the
pass (`polled_countdown`). Slippery's side-band arm 1 therefore drained `3 p` a pass, where retail
drains `2 p`.

#### Routines that run once a pass

These run on only one tick of the pass:

- Mule's arm 16 wave moves the front, lifts and rolls the row and strikes once, on the tick that
  ends the pass. When it ran on every tick, it rolled damage twice a pass at step 2.
- Iota's arm 9 pulls each plane coordinate once a pass. It moves a positive one down a step and
  then a negative one up a step, so a coordinate smaller than one step ends where it was. When it
  ran on every tick, the coordinate went to zero.
- Fatal Decision scales every drain, spin, spread and snap by the step once a pass. When it ran on
  every tick, arm 7's slowdown used a different word on each tick, and the wheel could stop on
  another slot. The host runs the body on the first tick of the pass with the pass's step
  (`World::run_fatal_decision`).

#### Order inside the pass

 Mushura's arms 7 and 8 move the creature before the exit's cut reads it (`sh v1,0x38(s4)` at
 `0x801F72EC`, the cut at `0x801F7400`), so the host runs them before the director. Arm 9 moves
 the victim back by `0xCA` (`0x801F7494`) before it turns the creature to face it (`0x801F7578`).

### Other differences by module

- **Meta.** Arm 6's exit stores TR y `0x3A0` and TR z `0x720` (`0x801F70BC..0x801F70C4`). At step
  1 the drift happens to end on the same values.
- **Puera.** Arm `0x13` places the creature with the word after the pass's drain, without a clamp
  (`0x801F81C4`), so a pass that goes below zero moves it past the end. Arm `0x18`'s wait for the
  row used to end at the port's time limit (`SETTLE_TICK_LIMIT`) before a slow fade had finished.
  The limit now counts battle frames and not vsyncs.
- **PROT 0947.** Arm 3 aims with the word after the pass's drain and with the blade's position at
  the start of the pass (`0x801F70C4..0x801F7104`). Arm 4 moves the blade by `sin * step >> 6`
  once a pass (`0x801F752C..0x801F7594`). Above step 1, the port's trail points differed from
  retail's.
- **PROT 0956.** Arm 3 adds `4 * scalar * step` to the parts' level once a pass and ends when the
  level is above `0x1000` (`slti 0x1001` at `0x801F7130`). The port ended when the level reached
  that value, a pass early at any step.
- **Nighto (PROT 0907).** Arm `0xE`, the branch for a kill, drains its halfword by the pass's
  `scalar * step` (`0x801F7E98..0x801F7EB4`). The port drained the whole pass on every tick, so
  above step 1 the wait after a resisted instant death ran one and a half to two and a half times
  too fast. The branch runs on the walk's fallen runs and odd-step live runs, where arm 0's fork
  word `0x801F8534` is set to zero. On the fallen runs the resist word `0x801F853C` is zero too.
  The tick body makes this arm wait for the victim's fade, so its timing is compared in the band
  shadow and not in this walk.

### Waits on a dead victim

For a dead victim, Aluru's arm `0x14` and Barra's arm `0xF` wait only for the colour word to reach
zero (`lw v0,4(s3)` / `bnez` at `0x801F8870` in PROT 0916 and `0x801F81A4` in PROT 0917). For a
live victim they wait until the clip `+0x1D9` is idle. Only the defeat fade brings the word to
zero, and the commit's monster-death arm starts that fade at the end of the knockdown
(`0x8004B66C`). The port also ended both arms on the down clip, which above step 1 came before the
end of the fade.

If a dead body is still visible and not fading, the battle fade pass starts its fade
(`DEAD_IDLE_FADE_PASSES`), so the wait always ends. No arm is known to differ above step 1:
`STEP_GAPS`, the test's list of such arms, is empty.

### Other tests at several steps

| Test | Steps |
|---|---|
| `mule_wave`, 600 rounds; the wave's damage, spirit and XP compared with the real damage wrapper | 1, 2, 3 |
| `ozma_ladder`, PROT 0934's arm `0x18` hit ladder | 1, 2, 3 |
| `chain_ticks`: summon tick bodies' phase walk, and the chain bodies with every tick's seat writes, the calls that the host stages once a pass and the countdown word after the last pass of an arm in retail | 1 to 4 |
| Spoon and Vera heal arms | random |
| `capture_curse`, the single Curse | 1 to 4 |
| `fatal_outcomes`, Fatal Decision's phase chain | 1 to 4 |
| Spikefish's arm 8 on words either side of its drain | 1 to 4 |
| `command_prompts`: the wait of the battle intro, whose per-vsync ticks must end inside the last pass of retail's wait, and the idle orbit | 1 to 4 |

In the capture-side walks, each pass runs as in the host: `step` one-vsync ticks of the director,
with `step - 1 - i` ticks left in the countdown, stopping at the arm's last tick. The step-3 runs
test Mule's backdrop follow at a negative pitch in both directions (`0x801F8B80`).

The battle tick turns the camera in the idle orbit. On the round prompt, the flee confirm and the
commit confirm, the prologue turns the shared yaw `0x8007B792` by `2 * step`
(`0x801D078C..0x801D07CC`), and `BattleCamera`'s Menu phase continues the turn on the same pass.
The ring and the attack-mode prompt do not change the word. On their frames the action state
machine turns it.

## Case notes by module

In the modules below, the port's director sets the timing, or a separate test compares them.

### Gimard (PROT 0903)

Its CD word `0x8007BDB0` is idle, so arm 2 stores the creature stream's `7` itself. Its arm 11
range poll `FUN_8004E2F0(7, victim)` returns "out of reach" on the arm's first calls, and the
shadow gets the same result as its creature walks in. Arm 11 skips a Stoned victim (`andi 4` /
`bne` at `0x801F7494..0x801F749C`), which gets no roll and no reaction and does not turn to face
the creature. The host's fold struck and turned it. Gimard is now in `STONE_SKIPPING_HITS`.

### Kemaro (PROT 0918)

The walk gives this module real part handles, so arm `0x11` frames the shot with the spear part's
own `+0x16`. Its arm `0xE` framing call `FUN_801F0348` is not a stub, because arm `0x12` and the
shots after it read the depth that it stores.

- The creature grows as it appears. Arm 4 seats it with the node scale `+0x72` at `0`
  (`0x801F7204`), and arm 6 adds `4 * scalar * step` a pass, clamped to `0x1000`
  (`0x801F7328..0x801F73B0`). The port drew it at full size.
- Arm 13 reads its word once a pass, before the drain (`0x801F7C2C`, drain at `0x801F7DA0`). Its
  spawns and its creature's walk start on the pass that begins with the word at or below `scalar
  << 5`, and the creature walks for the whole of each pass, including the last. The port started a
  pass early, ended a pass short and spawned the records again on the last tick.
- Arm 8's height and pitch also use the word from the start of the pass, at every frame step.
- Arm `0x12`'s hit stages no clip, not even the knockdown of a kill (`0x801F87A4..0x801F8834`).
  The fold staged the knockdown (`module_fold_unstaged`).
- Arm `0x12` puts monsters `0x4B` and `0xB3` at `z = -0x600` (`0x801F86B8..0x801F86E0`). In a
  scripted fight, arm `0x13` puts a victim that the spear killed half a unit in front of the
  caster (`0x801F89BC..0x801F8A48`).

### Spoon (PROT 0919)

Arm 2's pass seats the creature and its five parts together (`0x801F6DA8..0x801F6E5C`). The port
seated the parts a pass later, on arm 3. Arm 2 gives the creature its colour word `0xFFFFF` after
the installer's reset (`0x801F6DB0..0x801F6DD4`). Arm 4's twenty eye parts use the angles of the
arm's camera cut (`a1 = sp+0x20`, `SpawnAnchor::CreatureOnShot`), not the creature's.

The walk sets the battle context's five eye poses `ctx[+0x6F4]` to offsets of both signs and turns
the caster away from the axis. In arms 4 to 7 it then compares every eye part's `+0x14..+0x18`
with `spoon_eye_seat`, the kernel that `World::seat_spoon_eye_parts` uses to place them.

### Aluru (PROT 0916)

The summon walk runs a layout with a single monster. It compares the drawing packets of the
module's band effect (every `AddPrim` of arms `0x11..0x13` and the tpage passed to `SetDrawMode`)
with `aluru_band_prims`, at the spread that the director has at the end of each pass. Its fallen
and odd-step live runs follow the kill path (the verdict word `0x801F9010` at `0`). On a kill, arm
`0x12` skips its wrapper (`0x801F8598`), so the victim plays no hit reaction, gains no spirit and
gets no impact store (`0x801F8684`). The port ran its fold here.

### Water Crystals (PROT 0949)

This module has a single body, which starts at its image's own entry. Arm 0 hides as many monster
seats as the row has (`3 .. 3 + ctx[+0x01]`, `0x801F6D98..0x801F6E04`) and arm 5 shows them again,
so a fifth monster at seat 7 is hidden and shown with the rest. The port's loop over seven seats
left it visible. Arm 5 waits for the victim (`0x801F7438..0x801F7478`) until a live one is idle,
or a fallen one is on clip `8` or faded out. The port tests the same condition
(`CaptureVictimSettle::RestOrFaded`). The walk also tests a hit above the victim's HP and a victim
radius above the framing cap.

### Row settles

A *settle* is the wait at the end of an arm until the struck seats have finished their reactions.
The chain-body walk also tests settles that wait for a whole row. These are PROT 0935's arm 6, for
the row that its target names (`0x801F7E2C..0x801F7F50`), and PROT 0936's arm 8, for the party
(`0x801F7B18..0x801F7B90`). One seat is busy at a time, and fallen monsters stay visible until the
wait ends. PROT 0937's arm 7 settles after its fourth hit (`0x801F8098`, `0x801F77AC`). Its step-3
walks use steps of 2, 3, 4, 4, so that a word that is a multiple of the scalar goes past its gate.

### Thunder Storm, PROT 0933 and Terra

- Thunder Storm's party sweep rolls the seats that are alive and out of Stone (`0x801F74E8` /
  `0x801F74FC`), and the host's fold strikes the same ones. A Stoned seat takes no damage and does
  not react, and a roll above HP leaves a seat at `0`. Arm 6's pool level
  (`0x801F78B8..0x801F78E0`) is compared with the director's, using a part that is in the pool.
- PROT 0933's two whirl records are put in the part pool beside the module's own part, and the
  same two are in the shadow's scene. Each pass compares their `+0x7A` and `+0x16` and the pass on
  which they retire.
- Terra's orbit radius is `|sin(a) * x| + |cos(a) * z'|`, from the seat that its arm 0 copied,
  with `z' = z - 0x613`. Every seat of both seat families has a `z` from 600 to 1400, so the
  second product's sign corrections never run
  (`terras_orbit_products_keep_their_sign_on_every_seat`).

### Rumble

The chain-body walk compares the rumble words every pass against `module_rumble_due`, with the
Battles vibration option `0x800845C8` off on the walks with an odd seed. Genocidal Cannon's arms 7
and 9 store arm `0xB`'s rumble, because both end through its tail (`j 0x801F77E0` at `0x801F73B8`
/ `0x801F75A0`). The port vibrated the pad on only one of the three arms.
