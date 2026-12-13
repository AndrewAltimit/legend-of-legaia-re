# Kernel differential: the tick-body walk and frame steps above 1

Part of [the retail kernel differential](../retail-kernel-differential.md): the tick-body walk and both walks run at frame steps above 1.

## The tick-body walk

`cast_theeder`'s walk runs a tick body from arm 0 to its end beside the band's module half
(`World::drive_summon_module_pass`) on retail's phase, like the summon walk, and adds what that walk holds still. Each
layout runs twice more mirrored (the sides swapped, so the creature faces the other half-turn and every sine and
cosine rounding fix-up runs both ways), and every layout runs once on the row as a group and once on one seat with a
monster fallen and one Stoned, the band's timer running into the side-band arm, the creature's clip held off its park,
each struck monster playing its reaction for 250 passes and a kill fading slowly, so every wait on them holds; each image's drive poll answers busy for its arm's first three passes, with the shadow's drive in flight, as in the summon walk. After
each pass the port's phase, the shot it builds (`FUN_801D829C`'s arguments against the run's `camera_shot`), every
seat's colour word, render flag, status word and HP, and each monster's staged reaction and facing must match.

Over PROT 0904 (Theeder) and 0906 (Gizam) it found Theeder's strike word `0x3FF00000` (`lui 0x3ff0` at `0x801F7DA8`,
the full blue flash) stored as `0x03FF0000`, Gizam's Venom bit on every seat its sweep reaches (`0x801F749C`) never
set, since the band feeds that body no roll, and Gizam's struck seats left unturned. Theeder's trail retracts once a pass on both
sides: the World marks each battle frame's first tick (`TheederTrail::set_pass`), so the port leaves arm 13 on
retail's pass, where a fixed count of four ticks a pass held the walk's one-vsync passes four times as long. One place
paces apart on purpose and is walked through: Theeder's arm-12 cone is tested on the port's step-4 ticks, so which pass strikes a seat is not compared, only that each
seat the port strikes retail strikes and that both store the same. Over the summon and Seru bodies whose strikes
turn their seats (PROT 0905, 0908, 0916, 0920, 0921, 0923, 0927, 0930, 0932, 0934) it compares every pass's facing
([the cast-module page's table](../../subsystems/cast-module/notes-seru.md#a-strike-turns-the-seat-it-hits)), on runs the summon
walk's fold does not make, and found Zenoir's arm 6 turning neither its creature nor its victim and PROT 0920's arm
10 ending on its countdown where retail waits for the row.

The walk's builder lands each shot on the camera globals at once, as the summon walk's does, and the shadow's
battle camera stands on the globals as each pass opens, so the directors read retail's live yaw, pitch, TR and
focus (`World::feed_seru_cam`). After every pass it compares where the camera is headed: the band's run (its shot,
drift, TR z store and nudge) on the globals the pass opened on, against the globals retail's pass leaves. That
puts the summon directors' camera beside the host's module half, not the director alone, and lets the walk drive
PROT 0917 (Barra, whose arm 1 climbs the TR y global arm 0's shot stored) and PROT 0922 (Puera, whose parts the
walk hands out as it spawns them) through to Done. It found Spoon's arm 8 yaw read off the word after the pass's
drain, where retail reads it as the pass opens (`0x801F84E0`, the drain at `0x801F8520`), and Gilium's arm `0x16`
pull made only while its word ran, where retail pulls on every pass ahead of the word's test
(`0x801F8A74..0x801F8AA0`), through the row wait. PROT 0917 runs on two more layouts, its victim on a seat
the rolls leave standing and the row off the floor, with the side-band stage raised again once arm 1's TR y climb
is through and the creature's word held up on arm `0xF`'s first spent passes. It found Barra's arm `0xF` ending
the cast before the creature had faded (retail waits on its word, `0x801F816C..0x801F8174`) and arm `0xC`'s
stores zeroing the focus, which retail leaves on arm `0xB`'s cut, twice the victim's drop. Every body also runs
on a solo party: `ctx+0 = 1`, the roster bytes `0x8007BD10` of seats 1 and 2 cleared (the group aim
`FUN_801DCEAC` reads a party seat live on its byte), and the shadow seated on one party slot with the monsters
straight after it, its target codes and scripted rolls mapped between the two seat spaces. That drives the loops
over the party after the lead (`ctx+0 - 1`, PROT 0919's `0x801F8408`, PROT 0930's `0x801F7C18`). Beside the walk,
PROT 0925's arm 8 runs once on a scripted fight, which takes the round tail in place of the flee
(`0x801F73F0`), over party rows with a member down and item turns with and without a turn left, against
`spikefish_round_tail`. Three parts stay out (`camera_gaps` in the test): PROT 0928's
roll, PROT 0925's arm 8 exit and PROT 0908's arm 8 (the creature stood on the victim). PROT 0934's shake TR y is
compared: arms 5 to 9 read the pass word `0x801FA408` for its low bit and bump it once a pass
(`0x801F6FAC..0x801F701C`), so the shake flips on every battle frame at any step, where the port had flipped it
every four vsyncs and agreed with retail at step 4 alone.

## Both walks at frame steps above 1

A console's battle CD timing runs battle frames of 2 vsyncs and more, and the engine's own clock runs Zenoir's arms
8 to 12 at step 4 in a PCSX-paced cast, so both walks run every body at frame steps 1, 2, 3 and 4: retail's step byte `0x1F800393`, the director's `frame_step` and the shadow's battle frame clock. The
shadow's pass is the host's (`World::drive_summon_module_frame`, `World::module_pass` over `delta` one-vsync ticks,
stopping on the tick an arm hands over). The summon walk runs its director the same way, feeding the live yaw,
pitch, TR and the creature's cursor between ticks, and lands the owed ticks' drift and nudge after a handing tick
as the host does (`World::drift_rest_of_pass`). At step 1 every tick is a pass, so the step-1 runs are unchanged.

What only shows above step 1 are places where a port written in one-vsync ticks does per tick what retail does once
a pass. The walks found these, each fixed from the disassembly:

- A gate that tests its word once, ahead of its drain (`if (word > 0) { word -= drain; <push>; busy }`), takes
  its branch for the whole pass on the word the pass opened on. Run per tick, a later tick of the pass found the
  word spent and pushed nothing, or left the arm a pass early. The host latches that word
  (`ModuleCamState::latch_pass_word`) and those gates read it (`pass_word`): Slippery's arms 1 to 3 and last arm,
  Iota's drained arms, Gilium's `counted_if_positive`, Puera's drifts, Spoon's and Ultimate Rave's pushes, and the
  poll hold's spent test. Barra's arm 1 climb tests its TR y the same way (`pass_tr_y`).
- A shot aimed on the word ahead of the pass's drain aims on that same word on every tick: Ultimate Rave's arm 4
  sweep, Barra's arm `0xF` ease, Puera's arm 12 and Spoon's arm 8.
- A store retail makes by the whole `scalar * delta` in one pass is owed for the rest of the pass by the tick that
  hands over: Mule's arm 3 and 4 anchor and count, Zenoir's arm 9, `0xA`, `0xB` and `0xC` lift, Jedo's arm 5 and
  6 creature advance, Iota's arm 1 drain and arm 9 sink and shrink, and Gilium's arm 1 drain.
- A poll that holds an arm about to pass kept that tick's rest-of-pass drain (`polled_countdown`), so Slippery's
  side-band arm 1 drained `3 p` a pass where retail drains `2 p`.
- Mule's arm 16 wave struck on every tick, two damage rolls a pass at step 2. It now walks the front, lifts and
  rolls the row and strikes once, on the tick that ends the pass.
- Iota's arm 9 pulls each plane coordinate once a pass, a positive one down a step and then a negative one up a
  step, so a coordinate under one step stands still where the per-tick pull walked it to zero.

A second round traced every arm still apart above step 1:

- A gate that tests its word against the pass's whole step, or a model word stepped by it, decides on the pass's
  opening tick: Puera's arm 8 cursor (`slt` on `scalar * delta` at `0x801F714C`, `Gate::RampDown`).
- Stores the handing tick still owed for its pass: Gola Gola's hit-arm yaw (the shot reads the global after the
  pass's whole drift), Zenoir's arm 7 word ahead of its tween, Mushura's arms 6 to 8 creature run, Puera's arm 4
  slide and arm 12 sink, Terra's arms `0x13` / `0x14` creature walk and row turn, Juggernaut's arm 19 walk, Barra's
  arm `0xD` ramp and word and arm `0xE` flight, Ozma's arms 5 and 8 shake rise.
- Moves inside a word's `blez` take the branch the pass's opening word picks: Puera's arm 4 slide (`0x801F6E40`,
  which carries the creature past `0x80` at step 3), Gilium's arm 4 rise (its pass stores `z = 0x400` and scale
  `0x1000`, `0x801F718C` / `0x801F71A4`), and the drained pushes of Gimard, Theeder, Gizam, Gola Gola, Palma, Mule and
  Meta; Barra's arm 6 arc tests the pass's end word (`slti 0xa1`).
- A stored value travels as a drift that the rest of the pass owes nothing more of: Aluru's arm 6 yaw store
  (`set_yaw`), Jedo's arm `0x1E` TR y.
- Order: Mushura's arms 7 and 8 move the creature before the exit's cut reads it (`sh v1,0x38(s4)` at
  `0x801F72EC`, the cut at `0x801F7400`), so the host runs them ahead of the director; arm 9 steps the victim back
  `0xCA` (`0x801F7494`) before it turns the creature onto it (`0x801F7578`).
- Missing stores: Meta's arm 6 exit stores TR y `0x3A0` and TR z `0x720` (`0x801F70BC..0x801F70C4`), where the
  drift happens to land at step 1. Barra's arm `0xF` ease reads its word unclamped (`0x801F8084`).

The step-4 runs found Puera's arm `0xB` sink and arm `0x13` placement short of retail's: arm `0xB` sinks the
creature by the pass's whole `2 * scalar * delta` ahead of its gate (`0x801F7330..0x801F734C`), so the tick that
leaves owes the rest of the pass's sink, and arm `0x13` places it off the word its pass has drained, unclamped
(`0x801F81C4`), so a pass that overshoots zero carries it past the end. They also found Puera's arm `0x18` row
wait letting go on the port's cap (`SETTLE_TICK_LIMIT`) before a slow fade ended: the cap counts battle frames, not
vsyncs, so a slower frame step cuts no wait short.

A capture arm's part walk is owed the same way. Dark Typhoon's arm 3 sinks the vortex records
`-12 * step` a pass ahead of its gate (`0x801F71C0..0x801F721C`); a handing tick that walked once
parked the vortex `12` short of retail's `-0x300` and the swirl a row low through the rest of the cast.
The held ticks' part walk (`ModulePassMoves::parts`, the deltas of `CapturePartWrite` on the axes it
stores no position of) repeats for the rest of a handing pass beside the seat moves
(`World::repeat_module_seat_moves`), and an axis the handing tick stores takes none (arm 2 parks the
vortex at `(0, 0x300)` on its pass).

`STEP_GAPS` is empty. Aluru's arm `0x14` and Barra's arm `0xF` wait on a dead victim's colour word alone
(`lw v0,4(s3)` / `bnez` at `0x801F8870` in PROT 0916 and `0x801F81A4` in PROT 0917; a live victim on its clip
`+0x1D9` reading idle), a word that eases out only under the defeat fade the commit's monster-death arm arms at the
knockdown's end (`0x8004B66C`). The port had also let both arms go on the down clip, which above step 1 came in
ahead of the fade's end; the arms wait out the fade as retail does. A dead body standing lit outside the fade
is put into it by the battle fade pass (`DEAD_IDLE_FADE_PASSES`), so the wait always lets go. With the step-3
runs, Mule's backdrop follow on a negative pitch (`0x801F8B80`) is driven both ways. `mule_wave` runs its 600
rounds at steps 1, 2 and 3, the wave's damage, spirit and XP compared live at each, and so does `ozma_ladder` over
PROT 0934's arm `0x18` hit ladder. The summon tick bodies' phase walk (`chain_ticks`) runs at steps 1 to 4, and
the Spoon and Vera heal arms at a random step.

The capture-side walks run at steps 1 to 4 as well, each pass as the host runs it (`step` one-vsync ticks of the
director, the countdown's rest `step - 1 - i`, stopping on the tick that passes): the chain-body walk (`chain_ticks`,
with every tick's seat writes, the calls the host stages once a pass and the countdown word retail's passing pass
leaves), the single Curse (`capture_curse`), Fatal Decision's phase chain (`fatal_outcomes`), Spikefish's arm 8 on
words either side of its drain, and the battle open's intro hold (`command_prompts`, whose per-vsync ticks must end
inside retail's last held pass). They found:

- PROT 0947's arm 3 aims on the pass's drained word off the blade the pass opened on (`0x801F70C4..0x801F7104`)
  and arm 4 runs the blade by `sin * step >> 6` once a pass (`0x801F752C..0x801F7594`); the trail sat off
  retail's points above step 1.
- PROT 0956's arm 3 adds `4 * scalar * step` to the parts' level once a pass and leaves on a level past `0x1000`
  (`slti 0x1001` at `0x801F7130`), where the port left on reaching it, a pass early at any step.
- Fatal Decision scales every drain, spin, spread and snap by the step once a pass; run a vsync at a time, arm 7's
  slowdown spun on each tick's drained word and the wheel could stop on another slot. The host runs the body
  on the pass's opening tick at the pass's step (`World::run_fatal_decision`).
- Spikefish's arm 8 adds `step << 3` to the creature's shatter word ahead of its gate and leaves on that pass; the
  tick it leaves on owes the rest (`spikefish_shatter_add`).
- Gimard's settle arm 12 has the same shape: it adds `2 * step * scalar` to the creature's shatter word on every
  pass, the one that stores `0xFF` included (`0x801F7698` falls into the add at `0x801F76A4`), so its leaving tick
  owes the rest too (`gimard_shatter_add`, driven at steps 1 to 4 by
  `gimards_settle_arm_breaks_the_creature_up_as_retail_does`).

The summon walk runs Gimard (PROT 0903) as a paced director, its CD word `0x8007BDB0` idle so arm 2 stores the
creature stream's `7` itself, and its arm 11 range poll `FUN_8004E2F0(7, victim)` answering out of reach on the
arm's first calls, with the shadow's walk-in reading the same answer. It found two defects. Arm 4 sinks the
creature by the pass's whole `step * scalar` ahead of its gate (`0x801F6E78..0x801F6E94`), so the tick the arm
leaves on owes the rest of its pass's sink. And arm 11 skips a Stoned victim (`andi 4` / `bne` at
`0x801F7494..0x801F749C`): no roll, no reaction and no turn onto the creature, where the host's fold struck it and
turned it. Gimard sits in `STONE_SKIPPING_HITS`.

The summon walk runs Kemaro (PROT 0918) as a paced director too. Its part handles are real, so the spear's
`+0x16` that arm `0x11` frames on is the part's own, and its arm `0xE` framing call `FUN_801F0348` runs live,
since the depth it stores is what arm `0x12` and the shots after it read. It found five defects:

- The creature grows in. Arm 4's seat leaves the node scale `+0x72` at `0` (`0x801F7204`), and arm 6 adds
  `4 * scalar * step` a pass, clamped to `0x1000` (`0x801F7328..0x801F73B0`); the port drew it full size.
- Arm 13 reads its word once a pass, ahead of the pass's drain (`0x801F7C2C`, drain at `0x801F7DA0`). Its spawns
  and its creature walk start on the pass that opens at or under `scalar << 5`, and the walk steps the whole pass,
  the leaving pass's too. The port started a pass early, ended a pass short, and spawned the records again on the
  leaving tick.
- Arm 8's height and pitch read the same opening word at every frame step.
- Arm `0x12`'s hit stages no clip, a kill's knockdown included (`0x801F87A4..0x801F8834`), where the fold staged
  the knockdown (`module_fold_unstaged`).
- Arm `0x12` stands monsters `0x4B` and `0xB3` at `z = -0x600` (`0x801F86B8..0x801F86E0`). In a scripted fight,
  arm `0x13` lays a victim the spear killed half a unit in front of the caster (`0x801F89BC..0x801F8A48`).

Spoon (PROT 0919) runs in the walk as well. It found that arm 2's pass seats the creature and its five parts
together (`0x801F6DA8..0x801F6E5C`), where the port seated the parts a pass later on arm 3, and that it gives the
creature its colour word `0xFFFFF` after the installer's reset (`0x801F6DB0..0x801F6DD4`). It also found that
arm 4's twenty eye parts sit on the arm's cut angles (`a1 = sp+0x20`, `SpawnAnchor::CreatureOnShot`), not on the
creature's. The walk seeds the battle context's five eye poses `ctx[+0x6F4]` with offsets of both signs and turns the
caster off the axis, then compares every eye part's `+0x14..+0x18` through arms 4 to 7 against `spoon_eye_seat`,
the kernel `World::seat_spoon_eye_parts` places them with.

Nighto (PROT 0907) runs its kill leg on the walk's fallen runs and odd-step live runs: arm 0's fork word
`0x801F8534` is zeroed, and on the fallen runs the resist word `0x801F853C` too. Retail's kill leg (arm `0xE`)
drains its halfword by the pass's `scalar * step` (`0x801F7E98..0x801F7EB4`). The director drained the whole pass
on every tick, so above step 1 a resisted instant death ran its wait one and a half to two and a half times too fast; it now drains a tick's
share. The leg's hold on the victim's fade is the tick body's, so the walk leaves that arm's pace to the band
shadow.

The command prompts (`command_prompts`) also compare the battle tick's idle orbit at frame steps 1 to 4: on the
round prompt, the flee confirm and the commit confirm its prologue turns the shared yaw `0x8007B792` by `2 * step`
(`0x801D078C..0x801D07CC`), the turn `BattleCamera`'s Menu phase takes over the same pass. The ring and the
attack-mode prompt leave the word alone; their frames' turn is the action SM's store.

The chain-body walk holds a row settle as well as the victim's: PROT 0935's arm 6 over the row its target names
(`0x801F7E2C..0x801F7F50`) and PROT 0936's arm 8 over the party (`0x801F7B18..0x801F7B90`), one seat busy at a time,
fallen monsters lit until the hold ends. PROT 0937's arm 7 settles once its fourth hit has landed (`0x801F8098`,
`0x801F77AC`). Its step-3 walks run 2, 3, 4, 4, so a word of whole scalars overshoots its gate.

The capture walk runs PROT 0949's Water Crystals, a single-body module at its image's own entry. Its arm 0 hides
the monster row by its count (`3 .. 3 + ctx[+0x01]`, `0x801F6D98..0x801F6E04`) and arm 5 shows it again, so a
fifth monster at seat 7 hides and shows with the rest, where the port's seven-seat walk left it standing. Arm 5
waits on the victim (`0x801F7438..0x801F7478`): a live one idle, a fallen one on clip `8` or faded out, and the
port's victim settle reads the fade (`CaptureVictimSettle::RestOrFaded`). The walk also drives its hit past
the victim's HP and a victim radius past its framing cap.

The capture walk also checks Thunder Storm's party sweep against the host's fold: the seats retail's sweep rolls
(alive and out of Stone, `0x801F74E8` / `0x801F74FC`) are the ones the fold strikes, a Stoned seat stays whole and
unreacting, and a roll past HP leaves a seat on `0`. Arm 6's pool level (`0x801F78B8..0x801F78E0`) is compared
against the director's on a part standing in the pool. The summon walk seats PROT 0933's two whirl records in the
part pool beside the module's own part, with the shadow's scene holding the same two, and compares each pass's
`+0x7A`, `+0x16` and retire. Terra's orbit radius takes `|sin(a) * x| + |cos(a) * z'|` off the seat its arm 0
copied, `z' = z - 0x613`; every seat of both seat families stands at `z` from 600 to 1400, so the second product's
fix-ups never run (`terras_orbit_products_keep_their_sign_on_every_seat`).

The chain-body walk also compares the rumble words every pass against `module_rumble_due`, with the Battles
vibration row `0x800845C8` off on the odd-seeded walks. It found Genocidal Cannon's arms 7 and 9 storing arm `0xB`'s
rumble: both leave through its tail (`j 0x801F77E0` at `0x801F73B8` / `0x801F75A0`), so the pad shook on three arms
where the port shook it on one.

The summon walk also runs a lone-monster layout, and compares PROT 0916's band packets (every `AddPrim` of arms
`0x11..0x13` and the tpage its `SetDrawMode` takes) against `aluru_band_prims` at the spread its director leaves
each pass on. Its fallen and odd-step live runs take the kill path (the verdict word `0x801F9010` at `0`). That
found arms `0x12` / `0x13` leaving a tick's band growth unpaid on the tick they hand over above step 1, and the
kill path's fold: retail's arm `0x12` skips its wrapper on a kill (`0x801F8598`), so the victim plays no hit
reaction, takes no spirit and gets no impact store (`0x801F8684`), where the port's fold had run.
