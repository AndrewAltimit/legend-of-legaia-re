# Module notes: Nighto to Swordie and the arm holds (PROT 0907..0913)

Part of [cast modules](../cast-module.md): PROT 0907 to 0910 and the arm holds of 0911 to 0913.

## PROT 0907 (Nighto)

The tick writes no wrapper damage; its outcome is a kill / confuse fork. The
resist word has two producers. `0x801F6BF0..0x801F6C24` reads `ctx[+0x287]`
(the scripted-fight flag) and, when it is set, indexes
`0x801C9348[victim_seat - 3]` and tests the monster record's `+0x20`: a
non-zero byte branches to `0x801F6CB8`, which stores a literal `1` into
`0x801F853C`, and the `rand()` throw at `0x801F6C28` never runs. So a scripted
boss's immunity is forced, not rolled.

The phase target forks on the **kill roll alone** (`beqz v0, 0x801F7E48` at
`0x801F7E04`): a non-zero roll takes the confuse path and its unconditional
`sb 0xF, 0x279` at `0x801F7E28`. The resist word only suppresses the victim
writes inside each path.

`capture`: on the Gaza 2 fight (`ctx[+0x287] = 4`, record `+0x20 = 1`) the
driven cast reads `0x801F853C = 1` on the first tick after arm `0`, kill roll
`0x801F8534 = 6`, leaves the boss's `+0x14C` at 15000 and `+0x16E` and
`+0x21C` untouched, and still walks `13 -> 15`. The same record carries the
scripted boost profile live: record ATK 288 / UDF 222 / INT 220 install as
360 / 444 / 247 (`x5/4`, `x2`, `x9/8`), against the random encounter's
17 / 15 / 10 installing as 17 / 25 / 12.

**Arm 0's credits.** Once both words are drawn, arm 0 credits the outcome
(`0x801F6D30..0x801F6F28`), the resist word first: a resisted cast adds `4` to
the caster's XP word for the spell and points `0x800774AC` at the line
`0x801F8528` ("No effect."); otherwise the victim's name `+0x1BC` goes into the
buffer `0x801F8544` (`FUN_8003CA78`), and the confuse leg adds `8` and appends
`0x801F8518` while the kill leg adds `0xC`, appends `0x801F8500` and adds one
to the caster's record `+0x9C` (`0x801F6F0C..0x801F6F18`). Each XP add is
skipped while the special-battle word `_DAT_8007BAC0` is up. Arm 13 raises the
message bar on its pass, ahead of the fork (`FUN_801D8DE8(0x5B, 0)` at
`0x801F7DDC`, `ctx[+0x18] = 0x5B`), so every outcome shows its line, and
frees the attack name arm 8 put up (`FUN_800319A8(0)` at `0x801F7DF0`), so
the line opens with no caption over it. The body
holds no damage call, so the cast folds nothing: `capture`, the cast-sequence
recording of a confused Nighto on `party_basic_attack_vs_gobu_gobu` holds the
Gobu Gobu's `+0x14C` at 76 through the whole cast. Port:
`World::nighto_verdict` (the credits, `NightoOutcome::arm0_credit`), the fold
waived for a party's cast, and the bar from
[`World::apply_cast_kill_results`](notes-directors.md#instant-kills-records-and-result-lines).

**Arm gates.** Every counted arm drains the halfword `ctx[+0x6D8]` by the
frame product and holds while it reads non-negative; the director
`cast_module_camera::nighto_direct` carries them and the body runs on the pass.

| Arm | Gate | Countdown it leaves |
|---|---|---|
| 3 | the band timer reads `0` | - |
| 4 | the stream poll | `scalar * 129` |
| 5, 6, 7, 8 | the countdown | `scalar * 96`, `scalar << 6`, `scalar * 180`, - |
| 10 | the creature's loop counter `+0x21B` stops reading `0xFF` (`0x801F7AC0`) | `scalar << 7` |
| 11, 13, 15 | the countdown | -, the leg's (`scalar * 120` kill, `scalar * 70` confuse) |
| 14 | the victim's colour word `+0x04` reaching `0`; a resisted kill also lets go once the countdown is spent | - |

Arm 10's `+0x21B` is the clip's loop counter
([the loop counter](port.md#the-creatures-loop-counter-0x21b)): the commit of clip 2,
which arm 8 staged with the `+0x1DC` cut, seeds it with the count `0xFF`, and
it leaves the sentinel when the clip reaches its park on frame 19. The port
also waits for clip 2's commit, so its own pass order cannot let clip 1's
count through. Arm 12 writes the victim's colour word `0x20080200` before arm
14 polls it.

**What it puts on screen.** Four arms call `FUN_80021B04`, and every record
they seat calls back into the module's stager `0x801F7FA8` through move-VM
op `0x20`; the director reports the arm calls (`nighto_direct`) and the band
runs the stager calls (`World::run_part_stager_calls`).

| Arm | Seats | Where | Its stager calls |
|---:|---|---|---|
| 4 | `0x801F81D0` (the black summoning disc), `0x801F8280` (its flash) | the grid point on the floor | the disc calls arm `1` in a loop of count `5`, `0x12` frames apart: a yellow ring `0x801F8370` each, sized off the disc's live inner radius |
| 5 | `0x801F82C0` (the crystal, library mesh `18`) | the grid point `0x200` under the floor, yawed by the heading from the victim to the point | arm `0` once: eight rays `0x801F8314` fanned round the crystal |
| 10 | `0x801F83BC` | `0xA0` ahead of the creature, `y = -0x1A4` | arm `2` in a loop of count `8`: the yellow rings `0x801F8414` of the song |
| 11 | `0x801F845C` | back from the victim by `sin(f) * ctx[+0x6D0] / 0x6000`, `y = -0x140` | arm `3` in a loop of count `7`: the red rings `0x801F84B8` that close over the victim |

Arm 4 writes only the point's `x` / `z` and a zero yaw into its stack trios
(`0x801F7228..0x801F72C8`); the height and the pitch / roll slots keep what
earlier code left there, and the port seats the disc flat on the floor, as
the capture shows it. Arm 5 likewise leaves the pitch / roll slots unwritten
and the port seats the crystal level. The crystal rises through the floor
clip its program raises (op `0x10`), and once its rays are out it drops the
clip and ramps `+0x7A` (op `0x11`): the model draw's shatter gate breaks it
into shards that fly off and reveal the creature
([renderer.md](../renderer.md#the-shatter-renderer-fun_80029888--fun_80029dd8)).
The red wash of arms 11..13 is the rings' own colour: `0x801F845C` and
`0x801F83BC` are `0xC8`-red discs of radius `0x200`, and each ring they call
for expands over the frame.

The stager's arms `1..3` seat their record on the calling part's position and
rotation (`a0 = part + 0x14`, `a1 = part + 0x24`). Arm `1` first stores the
caller's `+0xB4 - 0x20` over the ring record's two radius words
(`0x801F8388` / `0x801F838A`, op `0x13`'s `v10` / `v11`), so each ring starts
where the disc's edge stands. Arm `0` seats its eight rays at
`trunc(sin / 32)` / `trunc(cos / 32)` back along the crystal's `+0x26`, at
`y = -0x15E`, and writes into each ray it seated: `+0x54 = i`,
`+0x84 = ((rand & 0xFF) - 0x80) / 2`, `+0xBA = -0x160`,
`+0xB4 = rand % 0x3F + 0x40`, `+0xB6 = rand % 0xFF + 0x200`,
`+0x28 = i * 0x200 + (rand & 0x1FF)` (`0x801F8080..0x801F8154`).

## PROT 0908 (Zenoir)

**The seat lands on arm 4's pass.** Arm 4 polls the creature stream
(`jal 0x8003F2B8` / `bne` to the busy return at `0x801F6E20..0x801F6E28`) ahead
of the installer (`0x801F6FC0`) and stands the creature on its stage point
right behind it, so retail's creature is first drawn there with one advance
(cursor `4`, phase byte `5`). Seated as the phase reaches arm 4, it would stand one pass early on the caster's point and take an extra
step-`1` advance (`4`, `8` against `4`). PROT 0903 and 0906 poll the same way
(`module_seat_arm::SEATS_ON_PASS`); Gimard's first rows read `2`, `8` and
Zenoir's `4`, `16`, `32`, retail's. What still differs is the seat pass's
length: retail's overruns to three vsyncs, the engine's runs one, which is the
[frame span](../battle-stage-camera/frame-step.md#a-frames-span)'s. Grade `disassembly` +
`capture`.

**The slam clears the caption.** Arm 11's exit, the pass the creature lands on
the victim, calls `FUN_800319A8(0)` (`0x801F7BE0`) before it raises the readout flag
(`0x801F8104`), so retail's shatter runs with no attack name over it. The port kept
`Vertical Hammer` up through arm 12. Grade `disassembly` + `capture`.

**Stepping over the victim.** Arm 8 holds on `FUN_8004E2F0(7, victim)`
(`0x801F7628`) while clip 2's root motion walks the creature on a fixed
facing, and it has no other exit. The step is `speed * frame step * +0x21D /
8`: speed 255, step 4 and rate 4 go 510 units a pass. The range law reads slot
7's size off `0x801C9348[4]`, the cast's streamed actor record `FUN_801F19EC`
installs, so the window is `(creature + victim) * 3 / 5 * 16` units either
side: Zenoir's record reads `30`, and against a Theeder (`+0x1F = 14`) the
compare's sum reads `26`, a window of `416` either side, which a 510-unit
stride cannot clear. Captured with the [forced-battle
probe](../../tooling/pcsx-redux-automation/probe-traps.md#the-forced-formation-battle-probe)
on `battle_jou_theeder_v3_strike` against each of the three Theeders and
against one moved between two stride points: the poll returned `1254`, `744`,
then `0` at `235`, and arm 8 exits every time. The port reads the same size
(`World::creature_size_class`, from the cast record's `+0x1F`);
`World::creature_ran_past` stays as a guard for a body with no record, read as
size `0`. Grade `disassembly` + `capture`.

The director `cast_module_camera::zenoir_direct` carries every arm's gate:

| Arm | Gate (address) | Then |
|---|---|---|
| 5 | countdown (`0x801F7234`) | `scalar * 180` |
| 6 | the creature's clip `+0x1D9` leaves `0` (`0x801F7328`); the countdown drains untested | turns the creature onto the victim, `ctx[+0x6D8] = 0` |
| 7 | the creature's clip reads `2` (`0x801F754C`) | the word climbs a frame product a pass and every pass snaps a pull-back framing off it, focused on the creature's body pair `+0x3C` / `+0x40` as arms 6 and 8 are (`0x801F755C`), which the pose carries a few hundred units off its ground pair |
| 8 | `FUN_8004E2F0(7, victim) == 0` (`0x801F7628`) | the opening hit |
| 10 | countdown (`0x801F797C`) | the creature moves onto the victim's body pair, and every live monster seat whose ground pair lies under a Manhattan `0x400` of it is shown (`0x801F7A2C..0x801F7A9C`): the seats arm 11's splash can strike |
| 11 | the creature's `+0x36` falls to `-0x12B` (`0x801F7BA8`) | the finisher; `scalar * 192` |
| 12 | countdown (`0x801F8294`) | `0xFF` directly |

The victim every arm names is the one arm 0 latched: the prologue reads the
caster's `+0x1DD` on arm 0 alone and stores it into the module word
`0x801F8BA8` (`0x801F6B6C..0x801F6B74`), and every later arm reads it back
from there (`0x801F6A5C`). Arm 8 turns the caster's `+0x1DD` to the enemy-row
code `9`, so a live read past it names no seat. The port reads the latch
(`World::run_cast_module_code`); read live, arm 10's reach stood on an empty
slot's pair and arm 11 struck the victim with the splash's two thirds and a
monster out of reach with the rest (`battle_kor_spoon_strike`, Dead Bone
`999` to `776` where retail leaves it whole, its cues the film's three extras).

**Only a seat the finisher kills fades.** Both arm-11 hits clear the struck
seat's `+0x21C` and then raise the defeat fade (`+0x21C = +0x225 = 2`) only
when the hit has emptied its HP: `sb zero,0x21c` / `lhu v0,0x14c` /
`bne v0,zero` at `0x801F7D70..0x801F7D98` for the primary and
`0x801F7F88..0x801F7FB0` for the splash. A survivor keeps `0` and stays
drawn (`zenoir_tick`). Read the other way round, a victim that lives through
Zenoir fades to a zero colour word and fights on invisible until the next
round's reset. Because the fade goes up before the knockdown ends, the
clip commit's death arm finds `+0x21C` already at `2`; its defeat cue `0x0D`
and its Monsters Defeated credit both sit behind the victim's `+0x1DC` bit 3
(`0x8004B184`, `0x8004B200`), not the fade, and the port's death arm reads
the same bit (`World::finish_battle_reaction`). Grade `disassembly`.

Arms 9..12 move the creature's height themselves (`8 * scalar * delta` a
pass, up in 9 and 10, down in 11 and 12). The strike and the shatter have no
shot of their own: arm 10 cuts to the victim at the band's depth
`ctx[+0x6D0]`, and arms 11 and 12 add to pitch, yaw, TR y and TR z every
pass (`0x801F7B40..0x801F7B88`, `0x801F8184..0x801F81B0`), the pull-back the
shards fly in.

The creature's render node `+0x42` (the floor clip, see
[renderer.md](../renderer/mesh-leaf.md#what-a-raised-0x42-draws)) goes up as arm 4 seats
it (`0x801F7094`) and down on arm 5's exit (`0x801F7254`): its appear clip
starts under the floor and climbs out through the summoning beams, so nothing
of it shows while the beams stand. Arm 11's hit raises it again
(`0x801F7D7C`, inside the targetable-victim branch), and the creature sinks
through the floor in arm 12. The director carries the byte
(`ModuleCamState::creature_floor_clip`); the host puts it on the seat's draw
every pass. The branch test is the victim's `+0x16E & 4`
(`lhu v0,0x16e(s6); andi v0,v0,0x4; bne v0,zero,0x801F7D9C` at
`0x801F7BF8..0x801F7C04`): a non-targetable victim takes neither the hit nor
the clip, and the director reads the bit off
`ModuleCamState::victim_untargetable`. Arms 4, 6 and 11 spawn their records
on the creature's plane pair (`ZENOIR_SEAT_SPAWNS`, `ZENOIR_STRIKE_SPAWNS`,
`ZENOIR_SLAM_SPAWNS`).

The green mound that rises inside the summoning beams is two of arm 4's
records, `0x801F85D4` and `0x801F8638`: textured cones (op `0x1F`'s texture
mode `4` over tpage `0x0D`) whose inner height climbs for nine frames, after
which op `0x11` ramps their `+0x7A` and the model draw's shatter gate throws
them apart in shards.

Its records call the stager `0x801F8310` (op `0x20`), which the band runs
off the calling parts (`World::run_part_stager_calls`):

| Stager arm | Caller | Seats |
|---:|---|---|
| 0 | the flash `0x801F8584`: a loop of count `0xC` calling it `9` frames apart, then once more | the red floor ring `0x801F869C` on the caller |
| 1 | `0x801F880C` (arm 6): a loop of count `5`, `0x13` frames apart | the flash `0x801F8880` on the creature's body point `+0x3C..+0x40`, then eight rays `0x801F8828` on the same point, each written as Nighto's are but with spin `(rand & 0xFF) - 0x80`, length `-0x80` and radius `rand % 0x1F + 0x20` (`0x801F83D4..0x801F84A0`) |
| 2 | the slam `0x801F8AA0` (arm 11): a loop of count `0xF` with no wait, turning `+0x26` by `0x100` between calls | two blasts `0x801F8ABC` on the caller, the second's speed `+0x98` halved (`0x801F84E0..0x801F8500`): the final explosion's fireballs |

The body point stager arm 1 reads is the creature's whole display trio `+0x3C / +0x3E /
+0x40` (`a0 = creature + 0x3C` at `0x801F83E0..0x801F83EC`): the pose centroid off the
ground pair, at the centroid's height. The port seated the flash and the rays on the
creature's live ground `x` / `z` at its seat height `0`, so they fanned out from the floor
a few hundred units off retail's point (`(256, 0, -2304)` against retail's
`(273, -316, -2488)` in a `--retail-parts` recording, whose ray spins, radii and rolls the
engine matched word for word on the rand track); on the display trio arm 7 of the `0x86`
film reads `.962` against `.822` on `--retail-steps --rand-track`. PROT 0906's arms 4 and 5
read the same point. Grade `disassembly` + `capture`.

The trio is the one the pass before drew with. Only the draw's pose decode `FUN_8004998C`
(from `FUN_80048A08`) stores `+0x3C..+0x40`, and the stager call runs in the calling part's
tick, ahead of that pass's draw. A RAM image inside arm 7
(`captures/film-retail/_w81-s5d/s86_arm7_ram`, retail vsync `1101`) holds the two live ray
groups at `(278, -334, -2540)` and `(278, -338, -2546)`: the creature's centroid on clip
cursors `544` and `624`, where the groups were seated on `560` and `640`. Every other word of
the rays is the port's on the same cursor (radii, spin, phase), so the `rand()` draws are
retail's. The port read the pose its own pass had just advanced to, a pass ahead and one to
two units off, which moved every ray corner a pixel on about four corners in ten. Seated on
the snapshot taken at the head of the pass (`World::stager_creature_body`,
`BattleState::readout_pairs`), arm 7 of the `0x86` film reads `.994` on retail's steps and
words (`.933` a pass ahead), and PROT 0906's arms 9 to 12 stand on the same point (`s84`
`.9901`). Grade `disassembly` + `capture`.

The run over the victim slows as it goes. Arm 9's pass and every pass of arm 10 take
`(step * scalar) / 4` off the root speed of the creature record's third part entry, clip `2`
(`lw a1,0x54(v0)` off the record pointer `0x801C9358`, `sh v0,0xc(a1)` at `0x801F7870` and
`0x801F7954`), ahead of arm 10's countdown test, and arm 10's leaving pass zeroes it
(`0x801F79E4`) as it stands the creature on the victim's body pair. Run at the disc's
speed through the arm, the creature crosses `6367` units where a recording's crosses
`4940`, gaining `936, 872, 808, ..` every two passes; with the brake
(`seru_magic_ticks::zenoir_brake`) the engine's run ends on retail's `(-455, 5408)` and arm
10 reads `.965` against `.951` unbraked on `--retail-steps --rand-track`. Grade `disassembly` + `capture`.

## PROT 0909 (Viguro)

The two phases the tick does not name (`3`, `8`) are released by the module's
stager `FUN_801F7AF4`, which only the move VM's op `0x20` reaches. Arm 2
spawns record `0x801F7E18`, whose script is `WAIT 0x7F` then op `0x20` arm
`0`: the stager seats the creature at `(0, 0xC00)` facing `0x800` and steps
phase 3. Arm 7 spawns record `0x801F7F20`, which waits `0x13`, loops a
20-vsync body six times and calls arm `1`, stepping phase 8. The port queues
every op-`0x20` call a module's parts make (`CastFxState::module_stager_calls`)
and runs PROT 0909's through its stager on the module's next tick, so both
rendezvous fall where the parts' own waits put them. Arm 7's record is the charge ball,
seated on the creature's display trio (`a0 = creature + 0x3C`, `0x801F6F6C`): a
`--retail-parts` recording holds it at `(-3, -269, 386)`, the body's centre, over a seat
at `(0, 0, 492)`. On the seat anchor the ball stood off the body and showed as a glint
on one claw (`0x87`'s arms 8 and 9 `.965` / `.967` to `1.000` on retail's steps). The seating arms `2`, `3`, `4` and
`6` run on the caller's frame instead, right after the frame's part tick
(`World::seat_viguro_stager_spawns_now`), as retail's call inside the caller's step
seats them: queued to the next tick, every ring arm 12's emitter `0x801F8158` seats
stood a battle frame (one `+0xC0` step of radius) behind retail's, and arm 12 read
`.590` frame by frame (`.667` on the caller's frame; the rest is the bolts' `rand()`). So do
the two rendezvous arms, phase step and all (`World::run_viguro_rendezvous_now`). The
frame that makes arm 0's call already runs arm 4 on retail: the recorder's first row
behind it reads phase `4` and a cost of `246` hblanks, the step-`2` rung of arm 4's
[table](../battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is) entry, so the next pass opens
on step `2` and sheds the creature's first spark (`0x8004A634..0x8004A884`, six words).
Queued to the module's next tick, the step stayed with arm 3, that pass ran on step `1`
and shed none, and the film's `rand()` stream parted from retail's there. The engine's
part tick runs in the frame tail, after the pass has pushed its cost, so the stepped pass
is priced again on the arm it leaves on (`World::reprice_pass_on_rendezvous`, from the
ring as it stood before the push). The `0x87` film reads `.920` against `.911`, and its
stream holds retail's words through arm 4. A host that does not
seat one of the two records (no disc, or a driver that steps the module
without the band seam) keeps that record's clock in its place
(`cast_module_camera::VIGURO_STAGER_CALLERS`, `CastFxState::module_record_clocks`):
armed on the pass whose arm spawns the record, dropped when the record is
seated as a part. A rendezvous phase with no record behind it holds, as
retail's does.

The director `cast_module_camera::viguro_direct` carries the rest: arm 4 holds
while the creature's `+0x38` is at or past `0x200`, read off the seat the stager's
arm 0 has just stood at `z = 0xC00` (an early seat idles at the caster,
which reads as arrived and cuts to the creature shot while retail's still frames the
vortex: arm 4 `.982` against `.036` frame by frame); arms 5, 7, 9 and 11 drain
the countdown; arm 12 **climbs** it by a quarter of the frame product until
it reaches `0x201`; arms 11..14 add to the yaw global every pass.

Arm 9's pass hides the creature: `+0x21C = 0xFF` **and** its colour word
`+0x04 = 0` (`0x801F6FD0..0x801F6FE4`), the pair the hosts' draw gates read,
then stores the neutral word `0x20080200` on every enemy seat with HP left
(`0x801F705C..0x801F7084`). With the flag alone the creature stayed drawn on
its arm-7 blue tint through arms 10..14, over the enemy-row shots retail
frames without it.

Stager arm 0 also zeroes the creature's colour word and gives it impact
selector `2`, which arm 1 clears (`viguro_stager`): the burning-body emitter
sheds effect-`0x10` sparks off the creature through arms 4..7, the blue crackle
round it in the close-ups. A `--retail-parts` film holds the same number of live
effect-pool children on both sides at every sampled pair (fifteen through arm 5).
They draw at 0.6 of the default size: the tick's arm 0 stores the effect pool's
sprite scale `0x600` (`0x801F6BC4..0x801F6BCC`) and arm `0xFF` restores `0xA00`
(`0x801F7908..0x801F7910`) ([effect VM](../effect-vm.md#pass-2---render)). At the
default scale the port's sparks covered about three times retail's pixel area;
at the module's, the `0x87` film's arm 5 reads `.946` and arm 8 `.948`.

Stager arm 1 also spawns a held additive fade, black to `(0xC0, 0xC0, 0xFF)`
over `0x1E` frames, and parks it at `ctx[+0x102C]` (`0x801F7BFC..0x801F7C4C`):
the pale blue the screen rises to while arm 9 counts down, which arm 9's
pass kills before its own fade-out. Arm 11's pass draws one streak
(`FUN_801E1D98`, trail `5`) and seats `0x801F7FE0`, `0x801F8094` and
`0x801F8158` on the camera's focus negated back to a ground point - the
ring and the column of light; arm 12 draws sixteen streaks every pass, ahead
of its gate, about the same point (`viguro_charge_ring`: angle
`(i << 8) + (w/2 & 0xFF)`, each lane `table * (w/2 + 0x200) >> 11` off the
climbing word `w`). The pass climbs `w` by a quarter of the whole frame product first
(`0x801F73BC..0x801F73C0`) and lays the ring off the climbed word (`0x801F73CC`); the
port deals the ring on the tick that opens the pass, so it reads the word that tick
has climbed plus the rest of the pass's climb. Off the one tick's word, every
streak's anchor stood about `0.8` of a pass behind the `--ribbon-trace` recording's,
and the streaks whose chain length sits on a segment's edge drew a segment fewer or
more; with it the anchors match the recording's unit for unit, the cast's `rand()`
stream holds retail's words through arm 13, and arm 12 reads `.756` against `.672`.

**A streak is drawn as its call built it.** With the stream seated, the frame's draws
fall in retail's order: counted in LCG steps between the seed word's per-vsync samples,
the frame driver's discard and the sixteen calls come first (`253`), then two words, then
the burning bodies' twelve, on both sides; and a `--ribbon-trace` recording's seed for every
call matches the engine's deal, the three anchors whose top edge spans more than `0x40`
(`0x801E1E5C`) drawing nothing on both. The bolts still differ when the hosts
re-run each call on the drawn frame's camera and the point as it stood at the draw, a
few units off the pass's: every jitter draw is taken modulo a span read off the
projected box (`rand() % (w / 2 + 1)`, `0x801E1EA0`), so the same words would draw other
bolts. The deal keeps the packets each call built
(`BattleState::cast_ribbon_quads`, `flight_ribbon_quads`) and the hosts draw those, as
retail's frame shows the packets the call linked. Arm 12 reads `.881` against `.755`
on `--rand-track` and the film `.964` against `.935`; the same draw serves every module
ring and a landed bolt's ribbons. Grade `capture`.

**Arm 12's ground ring is retail's part for part.** The ring `0x801F7FE0` and the column
`0x801F8094` turn from red `0xCB0000FF` to green `0xCB00FF00` on their own programs, and a
`--retail-parts` recording holds the same radius, height and level channels on both sides
(inner `1024`, outer `2976`, heights `-512` / `0`, level `3808` at the green's peak). A
`--prim-calls` recording shows each drawn once a frame through the dispatcher with a
`128`-packet object, the battle VRAM's texture page `0x8A` and CLUT row `490` match the
engine's byte for byte, and both parts' model lists hold one slot. The recorded green floor
is the PCSX-Redux instrument's arithmetic, not a second layer. A RAM image of an arm-12
frame, its ordering table walked over the frame's VRAM, puts four layers on a floor pixel:
the stage floor, the ring (`0x3E`, colour `(8, 246, 8)`, ABR `3`), and the stager's held
additive fade (`0x2B`, `(0x73, 0x73, 0x9B)`, ABR `1`) over them. The recorded pixel is that sum
with the ring's modulate unsaturated, `texel * 246 / 128` quartered (`G` `27` against `27`
predicted, `31` where it saturates): that emulator clamps only the sum, where the console
clamps the foreground first ([renderer](../renderer/knobs-faithful.md#psx-mode-blends-at-the-gpus-5-bit-precision)).
With the instrument blending the raw modulate, arm 12 reads `.978` against `.881` and the
`0x87` film `.986` against `.964` on `--rand-track`. Grade `capture`.

## PROT 0910 (Swordie)

<a id="prot-0910-swordie"></a>

Arm 2 seats the creature and stages clip `1` with the bump on one pass
(`sb s8,0x1DA` / `sb s8,0x1DC`, `0x801F6DB0..0x801F6DB4`, right behind the
installer); the host seats after the tick, so `World::run_cast_module_code` holds a
store made while a seat is owed or pending, as a director's is, and the seat lands it
behind the installer's resets on the same pass ([the seat pass](port.md#the-seat-pass-ticks-the-new-node)).
Arm 3's bare clip `0` then waits for clip `1`'s natural end (the clip-gated list).
Arm 3 also stores the creature's cursor (`0x70`) and radius (`0x2A0`) on every pass
(`0x801F6EC0..0x801F6EDC`), so clip `1`'s first seven frames never show. Grade `disassembly`.

The cast opens on two **opaque** panels that cover the whole frame and fall
away along a diagonal cut. Both are drawn by the module's own builders, which
read only module words:

| Routine | Called from | What it draws |
|---|---|---|
| `FUN_801F7C18` | arms `0..=4`, every pass, held or not (`0x801F6C80`, `0x801F6C90`, `0x801F6CD4`, `0x801F6F44`, `0x801F7030`) | two `0x38` `POLY_G4` from the vertex tables `0x801F8D6C` / `0x801F8D7C` in grey ramps (`0xC0` / `0xB0` over `0x80` / `0x70`, and `0xB0` / `0xA0` over `0x70` / `0x60`), linked at entry `3` |
| `FUN_801F7DD0` | arm `3`, every pass, before the panels (`0x801F6F3C`) | the slash: below a split counter of `0xE` two `0x32` `POLY_G3` heads riding the cut at row `16 c` with two `0x3A` `POLY_G4` trailing to the top of the frame; from `0xE` two quads along the whole cut that widen with the counter. Red `(0x80, 0x40, 0x40)` on the cut, `(0x40, 8, 8)` outside, entry `2` |

Arm `0` seeds the tables with the frame's two halves cut along
`(0x80, 0)..(0xC0, 0xE0)`. The split counter `0x801F8D8C` grows by
`(rate * speed) / 4` a pass in arms `3`, `4` and `5`: arm `3` holds below
`0x40` (the streak runs down the cut), arm `4` rewrites the tables from it
(the left panel by `(-4c, 8c) .. (-2c, 2c)`, the right by `(6c, 3c) .. (4c,
2c)` per corner) and holds while it is at most `0x80`, arm `5` holds below
`0x169`. At a step of `32` that is 8, 17 and 46 passes, the measured dwell.
The streak's packets set no draw mode; retail frames show it brightening the
grey panels to near-white pink, which only `B + F` does.

Port: `seru_magic_ticks::swordie_tick` carries the counter, the tables and
the arm gates and records which builder ran on the pass
(`SwordieDraw`); `legaia_render_kernels::cast_swordie` builds the packets and
`engine-screens::screen_layers` draws them for both hosts from
`World::swordie_draw`.

Arm `2` ends the band's flash-out before the panels open: past its CD poll it
sets the done bit on the fade parked at `ctx[+0x102C]` (`0x801F6CFC..
0x801F6D14`), which is the band's own `0x34` flash-out (`sw v0,0x102C(v1)` at
`0x801E4BC0`), and spawns a short additive flash of its own, `(0xC0, 0xC0,
0xE0)` down to black over `0x10` frames (`0x801F6DD8..0x801F6E08`). The
panels therefore show grey a few frames into arm `3`, not white. Arm `2` also
seats the creature half a unit from the victim toward the caster, facing that
way (`+0x46 = h`, `+0x34 = victim.x - sin(h) / 2`, `+0x38 = victim.z -
cos(h) / 2` at `0x801F6D40..0x801F6DD4`, `h` the heading from victim to
caster turned half round).

Port: the arm gates are the ones above plus the arm-`6..0x0A` timers
(`swordie_tick`); `cast_module_camera::swordie_direct` carries arm 0's cut,
arm 2's placement, the captions of arms 4 and 5, the creature framings of
arms `5..9` and arm 10's sway ([body-paced directors](notes-directors.md#body-paced-directors));
the presentation hook fires arm 2's kill and flash.

The settle arm `0x0A` leaves on the victim, as Gimard's does: past its countdown a dead
victim (`+0x14C == 0`) holds the arm until its defeat fade has walked the render word
`+0x04` to zero, and a living one until its committed clip `+0x1D9` is idle again
(`0x801F7B8C..0x801F7BBC`). Let through at once, a dead victim runs the arm `173` ticks on the Gobu
Gobu film where retail's runs `185`; on the fade it runs `185`,
and the Done band behind it reads `.984` against `.972`. Grade `disassembly` + `capture`.

Arm 10 makes its four slash calls ahead of its sway (`jal 0x801F81DC` at `0x801F7A08`,
then the hit count read at `0x801F7B04`), so the sway adds the yaw of the count this
pass's slashes leave. Each landing stages the victim's reaction with the bump
(`sb v0,0x1DA` / `ori 1` at `0x801F8960..0x801F8980`) and the victim's own node tick
cuts its playing flinch there, carrying the body along its facing by the flinch's
`+0x0E` pro-rated by the advanced cursor (`0x80047950..0x80047A28`): a `--watch` on Gobu
Gobu's `+0x38` reads `+23` from `0x800479CC` on each of the three cuts of arm 10. A
director that runs ahead of the body reads the count the pass before, re-arming
the landed slash's sway a pass late (`+116` units of yaw where retail turns `-228`), and
a module's stage committed at once from ahead of the seat's tick carries nothing, which
leaves the victim `69` units short by the arm's end. The port's director reads the count
this pass's slash calls leave (`World::feed_seru_cam`), and a module's reaction is staged
for the seat's own tick (`World::stage_battle_reaction_entry`). Both sides then hold the
victim's pairs and the camera to the unit through the arm: arm 10 reads `.984` against
`.911` without the two and `s88` `.987` against `.975`. Grade `disassembly` + `capture`.

The strike's after-images are a store of the module's, not the disc's. Arm 7's pass
writes the solo byte `1` into the creature record's third part entry (`lw v0,-0x6CA8(v0)`
the record `0x801C9358`, `lw v0,0x54(v0)`, `sb s8,0x87(v0)` at `0x801F7708`), clip `2`, the
strike clip arm 5 staged, over the disc's `0`. The anim tick keys the history ring on
the playing entry's byte (`0x80048044..0x80048060`: id `0x11` for a byte of exactly `1`),
so from that pass the ghost walk draws the creature: a `--ghost-trace` recording holds
seat 7 at ring depths `2` and `4` on every pass of arm 9 (`0x88`, `46` draws). Without the store
no ghost of the creature draws; with it (`SWORDIE_SOLO_FLAG`, `World::write_clip_solo_flag`)
`s88` reads `.9751` against `.9694` on `--retail-steps --rand-track` and `.9732` against `.9675`
on its own steps. From arm 10 the creature stands behind the eye, and the render
dispatcher's near reject drops its draw tick and the ghost walk inside it, so the
recording holds no ghost there although the clip, ring and rate run on
([a body behind the eye](../battle-actor-rendering.md#the-after-image-ghost-walk-fun_80049348)). Grade `disassembly` + `capture`.

## PROT 0911..0913 arm holds

<a id="prot-0911-0913-arm-holds"></a>

Orb, Freed and Nova hold almost every arm on **one module countdown** (Orb
`0x801F8558`, Freed `0x801F92A8`, Nova `0x801F9124`): the arm subtracts
`rate * speed` (`lbu 0x7F` times `lbu 0x69` off `0x1F800314`), holds while
the word stays positive (`bgtz` to the busy return, the `sw` in the delay
slot), and on its pass stores or adds the next arm's span as a multiple of the
scalar. Because the drain scales with the frame step, an arm's length in
vsyncs does not depend on the cadence, so the engine, which runs the body
once a vsync, drains the scalar alone. With the scalar at `8`:

| Module | Arm: ticks |
|---|---|
| 0911 Orb | 3: 128, 4: 100, 5: 180, 9: 256, `0x0A`: 256 |
| 0912 Freed | 3: 128, 4: 64, 5: 64, 6: 64, 7: 32, 8: 32, 9: 32, `0x0A`: 148, `0x0B`: clip, `0x0C`: 16, `0x0D`: 128, `0x0E`: 64, `0x0F`: 128, `0x10`: 64, `0x11`: 64, `0x12`: 128, `0x13`: 32 + row |
| 0913 Nova | 3: 64, 4: 160, 5: 64, 6: 32, 7: 240, 9: 128, `0x0A`: 128, `0x0B`: 64, `0x0C`: 64, `0x0D`: 48, `0x0F`: 64, `0x10`: 257, `0x13`: 129, `0x14`: 128 + victim |

The holds that are not the countdown:

- **Orb arm 4** holds on the creature's own height: arm 3 seats it at
  `+0x36 = -0x320` (`0x801F70EC`), arms the clip's park (`+0x21B = 8`,
  `+0x176 = 0x80`) and stands its cursor on the park frame (`+0x68 = 0x30`
  through the anim node, `0x801F70D8..0x801F70E4`), so the orb holds its pose
  from the drop's first pass; the port walked the cursor up to the frame and
  released the park three passes late (`SeatArmWrite::cursor`), arm 4 adds `rate * speed` a pass and holds
  while it reads negative (`bltz` at `0x801F7408`), so the creature drops to
  the ground. Arm 5's pass steps it an eighth of a unit along its facing and
  lifts it to `-0x400`, then jumps to arm 9.
- **Freed arm 9** holds on the shatter word `+0x1BA`, which arm 8 already
  drained beside its countdown: `scalar << 7` less `2 * rate * speed` a pass
  over arms 8 and 9.
- **Freed arm `0x0B`** holds until the creature's clip cursor (the anim
  node's `+0x68`, a 12.4 keyframe cursor) reaches `0x49` (`slti v0,v0,0x49`
  at `0x801F785C`), then stores `scalar << 4`.
- **Nova arm `0x10`** raises the word by `(rate * speed) / 2` and holds while
  it is at most `0x400` (`slti a2,0x401` at `0x801F80A8`), lifting and
  spinning the victim on the way; arm `0x13` drains it again and holds until
  it is spent (`blez` at `0x801F82A0`) before rolling the damage.
- The settle arms (Freed `0x13`, Nova `0x14`) add the row or victim poll to
  the gated drain.

Retail's measured dwell runs longer than these on the arms that draw the
heavy effects (Swordie's wind-up 347 vsyncs for 64 passes, Freed's shatter
arms three times their pass count): the frame step stays at `4` while a frame
takes longer, so the drain per pass undercounts the vsyncs. The port matches
the pass count. The overrun is the emulated frame cost, which no game state
the engine carries decides; the cast-sequence oracle measures retail on its
[game clock](../../tooling/cast-sequence-oracle.md#the-game-clock) so the overrun
does not score as engine error.

Port: `seru_magic_ticks::{orb_tick, freed_tick, nova_tick}`. Each of 0910..0913
has a `ModuleProfile::body_paced` profile, so `0x36` holds on the body and the
creature walks nowhere the module does not move it (the stager's generic walk
otherwise drove Swordie's root-motion clip off the stage and parked the band
in phase `0xFF`). Nova's victim lift, spin and landing and its handle writes
are ported beside the tick
([module stagers and spawn reports](port-spawns.md#module-stagers-and-spawn-reports)). The
camera arms are the [body-paced directors](notes-directors.md#body-paced-directors).
