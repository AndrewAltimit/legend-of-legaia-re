# Module notes: monster casts (PROT 0935..0964)

Part of [cast modules](../cast-module.md): Power Up, Windhash, Kiss of Death, Bloody Horns, Earthquake, Element Change and Stone Circle.

## PROT 0942 (Power Up)

`cast_module_camera::power_up_camera` carries the `0x52` body (`0x801F7D34`): the
charge record and a twelve-frame shot on arm 0, then a slow `0x100`-frame pull-out
under the `+0x21C = 7` tint that reads as the caster turning red. The message bar
goes up through the [presentation decode](notes-seru.md) off the image's own
`FUN_801D8DE8` call, on the pass that leaves arm 0.

## PROT 0947 (V-Windhash and Neo Windhash)

The caster winds up and swings a blade of light across the stage. Its body
(`0x801F69F0`) is a chain body with a director, `cast_module_camera::v_windhash_camera`.
Arm 0 hides every party seat and live monster and shows the caster alone; arm 2
swaps the victim in and the caster out, so neither is ever on screen with the
other. The monster walks of arm 0's hide and arm 5's show run by the count
(`3 .. 3 + ctx[+0x01]`, `0x801F6C2C`, `0x801F77D0`), so a fifth monster at seat 7
hides and shows with the row; PROT 0948's two walks are the same
(`0x801F6BE8`, `0x801F7140`). Grade `disassembly`. Arms 2 to 4 keep a moving point in `0x801F7B48` and seat the blade's
two sides, `96` units across its heading, around it: once on arm 2 and on
**every pass** of arms 3 and 4, held or not. The director only names those calls;
the host seats them once a battle frame, the way PROT 0962's
rays are seated, so the trail's density follows the frame step, and retail's
recording runs these arms at step `4` ([the capture table](../battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is)). Arm 3's shot closes on the
victim as the countdown falls.

Arm 3 drains the word by the whole pass's `scalar * delta` in one `subu` and only
then works out the shot's focus and the blade on it (`0x801F70FC..0x801F7398`), so
the newest pair sits on the focus. The port runs a pass as `delta` one-vsync ticks;
seated from the first, one tick's drain in, on a step-`4` pass the newest
pair stands about `190` units further out than the focus, the older pairs reach past
the eye, and their sixteen-way split quads paint broad sheets either side of the
narrow V a retail table of the arm holds. The director marks such calls
(`CaptureCamArm::spawns_at_pass_end`, arms 3 and 4, whose blade walks a tick at a
time) and the host seats them from the pass's last tick
(`World::module_tick_closes_pass`), one set a pass, the handing-over pass included.
Arm 3 reads `.901`, `.862` and `.926` on the three
PROT 0947 films, against `.730`, `.704` and `.752` seated from the first tick, on every seat. Grade `disassembly` + `capture`.

Arm 3's hit bakes one power per action. The `bne` on `+0x1DF != 0xA7` at `0x801F73D8`
carries `li a0,0x7b` in its delay slot and lands on the `jal 0x801DD4B0` at `0x801F7414`, so
V-Windhash (`0x57`) rolls at `0x7B`. Neo Windhash falls through, rolls its 1-in-4 Curse
(`jal rand` at `0x801F73E0`, `rand() & 3 == 0` sets `+0x16E |= 0x1000`) and loads `0xEA` at `0x801F7410`. `CAPTURE_SITE_POWERS`
keys the two by action; a module-wide `0xEA` deals a Spirit-stance Vahn
`120` to `133` where `battle_tower_guardian_v_windhash_mid_cast` takes `61`.
The Curse draw comes ahead of the damage call, so the hit rolls one word later
(`ticks::chain_pre_hit_roll`, drawn by the band just before the fold). Without it the
seated `battle_korb2_ghost_knight_neo_windhash_mid_cast` film drew four words on the hit
pass where retail draws five, and landed `807` against retail's `771`; with it the two
streams agree through the Done band and the hit lands `771`. Grade `disassembly` + `capture`.

The hit's reaction is the arm's own pick (`0x801F7474..0x801F74C0`): the knockdown `+0x1F1` when the
victim's gate byte `+0x1F2` is set or the hit downs it, else the flinch `+0x1EF`, or `+0x1F0` when that is
empty, with the bump `+0x1DC = 1`; then the victim turns away from the caster (`FUN_80019B28` plus a half
turn, `0x801F74C4..0x801F74E8`). `v_windhash_hit` runs the arm off the disc beside the band's pass and fold
with the wrapper `FUN_801DD4B0` live on both sides, and the fold stages the same reaction, HP, bar delta,
spirit, Curse and facing. It found the fold landing the hit on a Stoned victim whose Stone bit only the raw
status half held: the finisher tests the whole word (`+0x16E & 4`, `0x801DE2E4`), and so does the fold's
absorb. Grade `disassembly` + differential.

## PROT 0943, 0945, 0949 and 0956: a director, the arm tables and a stager

These enemy bodies share one shape. The camera arms and the seat writes live in the body,
each arm seats its records on its own pass, and the records' op `0x20` calls run the
module's stager. A body with a countdown table and no such row in
`capture_spawns_per_arm` still runs its arms on time, but the pager seats the whole image on
the first tick: every program runs out within a few ticks and the screen holds nothing of
the cast. `water_crystals_camera`, `water_column_camera`, `lapis_wave_camera` and
`water_hazard_camera` carry the arms, with the tables `capture_arm_spawns` and
`enemy_cast_stager_spawns`.

- PROT 0949's arm 2 halts twelve records by handle (`0x801F8214..=0x801F8240`, walk
  `0x801F7024..0x801F713C`), not the pool: the backdrop `0x801F76BC` has no handle there and
  `0x801F7720` keeps running, carried onto the victim's ground through the handle at
  `0x801F8210` (`0x801F6F48..0x801F6F64`). `capture_arm_halts_records`,
  `capture_arm_moves_to_victim`. The parts film shows both. Set against a
  `--retail-parts` recording of `battle_tunnelc_freed_water_crystals_mid_cast`, the ice
  shell's sixteen arm-2 parts match retail's at each paired frame field for field (colour
  word, level and `+0x7A` ramps, radius and height channels, UV / tpage / CLUT, the `+0x26`
  spin), and the shell's texture page `0x88` and CLUT rows `488` / `490` match the
  state's VRAM byte for byte. Arm 0 seats `0x801F7720` on the caster's own seat
  (`addiu a0,s4,0x34` / `addiu a1,s4,0x44` at `0x801F6C4C..0x801F6C50`), where its first
  thirteen calls take the stack's zeroed trios: the record is the sea disc under Freed,
  and a `--retail-parts` recording of `battle_jou_freed_v3_water_crystals_mid_cast`
  holds its node at the caster's `(-600, 0, 825)` from arm 1 on. Seated at the stage
  origin the disc's far edge falls short of the horizon and the stage floor shows
  through to it: the film reads `.981` against `.782` there on `--retail-steps --rand-track`, its
  long arm `.996` against `.726`. Grade `disassembly` + `capture`.
- PROT 0949's stager (`FUN_801F75BC`) is the freeze ramp: arm `n` stores `(n + 1) * 0x200`
  in the victim's tint blend `+0x0C` and `7 - n` in its animation rate `+0x21D`, and nothing
  else. Its parts call it through op `0x20` inside their own step, and one of the sixteen
  records arm 2 seats opens its program on arm `0`, which `FUN_80021B04` runs before it
  returns: the first rung lands in the module's arm-2 pass, ahead of the node ticks that
  advance the victim's clip, and each later rung on its caller's pass. The `--retail-parts`
  recording of `battle_doman_freed_water_crystals_mid_cast` advances Gala's cursor `32 -> 46`
  (rate `7`) on the arm-2 pass and steps the rate `7 -> 6` on the pass its clip commit lands.
  Queued to the module's next tick, the engine's ramp trailed by a pass and its cursor ran two
  ahead (`World::seat_run_module_placements`, `World::run_water_crystals_stager_now`; [a placed part steps in the placing pass](port-spawns.md#a-placed-part-steps-in-the-placing-pass)).
  Grade `disassembly` + `capture`.
- PROT 0943's arm 2 seats two records on each party seat (`0x801F6C9C..0x801F6D30`),
  `capture_arm_party_records`. Its gate drains the bare step, its seeds are literals.
- PROT 0956's `0x75` (Paralyzing Wave) arm 2 marks a live victim `+0x16E |= 0x400` and
  steals its turn only when its character record's `+0xF4` word carries neither Numb
  Guard nor Master Guard (`0x08000000` / `0x10000000` through `+0x6BC`,
  `0x801F6F80..0x801F6F98`); a guarded or downed victim is staged with its reaction
  instead. The marking leg alone raises the caption, the line picked by the victim's
  character id (`0x801F8664` / `0x801F8678` / `0x801F868C`), `World::raise_paralyzing_wave_caption`.
  Raised by the decode, every victim read "Vahn is paralyzed.", and
  `battle_jou_iota_v3_paralyzing_wave_mid_cast`'s Master-Guarded Noa was marked where
  retail marks no one. The reaction is the guarded branch's alone: the `+0x1F1` store and
  bump (`0x801F6FA0..0x801F6FB4`) jump past the marking leg, which stages nothing, so a
  marked victim plays no reaction clip and keys none of its cue track. The fold lands that
  hit quietly (`chain_hit_stages_no_reaction`): `battle_deroa_iota_v2_paralyzing_wave_mid_cast`'s
  marked Noa sounds no `0x62` or `0x15`, as retail's recording holds no cue at all, and a victim the hit downs
  still takes the dead branch's knockdown.
- PROT 0956's Water Hazard arm 0 turns the caster onto its target before the cut: for a
  group code the centroid `FUN_801DCEAC` measures (`jal 0x801DCEAC` at `0x801F73A0`), a
  seat's pair otherwise, through the bearing `FUN_80019B28` plus a half turn
  (`0x801F73D4..0x801F73E4`). Every later shot frames `0x800 - facing`, so a caster turned
  onto the wrong point frames the whole cast off it: the port's director took the victim
  seat's pair for the party code and stood `169` yaw units off retail's on
  `battle_jou_gizam_v3_water_hazard_mid_cast`. Grade `disassembly` + `capture`.
- PROT 0956's Water Hazard arm 3 waits twice: its countdown, then the seats its target code
  `+0x1DD` names (`0x801F7C2C..0x801F7DA4`) - a party seat until idle (on clip `8` once
  down), a monster seat until idle (its colour word `+0x04` zero once dead), the party for
  code `8` and the monster row for any other group code - before it latches `0xFF`. The
  host feeds the second wait as `ModuleCamState::target_unsettled`
  (`World::capture_target_settled`). Grade `disassembly`, held by the capture camera walk.
- The same opening turn is an idiom of the band. Every capture-class image that calls
  `FUN_801DCEAC` (PROT 0935, 0936, 0938, 0939, 0944, 0946, 0953, 0956, 0963; the disc test
  `capture_target_aim_sites` derives the list from the module bytes) turns its caster with
  it, the centroid for the party code `8` and the victim seat otherwise, and PROT 0937 and
  0954 turn onto the seat alone. Hyper Crush (`0x801F6B48..0x801F6B8C`), Hyper Lightning
  (`0x801F6B04..0x801F6B30`), Spore Gas (`0x801F6AC4..0x801F6B18`), Big Wave's branch of
  0946 (`0x801F6B04..0x801F6B58`, behind the caster's latch; Call Wave does not turn) and
  Terio Punch's centroid case had no port of it, so a live cast kept the caster's previous
  heading and framed its shots off that. `cast_module_camera::caster_turn_onto_target` is
  the turn. A `*_mid_cast` film hides it, since the state carries retail's facing. Grade
  `disassembly`.
- PROT 0956's arm 2 seats a ring of twenty-four records at twelve bearings, a third and a
  sixth of `sin` / `cos` off the caster (`0x801F7704..0x801F7838`), `water_hazard_ring`.

## PROT 0955 (Kiss of Death)

`kiss_of_death_camera` carries the body's records and tints beside its shots.
Arm 0 seats two records on the caster seat (`0x801F9440`, `0x801F94E8`,
`a0 = caster + 0x34`, `a1 = caster + 0x44`, scale `0x1000`,
`0x801F87A4..0x801F87C8`): the lips the frame fills with through arms 3 and 4,
over black. The same arm hides every standing seat (`+0x04 = 0`,
`+0x21C = 0xFF` behind the HP test, `0x801F887C..0x801F88B0`) and shows the
caster again. Arms 1 and 2 bump a pass counter (`0x801F9D30`, zeroed by arm
0) ahead of their gate and seat the burst record `0x801F9568` on the caster
whenever it read odd, keeping each handle in a list (`0x801F9B28`, count
`0x801F9D2C`); arm 2's passing pass halts every listed record
(`0x801F8B14..0x801F8B60`). Arm 1's passing pass sets the caster's tint state
`7`, the soft red (`0x801F8A28..0x801F8A34`).

Without them the body's records went in all at once on the band's first tick
and drew nothing a retail frame of the cast holds, and the camera cut to an
unhidden victim. A `--physical` film of `battle_map01_lippian_kiss_of_death_mid_cast`
read `.449` frame by frame; with them `.815` (arm 4 `1.000`, arm 3 `.880`).
Grade `disassembly` + `capture`.

Arm 3's cut shows the victim and hides the caster on the pass it leaves
(`+0x04 = 0x20080200`, `+0x21C = 0` on the victim and `+0x04 = 0`,
`+0x21C = 0xFF` on the caster, `0x801F8C24..0x801F8C50`), so arms 4 and 5 frame
the victim alone; the `0xFF` arm shows every combat slot whose HP `+0x14C` is
non-zero again (`0x801F8E8C..0x801F8ED4`). Two things in arm 4 sit on the roll's
branch. The body draws one `rand()`, arm 4's past its gate (`jal 0x80056798` at
`0x801F8CBC`), and no other arm draws. The message bar (`0x800774AC = 0x801F9A9C`,
`FUN_801D8DE8(0x5B, 0)` at `0x801F8CD4..0x801F8CE0`) belongs to the odd leg, the
miss that marks Numb; the hit leg branches past it at `0x801F8CC8`. Both legs
leave arm 4 for arm 5, so the generic presentation decode cannot tell them apart,
and the port raises the line by hand on the miss
(`MESSAGE_BAR_BODIES_PORTED_BY_HAND`, `KISS_OF_DEATH_MISS_LINE`). With the victim
hidden through arm 5, the miss line raised on a hit and a draw on every passing
pass, the same film reads `.815`; with them `.848` (arm 5 `.883` against `.770`, the
HP-bar settle `0x51` `.793` against `.688`). Grade `disassembly` + `capture`.

Arm 5 waits, once its word runs out, on the victim: a standing one back on clip
`0`, a fallen one (the one-point hit can down a victim on `1` HP) on clip `8`
(`0x801F8E14..0x801F8E80`), then stores `0xFF`. The band holds it there
(`cast_module_ticks::gated_hit_arm`, settle `Victim`). The monster-victim half of
that wait is unreachable: the target shape `0x44` aims at a party seat. Grade
`disassembly`.

The hit leg throws a numeral: `FUN_801F44A0(1, seat)` at `0x801F8D6C`, behind the
Stone guard at `0x801F8D60` that also gates its one-point HP write, so a landed
Kiss of Death shows a `1` over its victim. The miss leg throws none. Port:
`World::run_cast_module_code`'s PROT 0955 arm. Grade `disassembly`.

Retail runs the cast's arms 1 to 4 at frame step `4` (the lips and the burst records fill the frame) and arm 5, the victim alone, at `2`; the engine takes those steps from the capture band's table (`cast_module_frame_step::CAPTURE_ARM_STEPS`). With the roll held on retail's draw (`--rand-at 0x70:4`) the film reads `.859` on the ordinary step and `.886` on these (module phase 1 `.826` against `.692`, phase 2 under the pull-in `.689` against `.649`). Arm 0's table and countdown at the film's gate are the replay's, which is what keeps arm 1 a pass long. Grade `capture`.

The roll decides the cast's sound as well as its outcome. Only the hit leg cues: a
`--physical` film of `battle_map02_lip_kid_kiss_of_death_mid_cast` records no cue on
retail's side, where the miss left every HP as it was, and the engine's own stream rolls a
hit (`9999` to `9998` on the victim) and plays three (`0x5C`, then `0x17` twice, from arm 5's
first pass). Held on retail's word (`--rand-at 0x70:4`: the arm-4 draw reads `7791`, odd,
the miss) the engine plays none, and arm 5 reads `.914` against `.809` on its own stream, the Done tail `.902` against
`.804`. The `battle_map01_lippian_kiss_of_death_mid_cast` film is the hit: five cues on each
side, matched. The difference is the replay's `rand()` stream, a seat of the harness, not
the cast. Grade `capture`.

The leg labels are right: retail's roll on the `map01` film is `rand() = 20064`, even, the hit
(probe at `0x801F8CC4`, `andi v0,v0,0x1` / `beq` to the hit leg at `0x801F8CC8`), from the seed
word `0x4DE7668F`. The roll's draw is the pass count's. Arm 3's gate re-arms the countdown
`0x801F9D28` by `scalar << 7` (`0x801F8C34..0x801F8C40`) and arm 4 drains `scalar * step` a pass
(`0x801F8C6C..0x801F8C98`, the step `0x1F800393`): retail's arm 4 runs `34` passes, the last ones at
step `3` once the line's read stops loading the frame (vsync `445` on this film, `448` on Lip King's,
`444` after the line's start), the frame cost falling from the clamp to about `595`. A table that ran
every pass at `4` gave `32` passes, the coin two draws early, and the miss. The table drops the
arm to `3` after `27` passes (`CAPTURE_ARM_READ_TAILS`); `26` to `28` roll retail's hit on both
recordings, and both films read cue `1.000` ([the oracle](../../tooling/cast-sequence-oracle.md#what-each-side-records)).
Grade `capture` for the count, `disassembly` for the drain and the coin.
This is the step table's per-arm reading ([the frame step](../battle-stage-camera/frame-step.md)), not the
roll. Grade `capture` + `disassembly`.

The lips sample the side-band page, not the module image: record `0x801F9440`'s
sprite names tpage `0x88` (8bpp at `(512, 0)`) and CLUT `0x7A00` (row 488), which
the applier fills from `readef.DAT` on the caster's own turn
([battle_sideband_textures](../../formats/summon-readef.md)). In a mixed formation the
page holds whatever monster acted last, so the port streams each monster's group on
its turn; with the formation's groups written once in seat order, the Lip King fight
(`[0x21, 0x44]`) draws a dev placeholder page where the lips belong (`.552`, against `.765` streamed on each turn).

## PROT 0952 (Bloody Horns)

`cast_module_camera::bloody_horns_camera` carries arms 2 to 6 of the `0x5C` body
(`0x801F7118`); arms 0 and 1 are the walk into reach. Arm 2 slows both seats to rate `1` and
cuts to the caster on clip `9`; arm 3's shot re-aims every pass and stages clip `0xA` for when
`9` ends. On its gate the caster runs at full rate again and the victim flinches, and arm 4
turns the shot onto the victim, who rises three drains a pass for `0x40` passes. Arm 5 sets
the height to `-0x1400` and drops it at eight drains a pass, so the victim falls out of the
sky over the same `0x50` passes, and on its gate the hit lands with the victim turned off the
caster. Arm 6 follows the victim's body through the knockdown. Arm 0 saves the victim's pair
(`0x801F7218..0x801F723C`) and arms 0 to 2 write it back; arm 2 saves the caster's, and arms 3
to 5 write both back every pass, holding off the clips' root motion.

**Scythe Wind turns its caster on arm 2.** The arm writes the victim's saved pair back
and turns the caster onto the victim's **body** pair (`FUN_80019B28(victim[+0x40],
victim[+0x3C], caster[+0x38], caster[+0x34]) + 0x800` at `0x801F7B3C..0x801F7B64`),
and its shot reads the turned heading; arm 4's hit turns the victim off the caster
(`0x801F7FEC..0x801F8004`). Every later shot's yaw subtracts the caster's heading, so
a walk that leaves it on the live pair stands the Done band's case 6 some `20` units of
yaw off retail's. On retail's frame steps the `dohaty_nova_v2_pre_scythe_wind` film reads
`.854` with the body-pair turn and `.841` without (arm 4 `.840` against `.822`, `0x51` `.824` against `.796`).
Grade `disassembly` + `capture`.

**The last arm drains twice a pass.** Bloody Horns' arm 6, Scythe Wind's arm 5 (PROT 0951
`0x5B`) and Rolling Flare's arm 4 (PROT 0950 `0x5A`) each take `scalar * delta` off the
countdown ahead of the shot, which aims on the drained word (`0x801F7A18..0x801F7A30`,
`0x801F8058..0x801F806C`, `0x801F8088..0x801F8090`), and again behind it while the word is
still positive (`blez` / `bgtz` at `0x801F7A8C`, `0x801F80C0`, `0x801F80C0`); past it each
waits on the victim's clip. `dohaty_nova_v2_pre_scythe_wind`'s recording shows the rate: the
arm-5 yaw `cd / 8 + 0x900 - facing` falls `6` a step-`3` pass, the engine's single drain `3`.
The port makes the pass's whole arithmetic on its opening tick
(`ModuleCamState::twice_drained_pass`): the aim, the second drain only while the first left
the word positive, and the hold while the second does; the pass's later ticks repeat that
answer. Drained a tick at a time, a later tick's word had taken the second drain too, which
at a step of `2` aimed the shot one tick low, and a word the first drain took below zero
was drained again on the pass's later ticks (`-24` against retail's `-8` at a step of `3`).
Arm 6's poll (`0x801F7AB4..0x801F7AE4`) passes a live victim on clip `0` and a fallen one
on `8`; the hit clamps the roll to the victim's HP (`0x801F796C`) as
`cast_module_ticks::apply_hit_floor_zero` does, compared on rolls either side of the HP.
Below zero the aim's `cd / 8` rounds toward zero as the `addiu 7` /
`sra 3` does (`0x801F7C8C`, `0x801F7DC0`). Grade `disassembly` + `capture`.

**A compare behind the drain reads the whole pass's word.** Retail drains a pass's
`scalar * step` (or `step`, or `step << 1`) in one `subu` and every compare behind it reads
the stored word; the port drains a tick at a time, so a compare made once a pass, or one
whose effect is the pass's, reads `ModuleCountdown::pass_end`: the word the pass opened on
less the whole pass. The arms that compare against something other than zero:

| Arm | Retail | A tick-at-a-time read takes | Film on `--retail-steps`, pass end / tick read |
|---|---|---|---|
| Blazing Slash (0958) arm 22, the paced flame and hit | `0x801F8878..0x801F888C` | the opening tick's word | `.988` / `.958` |
| Megaton Press (0959) arm `0x0F`, the paced hit | `0x801F7EA4..0x801F7EAC` | every tick | `.962` / `.962` |
| Rolling Flare (0950) arm 3, the soft red and the burn | `0x801F7F10`, `0x801F7F30` | the word the tick opened on | `.971` / `.915` |
| Guilty Cross (0944) arm 3, the cross's fall | `0x801F7018..0x801F701C` | per tick: the crossing pass falls only past the crossing | `.9977` / `.9976` |
| Slime Divide (0940) arm 2, the shake's reach | `0x801F7B7C..0x801F7BB0` | one tick's `2` | `.9909` / `.9898` |
| Jedo (0931) arm 7, the spark | `0x801F7298..0x801F72A4` | one tick's drain | `.9809` / `.9808` |

The zero gates need no such reading: a word that crosses zero within a pass crosses on the
same pass either way. Grade `disassembly` + `capture`.

## PROT 0935 (Earthquake)

The caster turns on its target and holds the shot pitch `0`, yaw `0x800 - facing`,
TR `(0, 0x600, 0xA00)` while clip `9` plays. Arm 1 waits for the clip's window to run
once, drops the rate to `0` and seats seven records around the caster; arm 2 pins the
node cursor at `0x130`; arm 3 walks TR y and z until the node reaches `0x160`. Arms 4
and 5 shake TR y on the pass word's low bit and burst a rock pair a battle frame at a
point off two `rand() % 1023 + 0x100` draws, the quadrant walking with the same word.
Arms 3 and 4 re-arm their countdown by `step << 8`, not `scalar << 8`, so the rock
arms last as long as retail's frame step says.

The window arm 1 waits on is the module's own. Arm 0 writes clip `9`'s action entry
through the caster's monster record (`*(0x801C9348 + (seat - 3) * 4) + 0x70`, entry
`9` of the `+0x4C` array): `+0x85 = +0x86 = 0x13` (`0x801F6BCC..0x801F6C00`), a park
on frame `0x13`. The first pass the cursor reaches `0x130` the park spends the
overshoot from the `0xFF`-cycle budget, `+0x21B` leaves `0xFF`
(`0x800477A4..0x800477E8`), and arm 1 runs. On its pass arm 2 puts the window back
at `0x16..0x21` (`0x801F702C..0x801F7060`) and moves the start to `0x20` unless the
first formation monster is Van Saryu (`0x89`, `0x801F7064..0x801F70A4`), so a Rock
Lizard's clip loops on frames `0x20..0x21` through the rock arms. The disc entry reads
`0x16..0x21`: without the park the clip would run on to frame `0x21` before the counter
moves, arm 1 hold `17` step-`4` passes where retail's holds `11`, and every later arm
open six passes late. On `nilboa_rock_lizard_pre_earthquake`'s film arm 1 runs
retail's `43` game frames and the `rand()` draws from the cast's begin agree with the
recording's up to arm 4's opening. `battle_jagaroom_van_saryu_earthquake_mid_cast`'s
film, which seats the state's own stream, reads `.977`. Grade
`disassembly` + `capture`.

Each rock pass ends on a dust puff at the rocks' point and yaw:
`FUN_801DFDF0(2, &point, yaw)` (`0x801F7698..0x801F76A0`, arm 5's at `0x801F7A40`).
The puff's particles draw two `rand()` words each as they spawn (`0x801DFF64` /
`0x801DFFCC`) and the pool walker more each frame (`0x801E01CC`). The module tick runs
ahead of the frame's pool walk, so the port's puff takes the sweeps the tick's walker
already gave the rest. A `rand()` watch of the Rock Lizard recording reads `24, 26, 28,
28, ..` draws a battle frame through arm 4; the port drew `4` without the puff and
reads the same series with it. Grade `disassembly` + `capture`.

## PROT 0964 (Element Change, Rogue Wind / Thunder / Flame)

`0xAF` cuts to the caster, then hides every party seat each pass while TR z creeps.
`0xB0`..`0xB2` run one body: arm 1 forks on the AI counter `0x801C8FE4`, the roll
Element Change last accepted, into three six-arm variants that share their shape (the
camera walks and cuts sit on the same `k`), with only Wind's first two walks and first cut
differing.

The Rogue itself is the crystal, and the body stands another creature in for it. Arm 1's
pass calls `FUN_801F19EC` on the stream of the [group Element Change
wrote](../../formats/summon-readef.md), so a golem takes seat 7 on the caster's seat, flushes
the pool and hides the crystal (`+0x21C = 0xFF`, `+0x04 = 0`, `0x801F6E90..0x801F6EA0`).
The group's texture page is what the flame, wind and bolt sheets of arms `k = 1` on
sample (CLUT row 489, tpage `9`); the engine writes it on the strike's arm 0, standing in
for the per-turn seed. Arm `k = 5`'s pass flushes again, takes the golem off (node
`+0x10 |= 8`, HP `0`) and lights the crystal in the element's colour with `+0x0C = 0x1000`
(`0xFFC00`, `0x3FF00000`, `0x3FF`), the word the hold state `0xFF` keeps until the `0xFF`
arm clears it.

**The golem's rate is the last strike's leftover.** The `0xFF` arm stages seat 7's idle
with the bump (`sb zero,0x1da` at `0x801F8880`, `+0x1DC += 1` at `0x801F888C..0x801F8898`)
after `k = 5` took the node off, so no tick consumes the bit, and the installer leaves
`+0x1DC` alone. The next golem's first node tick, on the install pass, finds bit 0 up
(`0x800478F4`) and commits the staged idle: the commit's decay row lifts the installer's
rate `2` to `4` (`0x8004B080..0x8004B090`) and the golem idles at `4` from cursor `0`. A
`--watch` recording of `rugi_rogue_pre_rogue_wind` holds the installer's store
(`0x801F1DFC`) and the commit's on one vsync, and the state's seat 7 reads `+0x1DC = 1`
before the cast; `rugi_rogue_pre_rogue_flame`'s state reads `0` and its golem runs at
the installer's `2`. So the first strike of a battle opens at a quarter rate and every
later one at half. Port: `BattleState::creature_seat_restage`, raised by the chain's
`0xFF` stage on the bare seat and spent by `World`'s creature spawn. Grade `disassembly`
+ `capture`.

The install pass's own node tick is what spends the bit, so the golem's first advance is
the pass after its seat. `rugi_rogue_pre_rogue_thunder`'s recording seats the golem at
vsync `286` and reads cursor `16` at `290`, then `28`, `40`, `52` a pass. Ticked only from
the next pass on, the port's golem held the installer's rate `2` for a pass, committed a
pass late and stood one keyframe behind retail's for the rest of the cast: its limbs read
up to `1.4%` wider on screen and a share of its semi-transparent packets linked a bucket
deeper. Seated with its seat-pass tick (`World::run_seat_pass_node_tick`), the replay
reads `16`, `28`, `40` from the same seat, and the strict films read Thunder `.955` to
`.974`, Flame `.973` to `.999` and Wind `.993` to `.997`. Grade `capture`.

**Element Change's flame cones turn with the passes.** Arm 0 seats the emitter `0x801F8EB8` on
the caster's `+0x34` trio and `+0x44` angles (`jal 0x80050ED4` at `0x801F8AB0`). Its program sets
the yaw rate `+0x82 = 0x10 << 3` (op `0x04`) ahead of its loop, so the part tick's motion block
turns it `(+0x82 * delta) >> 6` on every pass; every eleven units its op `0x20` has the stager
`FUN_801F8BF8` seat a cone (`0x801F8EDC` / `8F38` / `8F94` by the roll) on its `+0x24` angles as
they stand (`0x801F8C88..0x801F8E18`), and the cone keeps that yaw. A cone's yaw is a clock of every
frame step since arm 0. On `battle_rugi_rogue_element_change_mid_cast` the battle primitive census
(`LEGAIA_DIAG_BATTLE_PRIMS`) matches both of the state's tables packet for packet on the replay's own
frames (the six cones' `192` additive `GT4`s, their colours and buckets), but each cone's quads lie
up to `10` pixels off, ring by ring: the RAM's emitter and cones stand `48` units (three vsyncs)
ahead of the replay's, the waits, radii and levels equal. The capture harness seats the cones and
the emitter from the RAM (`ELEMENT_CHANGE_CONE_RECORDS`, the emitter only beside a live cone, since
PROT 0958 shares its address); the still reads `1.000` against `.974`. Grade `disassembly` + `capture`.

**The screen holds a cone neither kept table links.** Each cone fades out at `+0x90 = 512`
(`64` a vsync on its `+0x78` level) and dies when its last wait runs out, the oldest of the fan
first, one every three passes. A killed part stays on its list with `+0x10` bit `0x8` and is not
ticked again, so its words are its death pass's. On `battle_rugi_rogue_element_change_mid_cast`
the oldest cone holds wait `-8` and level `0x1000` beside siblings at `0x200 .. 0xE00`: the
newest table draws six cones at the RAM's levels (inner red `111 .. 15`), the one before six at a
pass younger (`119 .. 23`), and neither links the dead one, so it died on the pass before the
RAM's. The displayed frame, two passes back, drew it one pass before its death at level `0xF00`;
without it the fan stood a red step or two short over its whole width. The capture harness seats
such a cone with every word one pass short of the lag (`cone_killed_on_screen` in
`retail_compare_battle/ram_read.rs`), and the still draws retail's frame pixel for pixel. Grade
`capture`.

Thunder's `k = 5` arm (phase `0x69`, `0x801F75F8`) seats its spray every pass ahead of the
countdown test, in two rounds (`s8 = 0, 1`, `sltiu v0,s8,0x2` at `0x801F7710`): each round draws
`x = 0x80 - rand() % 257`, then `y` the same way, and seats `0x801F9AD0` and `0x801F9B20` at
`(x, y, 0x100)`. Seating one round, every pass of the arm draws two words short of
retail's (`57` against `59`, `27` against `29` on `rugi_rogue_pre_rogue_thunder`) and none of its
`48` passes ends on retail's word; with both rounds all `48` do, and the arm reads `.823` against
`.795` on one round on `--retail-steps --rand-track` (`THUNDER_SPRAY_ROUNDS`). Grade `disassembly` + `capture`.

The spray's point is the arm's stack trio `sp+0x20`, and the cut on the arm's leaving pass hands
the same trio to the shot builder as its focus (`move a2,s1` at `0x801F77B4`, `jal 0x801D829C`
at `0x801F87C8`). The shared tail stores the caster's negated `x` and `z` over it (`0x801F8798`,
`0x801F87A8`) and nothing stores `sp+0x22` after the last round's `y` (`0x801F76F4`), so
Thunder's closing shot frames a point up to `128` units above or below the floor, on that pass's
last draw. Flame and Wind draw nothing into the trio and cut to height `0`. With the height
`rugi_rogue_pre_rogue_thunder__B1` reads `.9911` against `.9842` on `--retail-steps --rand-track`
(arm `0x6A` `1.000` against `.920`). Grade `disassembly` + `capture`.

What held the arm there was the ring, not the spray. Arm `0x68`'s leaving pass seats eight
`0x801F9A34` ribbons round the caster (`0x801F73C8..0x801F7460`) and stores each one's seed
`+0xB8 = 0x56CE - (k << 5)` (`sh v1,0xB8(v0)` at `0x801F7458`) over the `0x3039` its
`DK4_RIBBON` op wrote. The seed is the ribbon's own `rand()` stream, so it picks every segment of
the arcs that fill the `k = 5` frame. Keeping `0x3039` on all eight draws the same arc
eight times; a `--retail-parts` recording against `LEGAIA_DIAG_CAST_PARTS` holds retail's seeds
`22226, 22194, ..` (one channel-rate step on) where that store reads `12349`, while the spray stood
on retail's points to the unit. With the store (`seated_ribbon_seed`, which also carries
Ozma's and Death Game's runs (`ozma_ray_seed`) and Gilium's six-ribbon ring, `0x801F928C`,
`0x801F6F50`) `rugi_rogue_pre_rogue_thunder__B1` reads `.936` against `.903` on the op's seed (arm `0x69` `.876`
against `.736`), and `.968` against `.927` on `--retail-steps --rand-track` (arm `0x69` `.998` against `.828`);
`s95` `.982` against `.981`. Grade `disassembly` + `capture`.

Arm 1 holds the opening's ray emitter `0x801F8FF0` through its countdown: every
eleven units its op `0x20` calls `FUN_801F8BF8`'s arm 1, four `0x801F9008` rays on
six `rand()` draws each. Arm 0 seats the emitter on the caster's display trio
(`FUN_80050ED4(caster + 0x3C, caster + 0x44, ..)` at `0x801F6C70..0x801F6C94`),
not its live pair: `+0x3E` is the height the pose decoder raises by the pose
centroid (`0x8004A430..0x8004A458`), so the rays fan out of the crystal's middle,
`(28, -388, 1007)` in a `rugi` capture, where a seat on the floor put their
origin under the HUD. The pool flush `0x801F6E34` and the white `0x801F6E74` sit
past the countdown test `0x801F6E2C`, on the arm's pass, so the fan lives the whole
arm. The flush reaches only the pool's words: arm 0 seats the white glow `0x801F9058`
and the element's coloured one (`0x801F90BC`, `0x801F9120`, `0x801F9184` by the roll)
straight through `FUN_80021B04` (`0x801F6CAC`, `0x801F6D28`), not through the pool
wrapper the emitter takes (`0x801F6C94`), so both outlive arm 1's flush and the `k = 5`
ones. A `--retail-parts` recording of `rugi_rogue_pre_rogue_wind` holds them at
`(0, 0, 128)` through the Wind run's arm `0x32`, the green one's radius `+0xB6`
shrinking `510` to `134`, while the flush pass halts every other part; the port's flush
had taken them too, and the arm framed the bare stage where retail's frames the green
glow (`ELEMENT_STRIKE_FLUSH_SPARES`). Grade `disassembly` + `capture`. Each ray is a default-arm fin (shape `1`, one column), whose three vertex pairs
stand `+0xC8 >> 3` apart, so its length channel is its width: the record's program
fades it in and widens it at `+0xCA = 96` for one wait of `248`, then narrows it at
`-96` while it fades out, and halts (`0x0D -128`, `0x1C 12`, `0x09 31`, `0x1C -12`,
`0x0D 128`, `0x09 31`, `0x08`). The arm's phase store sits behind the fork on the last roll, which the
presentation decoder reads as `Every`; it marks the flush and the white past the countdown test
conditional ([port-presentation.md](port-presentation.md#sites-on-an-arms-way-out)).

## PROT 0941 (Stone Circle, `0xB9`)

Stone Circle petrifies no one. The image has no store to `+0x16E` and no call to the
applier `FUN_800402F4`; its strike calls the bypass wrapper `FUN_801DD4B0` with power
`0xC0` on each party seat that stands and is not Stoned (`0x801F6F68..0x801F6FAC`).

The charge record's part calls the stager, which seats the column; arm 1 hides the
party, then cuts up to pitch `0x200` over the origin and seats three records at each of
eight ring points, a `rand() % 8` slot landing on each one's `+0x54`. The hide is two
stores per seat on every held pass, `+0x04 = 0` and `+0x21C = 0xFF`
(`0x801F6B94`, `0x801F6BA0`), and the cut writes `0x20080200` and `0` back
(`0x801F6C70`, `0x801F6C7C`). The draw tick reads the colour word, so the byte alone
hides nothing.

Arm 1's pass halts the part pool (`jal 0x80050E74` at `0x801F6BF0`) ahead of the cut
and the ring, so the charge and its column are gone once the stones rise, and arm 3's
pass halts it again (`0x801F71D0`). The port marks both passes `flushes_pool`
(`stone_circle_camera`). Without the halts the cast-sequence film stands the column beside the
stones through arm 2 (with them arm 2 reads `0.790` against `0.784`, arm 4 `0.915` against `0.906`); what
stays apart there is which stones are up, each rising off its `rand() % 8` slot.

Arm 2's pass seats six records, the emitter `0x801F8154` last (`0x801F6ECC..0x801F6F44`),
then lands the hit and spawns two screen fades (`jal 0x80024E80` at `0x801F70E4` and
`0x801F7120`), which link behind the emitter. The emitter is therefore not the walk's tail
when its first step calls the stager for a ground ring (`0x801F8184`) and a ray burst
(`0x801F81C8`), so the walk reaches both on that frame: a `--retail-parts` recording first
shows them one level step along, as every later pair is. The port marks the arm
`capture_arm_fades_behind`; without it the first ring and burst ran a frame behind through
arm 3 (the film's arm-3 moment `2.07` against `0.68`, `exact` `.9685` against `.9744`).
