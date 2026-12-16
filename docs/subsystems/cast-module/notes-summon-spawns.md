# Module notes: summon spawns, stagers and close-ups

Part of [cast modules](../cast-module.md): the summon directors' spawn calls, Horn's stager and ring, Ozma's close-up and the band's release.

## Spawns

Each module's `FUN_80021B04` / `FUN_80050ED4` calls are seated on
the pass their arm makes them (`cast_module_camera::creature_arm_spawns`,
`ModuleProfile::stages_spawns`), with the record its `a2` names and the
point, angles and scale its `a0` / `a1` / `a3` carry. The table is read off
each image's disassembly: a straight-line walk of every arm from its entry
(the stack trios the prologue zeroes, the halfword stores into them, the
`lui` / `addiu` of the record), with the loops (Gilium's rings, Meta's ten
steps, Ozma's columns, Horn's party loop) and the seat-relative points read
by hand. A few calls run on every pass of their arm, held or not (Mushura's
rampage, Jedo's sparks, Ozma's flames). Two kinds of point are not carried:
a `rand()` spread (seated at the spread's centre) and a height off the victim's
`+0x3E` (Barra arm `0xB`, seated at `z = 0`). Mule arm 17's five calls stand
on the live camera focus at the TR z global as the scale
(`SpawnAnchor::CameraFocusTrZScaled`), whose `0x380` sphere draws on the
wrapped halfword lanes of [the camera-relative node matrix](../renderer/view-matrix.md#camera-relative-nodes-fun_8001cf50). The records only a module's
own stager seats (reached through a part's op-`0x20` call) are seated whole on
the stager's first tick, except where the stager is ported and runs off those
calls.

**Horn's stager** `FUN_801F7EA4` is the ported one
(`cast_module_ticks::horn_stager_spawns`). Arm 0's record `0x801F857C` runs
a `0x4000`-pass loop (op `0x18`) of an op-`0x20` call to arm 0 and a wait of
`0x0B` (op `0x09`), and each call seats four sparkle triples `0x801F859C` / `0x801F85FC` /
`0x801F865C`: a base angle `rand % 1024` and, a quarter turn apart, a radius
`rand % 6 + 20` and a jitter `(rand % 4096) / 5`. Each record's halfwords
`+6` / `+8` are overwritten with the spoke's `trunc(sin * r / 4096)` /
`trunc(cos * r / 4096)` before the seat, and the seat stands at `-64` times
those, depth `0x800`, on a stack trio rather than the caller's point
(`0x801F7EFC..0x801F80B4`). `horn_summon_mid_cast` (arm 2, the stream wait)
holds twelve of each live, three calls' worth. Arms 1 and 3 seat three wisps
each with the Freed-shaped wait / spin / length / radius / roll pokes, arm 3
three point pairs more; arms 2, 5 and 6 one record each on the caller.

Against a retail Horn cast (PCSX-Redux, RAM written mid-arm), the engine's
live parts match record for record: in arm 4 the stager's loop record, its
three sparkle records twenty or fourteen each, arm 3's six pool parts and a
dozen wisps `0x801F8900`; in arm 9 the nine records arm 4 and arm 8 seated,
`0x801F8BEC` ten or eleven times. Arm 9's camera matches too (pitch `0`, yaw
`0`, TR y `0x158C`, TR z from `0x200` scaled, `+16` a vsync).

**Horn's ring of glows** is arm 6's loop (`0x801F7148..0x801F7330`):
sixteen passes of four calls, `0x801F8C44` / `0x801F8CA0` twice each, every
call on the arm's zeroed stack trios. Pass `k` reads the SCUS sine pair at
angle `0x100 k` (byte offset `k << 9`) and writes into the part each call
hands back `+0x3C = trunc(sin / 768)` and `+0x3E = trunc(cos / 1024)` for
the first call of each record, `/ 384` and `/ 512` for the second
(`mult 0x2AAAAAAB` with `sra 7` / `sra 6`; `addiu 0x3FF` / `0x1FF` under a
negative, `sra 10` / `sra 9`). The sixty-four camera-relative glows (`+0x52
= 0x580`, world `(0, 0, 0x100)`) then drift out on sixteen spokes at two
speeds through the motion block. A retail capture in arm 7 holds all
sixty-four, each record thirty-two times, with exactly those drifts
(`cast_module_camera::horn_ring_drift`). Seated once per call site, the
engine drew four glows stacked in the centre: the one green disc.

The drifts are small, and the motion block truncates per part tick
(`(v << 12) * delta >> 18`), so the glows only move when the parts tick on
the battle pass the way retail's do: one part tick a battle frame, the delta
`step * 8` (`World::summon_fx_pass_vsyncs`). Ticked every vsync at the
one-vsync delta, a drift under `8` never moves. Retail runs Horn's arms 4
to 10 at step `4`, so a glow there moves `trunc(v / 2)` every four vsyncs;
the engine's step-`2` frame moves it `trunc(v / 4)` every two, the same
rate for the even drifts and short of it for the odd ones. The mode-3 HSV
adds and the mode-4 scroll countdown take the pass's span on both part lists,
the summon scene's and the effect-script table scenes'
(`World::queue_battle_part_scrolls_over`).

Arm 9's close-up is filled by the creature itself: the crystal blades are
its mesh (CLUTs `0x7980..0x798B`, texture page `0x37` in the ordering
tables), not the fans. Which pose they stand in is a clip commit. Arm 8
stages clip `1` with the `+0x1DC` bump (`+0x1DA` and `+0x1DC` both `+1`,
`0x801F750C..0x801F7524`), so it cuts the idle at once; arm 9 then stores
`2` into `+0x1DA` bare on every pass (`sb v0,0x1da(s4)` at `0x801F7590`),
and a bare byte waits for the playing clip's natural end. Retail RAM
through arm 9 holds `+0x1D9 = 1`, `+0x1DA = 2`, `+0x1DC = 0`, rate `4`,
the cursor climbing `8` to `280`: the close-up is clip `1`'s wing spread,
and clip `2` takes over in arm `0xA`. The engine carries both
(`ModuleCamState::creature_restage`, PROT 0930 among the clip-gated modules
of `module_creature.rs`).

PROT 0930's arm `0xA` also slows the party: its pass drops every party seat to rate
`4` (`0x801F7AD8`) and stages the idle with the cut bit on one standing in another
clip (`0x801F7AE4..0x801F7B00`), so the party idles at half speed behind the closing
burst until the Done band's restore. Grade `disassembly` + `capture`.

Their draw state matches too, part for part, once each is paired by age (its
wait word): the `+0x9C..+0xCC` block, draw kind `+0x56`, render mode `+0x5A`
and the camera-relative word `+0x52 = 0x580` (op `0x15`). Arm 9's crowns
`0x801F8BEC` (mode `0x18`: shape 3, thirty-two columns, phase `4`) grow
their radii `+0xB4` / `+0xB6` twelve units apart from crown to crown on
both sides, and its fans `0x801F8B0C` / `0x801F8B68` (mode `0x10`: shape 2,
eight columns, radii `0x100` / `0x2000`) sit `0x2000` ahead of the eye on
both. Retail's ordering tables draw those fans as eight packets each running
off every edge of the screen, the crowns as rings of thin spokes over the
whole frame. Built from the same RAM words, the engine's meshes project onto
those packets corner for corner (within a pixel of the GTE's rounding): each
fan packet is a thin spike, one corner on the eye axis and one `0x2000` out,
and the crowns' and the `0x801F8964` ring's corners land where retail's do.
What dimmed them was the arm's armed wash (`FUN_8004695C(0x202020)` every
pass), composited over the finished frame instead of under it
([the armed wash](port-presentation.md)). Retail's fans also hold a
non-zero `+0x22` (the keyframe cursor, `0x1BC0`) that no renderer reads:
the node matrix is `FUN_80026988` of `+0x24..+0x28` alone, so the port's
node rotation takes the banks and nothing else
(`effect_ribbon::node_rotation`). Some parts with draw kind `0` carry
a non-zero block in retail and a zero one in the engine; nothing draws from
it, and it reads as words a previous actor left in the reused slot.

The stagers of PROT 0914..0917, 0919, 0921, 0928, 0929 and 0931..0933 run
the same way (`cast_module_ticks::creature_stager_spawns`, arm by arm off
each image's second dump). Most arms seat one record on the caller; the ones
with more shape are Gola Gola's arm 3 (thirty-two copies turned `0x80` apart
about the caller's heading), Barra's arms 0 / 2 (a record per call argument)
and arm 1 (four records in turn off the module word `0x801F9364`), Iota's
`rand()` spoke, Palma's arm 4 (forty-eight records scattered off `rand()`
over a far plane) and arm 5 (an eight-ray fan), and Mule's `rand()`
scatters (arms 0, 1, 4) and ray fan (arm 8). Mule's arm 3 seats nothing: it
is two additive screen fades over one rewritten template
(`0x801F8E30..0x801F8EAC`), black to white over `0x20` frames and then, after
a `0x20`-frame delay, white to black (`MULE_STAGER_FADES`), carried on the
same stager-fade seat as PROT 0912's arm 6.

The stagers of PROT 0918, 0924, 0925 and 0934 do more than seat on the
caller, and run off the same calls
(`cast_module_ticks::late_creature_stager_spawns`):

- **PROT 0918 (Kemaro)**: arm 0 seats `0x801F8C40` and keeps its handle in
  `0x801F92C4`; the module's arm 4 lifts that part `6 * scalar * step` a
  battle frame to `-0x800`, ahead of its countdown gate
  (`0x801F712C..0x801F718C`). Arm 1 seats one record, arm 2 sixteen copies
  rolled `k << 8`. The tick's own arm 13 seats the bite's ring and cross on the
  creature's display trio (`addiu s1,s3,0x3c` at `0x801F7CF0`), at the jaws, and
  arms 15 and 16 walk the spear a whole pass's step ahead of their gates, the
  leaving pass included (`0x801F7FF4..0x801F8004`).
- **PROT 0924 (Ultimate Rave)**: one record on the caller per arm.
- **PROT 0925 (Spikefish)**: arm 1 turns its caller's roll to
  `rand % 1025` plus a quarter turn off the table `0x801F8008` and seats on
  it. While the module sits in arm 7 with fewer than sixteen ring parts it
  also moves the caller onto a circle of radius `rand % 129 + 0x40` at
  `z = 0x200` and seats a ring part there, kept in the handle table
  `0x801F809C`; arm 7's pass halts every one of them. The arm writes into
  its caller, so the engine runs it inside the caller's op-`0x20` step and
  seats what it returns right after that part tick, as every part-called
  stager's seats are ([below](port-spawns.md#part-called-stager-arms)).
- **PROT 0934 (Ozma)**: arm 0 seats three records on the caller's `+0x3C`
  trio. Arms 1..3 scatter sparks `0x801F9E28` and bolts `0x801F9F2C` off
  `rand()`, each with a random wait `+0x54`; arms 1 and 2 grow their volley
  with the word `0x801FA410` the module zeroes in arms 0 and 10.

Their records leave the module's whole-set seat.

<a id="ozmas-close-up-is-drawn-whole"></a>

## Ozma's close-up is drawn whole

Arms 7 and 8 fly the camera along the
shell, and a retail frame there shows a straight-edged block of dark scales
over a pale lower shell, which reads like a row of quads cut out. Nothing is
cut. A retail ordering table of arm 7 (a RAM image, `ot-raster.py`) holds
the creature's `GT3` packets on CLUTs `0x7980..=0x7987` in buckets
`285..=572` with none past the GPU's size limit, and rasterised alone they
draw the whole shell, seams included: the block is the nearest plate,
painted last. The pale wash is the stager's sparks `0x801F9E28`, additive
`GT4` billboards on CLUT `0x76C0` about `110` pixels across, linked at their
own view depth (`+0x34 >> 4`, buckets `288..=368`) and so painted over every
shell packet behind them. The engine's shell and sparks match that table
part for part and count for count (`parts.csv` on both sides; the sparks'
level, rise and frame walk agree tick for tick). What differs between a
retail frame and an engine frame of these arms is where the volleys fall,
which is `rand()`.

Palma's arm 1 holds on the side-band token `ctx[+0x276]`
(`0x801F6D58..0x801F6D60`, [The side-band token](cast-voice.md#the-side-band-token)): its
four-slot read outlasts most of the sustain, and with the stage cleared at
once the arm-3 / 4 sweep ran a sustain early. Palma's arm 7 holds until the
creature plays clip `2`, which arm 6 stages bare (`sb v0,0x1da(s4)` at
`0x801F7828`): retail commits it at the end of clip `1`, so the creature seat
waits for its clip's boundary there as PROT 0907..0909 and 0913's do. Palma's
arm 3 stores the stage byte `3` once its word has climbed to `scalar << 7`
(`sb a1,0x278(v0)` at `0x801F6F1C`, `a1` the phase byte the switch loaded),
so the stage drops away under the starfield its scanline wash draws from arm
3 to arm `0x11`; the decoder reads that store with no value
(`cast_module_camera::palma_stage_byte` carries it). Arm `0xE` brings the
starfield back after the flash as its word drains, alpha `0x80 - word / scalar`
off the `scalar * 120` arm `0xD` leaves (`0x801F7ECC..0x801F7F28`), full on the
way out (`sb` at `0x801F7F58`): `8 + step` on the first pass and the frame step
more on each (a recording reads `0x44`, `0x48`, `0x4C` on three passes). The
byte is a quotient no decoded site carries
(`cast_module_camera::palma_arm_e_wash_alpha`). Barra's
arm `0xD` steps the countdown word by `p / 8` a pass as the creature arcs
(`0x801F7CB0..0x801F7CE0`), and arm `0xE` climbs on from that value to
`0x56`, a third of its length from zero; arm `0xE`'s pass puts the creature
into the defeat fade (`+0x21C = 2`, `+0x225 = 2`, `0x801F7FE4..`), so it is
gone when arm `0xF` frames the struck row.
Horn's arm 0 re-seats the party for the whole cast (`0x801F6B94..0x801F6C68`): each
seat below `ctx[+0]` keeps its pair and heading in module words, then stands at two
thirds of its formation point's `x` and half its `z` (the SCUS table `0x800775E0`, a row
of three 8-byte entries per party count, both quotients toward zero), facing `0`. Arm
`0xB`'s pass puts them back (`0x801F7D3C..0x801F7D88`) before its cut reads the caster,
so the closing shot frames the caster's own seat. A lone Vahn stands at `(200, -400)`
through arms 1..`0xB` (a recording's `body.csv`), and every record arm `0xA` seats on him
with him. Seated where the fight left him, arm `0xB`'s burst stood a hundred units off
retail's in the frame, and the `0x9C` film's arm `0xB` read `.893` on every seat; re-seated
it reads `.998` on `--retail-steps --rand-track` (`World::seat_party_for_horn`,
`ModuleCamState::caster_saved`). Grade `disassembly` + `capture`.
Horn's heal arm `0xA` cures as well as it heals: the loop over every seat below `ctx[+0]`
stores `+0x14C += max - hp`, then clears the status word (`sh zero,0x16e` at
`0x801F7ACC`) whatever it held, first reloading the seat's palette row and raising its
limb bytes `+0x220..+0x223` for a Stone or Rot bit (`andi 0x3C` at `0x801F7A50`).
Without it a Venomed or Stoned member would keep the ailment through the
summon; the port clears each seat's status list on the arm's pass
(`World::horn_cures_the_party`), and the summon walk compares it. Grade `disassembly`
+ differential.
Mushura's arms 0 and 1 show the latched victim the band's freeze hid
(`World::apply_mushura_writes`). Horn's seat visibility is carried
(`World::apply_horn_writes`): arm 1 shows
the party, arm 3 seats the creature hidden and arm 4 shows it white
(`+0x04 = 0x3FFFFFFF` under the idle tint state, which eases it back), arm
8 hides the party for the rise, and the heal arm `0xA` shows the party
again. Arm `0xA`'s pass does not hide the creature: it relights it for the
closing burst, `+0x04 = 0x3FFFFFFF`, `+0x0C = 0x1000` and `+0x21C = 0xFF`
at `+0x36 = 0x480`, `+0x38 = -0x200` (`0x801F77A8..0x801F77EC`). The
`0xFF` byte is the tint machine's hold state and leaves the white word
drawn; a retail capture in arm `0xB` holds that word on the creature seat,
and the white crystal silhouette fills arm `0xB`'s frames until its own
pass zeroes the word (`0x801F7D04..0x801F7D10`). Palma's monster-row visibility is carried for its opening
(`World::apply_palma_writes`): arm 1 shows every living monster of seats
3..6 on each of its passes, held or not (`+0x21C = 0`, `+0x04 = 0x20080200`,
`0x801F6CFC..0x801F6D48`, ahead of the side-band token gate), so
`palma_summon_mid_cast` frames the row standing while the stream fills, and
arm 4's pass hides it (`0x801F73BC..0x801F73FC`) as it seats the creature.
Arm `0x11`'s exit puts the creature into the defeat fade (`+0x21C = 2`,
`+0x225 = 2`, `0x801F7CA4..0x801F7CB0`) and seeds arm `0x12`'s `96 * scalar`,
whose exit zeroes the creature's word (`sw zero,0x4(s4)` at `0x801F7D70`): the
creature is gone by the time the meteors fall. Until the creature's pool sat in
retail's texture slot 2 the port drew it on a slot of zeroes and the missing
fade did not show.
The rest of the row's choreography is carried too, on seats 3..6. Arm 0
parks each living seat's ground trio and facing (`0x801FA0A8` /
`0x801FA0C8`) and pulls its ground pair to an eighth (`sra 3` into
`+0x34` / `+0x38`, `0x801F6C44..0x801F6CF0`). Arm `0xE`'s pass re-shows the
living row on the far plane (`+0x38 = -0x4000`, facing `0`) and marks a
dead seat by bumping a zero facing to `1` (`0x801F7F3C..0x801F7FD0`). Arm
`0xF` holds the living row on that plane every pass, hides every seat
once its word is under `0x1C1` (after the pre-hit), and on its pass lights
each unmarked seat with the colour word `0x3C0` under the soft-red tint
state `7`, standing it at `+0x38 = |+0x34| / 4 - 0x400`
(`0x801F82CC..0x801F8370`); arm `0x10` keeps that stand every pass and arm
`0x11`'s pass hides the living row. The hit arm `0x13`'s pass puts each
living seat's parked trio and facing back, turns it away from the creature
(`FUN_80019B28` plus `0x800`) and shows it lit `0x3C0`
(`0x801F892C..0x801F8B40`). Not carried: the render node's colour word
`+0x74 = 0x00F00000`, the `+0x1F6` cue cursor arm `0xF` stores, and the
node yaw `+0x26` arm `0xE` zeroes, which the anim tick's copy of `+0x46`
overwrites. Arm `0x10`'s node cursor store is carried: every pass pins each standing
monster at `+0x68 = 0x10` (`0x801F8474`). Arms `0xB` and `0xC` tip the creature
nose-up every pass, pitch `+0x44 += (scalar * step) >> 1` (`0x801F7C60`,
`0x801F7D0C`).
Gilium's arm-21 rings are its stager's arm 2, which seats `0x801FA414` on the caller
(`lhu a3,0x72(v1)` at `0x801F8C94`) from inside the caller's move-VM step: the emitter
`0x801FA3FC`, a seventeen-pass loop of the op-`0x20` call and a wait of `0x0B`. Arm 21's
pass seats the emitter, whose own seat run makes the first call, so retail's first ring is
seated ahead of that frame's part-list walk and takes its first `+0x100` level step on the
pass arm 21 opens (a `--retail-parts` recording holds it at `256` on arm 21's first
vsync). Run on the module's next tick, a battle frame late, Gilium's stager calls
stand every ring one step small and dim through the arm (`.789` on every film seat). The port
seats arm 2's ring on the caller's frame, reached by the walk where its caller has a
node behind it (`SummonScene::seat_walk`); arms 0 and 1, which write the module's context,
stay on the tick. Arm 21 of the `0x95` film reads `.996`. Grade `disassembly` + `capture`.

The stager's arm 1 spawns the grey the beam's flash leaves over arm 11 (kind `1`, a
`0x80`-frame ramp from `0x808080` to black, `0x801F8C4C..0x801F8C84`). The spawner
`FUN_80024E80` links a fade onto actor list `0` (`lw a1,-0x3cb4(v0)` at `0x80024E9C`), the
part that makes the call ticks on list `1` (`FUN_80021B04` links there, `0x80021B70`), and
the frame walks list `0` first (`0x800165A0..0x8001661C`). So the fade first steps, and
first draws, on the pass after the call, one frame step down its ramp: a retail ordering
table of that pass holds the additive quad at `0x7C` and the next at `0x78`. The port takes
arm 1's call on the module's next tick, which is that pass, and steps the fade as it seats
it. Seated unstepped it stood a pass behind retail's for the rest of the arm, a 5-bit step
too bright on every other frame; arm 11 of the `0x95` film reads `exact` `.999`. Grade
`disassembly` + `capture`.

Neither stager record stands before a part calls the stager. Arm 0's bowl `0x801F9450`
(`FUN_80021B04(caller+0x14, caller+0x24, 0x801F9450, 0x1000)`) and arm 2's ring are seated
by the stager alone, and its first arm-0 call comes from a part of arm 5. The port's pager
seats every record of a creature module that no arm names, and it did not know these two
as the stager's (`creature_stager_records`), so it stood the bowl's orange dome over the
sky from arm 1 until a halt took it, where a `--retail-parts` recording first holds the
bowl on arm 5. Arm 2 of the `0x95` film reads `1.000` for `.872` on both the plain and the
`--retail-steps --rand-track` seats. Grade `disassembly` + `capture`.

Juggernaut's last arm (28, `0x801F81D8`) zeroes the yaw ladder `ctx[+0x6DA]` on its way
out (`sh zero,0x2(t3)` at `0x801F82CC`), so the Done band's case 6 frames the caster from
`0`. Left at the body's value, the port's exit camera swung `222` yaw units a pass off
retail's (the `0x99` film's camera error `46.8` px to `0.1`). Grade `disassembly` +
`capture`.

PROT 0927 (Juggernaut) has the same shape: its stager's spawn arms seat from inside the
calling part's step, so the port seats them on the caller's frame too, while the fades,
the shake word and the row sweep the same calls make stay on the module's tick
(`World::run_juggernaut_stager_calls`). On the `0x99` film arm 12 reads `.989` against
`.889` and arm 27 `.947` against `.836` on `--retail-steps --rand-track`, the cues alike.
Grade `capture` (the seat path is the one the disassembly gives the other stagers).

Gilium's creature flight is carried (`World::apply_gilium_writes`): arm 3's
pass seats the creature at `(0, -0x100, -0x800)`, each held pass of arm 4
flies it `24` a frame delta along `+0x38` and `2` down `+0x36`
(`0x801F6E30..0x801F6E58`), the draining pass included, so it lands at
height `0`; and arm 4's pass stands it at `+0x38 = 0x400` (`0x801F718C`),
the point a retail cast holds from arm 5 on. Arm 3 also zeroes the
creature's colour word (`sw zero,0x4(s6)` at `0x801F6DD8`), which the tint
pass's decay arm eases back up to neutral, and its render node's scale
`+0x72` (`0x801F6DDC`), which arm 4 grows `32 * delta` a draining pass and
stands at `0x1000` on its exit (`0x801F71A4`): the creature fades and swells
in through the portal. The battle draw `FUN_80048A08` scales a body's matrix
by that word (`0x80048ABC..0x80048AF8`), and both hosts carry it
(`BattleActor::render_scale`). Arm 3's stores run on the pass that seats the
creature, after the installer, so the engine makes them in the seat arm
(`module_seat_arm`). Arm 4's creature-anchored spawns
(`0x801F7118..0x801F7168`) seat on the landed height `0`, and arm `0xB`'s
pass hides the creature for the rest of the cast (`0x801F7D38..0x801F7D40`).
The stager's arm 0 seats the fire bowl `0x801F9450` on its caller, the ring
rising from radius `0x800` at the floor to `0x1000` at height `-0x400` that
fills the frame from arm 5 on, and its arm 2 seats `0x801FA414` at the
caller's scale (`cast_module_ticks::gilium_stager_spawns`). Its arm 1 halts
arm 8's last three parts (slots 12..14, `0x801FA4A8..0x801FA4B0`) and spawns
an additive grey `(0x80, 0x80, 0x80)` fading to black over `0x80` frames
(`0x801F8C08..0x801F8C84`, `cast_module_ticks::GILIUM_STAGER_FADE`): the
grey the beam's flash leaves over arm 11, which a retail RAM read in that
arm holds as the one live fade beside arm 10's two still-delayed ones. Arm 0 parks the
bowl's handle in slot 22 of the module's handle table `0x801FA478`
(`0x801FA4D0`), which arm `0xB`'s halt loop walks with the tick body's own
parked parts ([presentation calls](port-presentation.md)), so the bowl goes
with the ring and the arm-8 and arm-`0xA` parts and the frame returns to the
stage. Its stage
byte is carried by hand (`cast_module_camera::gilium_stage_byte`): `0` in
arm 0, `2` on the passes of arms 3, 4 and `0x11`, and the stager's arm 0
(`FUN_801F8B90`) stores `3` on the op-`0x20` call of the part that reaches
it, which a retail cast makes partway through arm 5. Run off the module's
phase instead, the stager's `3` dropped the stage from the cast's first
tick. Mule's monster-row visibility is carried too
(`World::apply_mule_writes`): arm 1 shows every living monster on each of
its passes, held or not (`0x801F6D04`, ahead of the stream-token gate),
arm 0 re-seats the row on the alternate-family seat at half `x` and half
`z` less `0x226`, facing `0x800`, and the last arm puts it back
(`World::mule_row_seat`); arm 16 lifts each monster its wave front has
passed to `+0x36 = -0x100` and rolls it `16 * step * scalar` a pass about
its forward axis (`+0x48`, which both hosts draw as `BattleActor::render_roll`),
and strikes each idle one it has passed on every pass (the walk covers every monster seat, so a fallen one, like any seat the wave skips, has its staged clip `+0x1DA` cleared): a third of the
summon roll (`rand() % 16 + 16` when that is zero) plus `rand() % (hit / 8 +
1)`, clamped to `HP - 1`, its popup up and its reaction staged, with the
readout flag `0x8007B64C` cleared so the combo cluster stays shut
(`World::mule_wave_hit`, `0x801F7DD8..0x801F80A8`). The wave stages each
struck monster's `+0x1EF` (else `+0x1F0`) with no `+0x1F2` test, so the row
flinches rather than falls; with the knockdown clip the port staged before,
the monster's root motion carried it twice as far as retail's. Arm 5's pass
hides the row, arm 11's shows it again turned to the party at half its
render scale and half its rate (node `+0x72 >>= 1`, `+0x21D >>= 1`,
`0x801F75BC..0x801F75E0`), arm 16's pass hides it and doubles the scale back
(`0x801F842C..0x801F8460`; arm 17 opens at `0x801F8488`), and the hit arm 18
shows the monsters it strikes and doubles their rate back
(`0x801F888C..0x801F8898`). The creature takes three stores: arm 11's pass lifts
it to `+0x36 = -0x100`, arm 14's lights it white and holds the word
(`+0x04 = 0x3FFFFFFF`, `+0x21C = 0xFF`, `0x801F7AB0..0x801F7AF0`), and arm
16's hides it (`0x801F83C4..0x801F83D0`). Mule's arms 1..4 also push the
anchor `0x80089120` under arm 0's landed cut, which the view builder reads
every frame, so the director re-arms that cut on the moved anchor each
pass; without it the row filled the screen where retail frames it small in
the distance. Mule's arm 1 waits on the side-band applier stage
`ctx[+0x276]` and arm 2 on the band timer; the stage stays up for the
engine's stand-in for the applier's reads
([The side-band token](cast-voice.md#the-side-band-token)), so the two arms split their
sum as retail's do. Mule's part kills are carried by their parked handles
(`cast_module_camera::mule_arm_kills`): arm 12 halts arm 3's bubble volley,
arm 14 arm 12's three creature-borne parts, arm 16 arm 15's far parts and
arm 14's glows, arm 19 arm 17's spray, and arm 16 zeroes the loop counters
of arm 14's two CLUT-cell cyclers so each runs out its loop and halts
(`0x801F82A8..0x801F82C0`). Arm 16's exit frames a lone target on its own
`+0x34` / `+0x38`, unnegated, at ten times its body radius (at most
`0x1800`). Mule's per-pass tail (`0x801F8B08..0x801F8BF8`) points the
scanline backdrop's sample origin at the live camera once arm 9's pass has
set the word `0x801F9A84`: `ctx[+0x285] = -((yaw & 0xFFF) / 8 + TR x / 24)`
and `ctx[+0x286] = pitch / 16 - (TR y - 0x400) / 48`, clamped to
`0..=0x20`, so the underwater backdrop pans as the shots turn
(`cast_module_camera::mule_backdrop_origin`; four retail RAM reads in arms
15 and 16 hold exactly those values). Palma's tick epilogue
(`0x801F8C78..0x801F8E30`, every pass) does the same off three words of its
own: a turn `0x801FA0D4` stepping `p / 4` a pass, and `u` `0x801FA0D8` and
`v` `0x801FA0DC`, which arm 0 zeroes and arms 3..6, `0x10` and `0x11` slide
by their own shares of `p`. It stores `(u & 0xFF) + sin(yaw) / 16 +
sin(turn) / 64` into `ctx[+0x285]`, `(v & 0xFF) + sin(pitch) / 16 +
cos(turn) / 64 - TR y / 64` into `ctx[+0x286]`, unclamped, and turns the part
in its handle `0x801FA0E0` by a roll `+0x28` built off the same angles
(`cast_module_camera::PalmaSky`): arm 2's planet `0x801F9208` until arm 10, then
the star disc `0x801F9C64` the stager's arm 4 seats behind the meteors
(`0x801F8F74`) until arm `0x11`. A `--retail-parts` recording holds the disc's
`+0x28` at `3499`, `2097` and `870` in arms 15 to 17. The epilogue reads the camera after the
pass's whole `k * delta` of moves, so the port stores the origin again once
`World::module_pass` has run the pass's last tick; six RAM reads of a Meteor
Cluster recording hold the stored bytes exactly, and the two per-line arrays
`ctx[+0x32E]` / `+0x4EE` read zero in each. Arm 3 stores the amplitude
`ctx[+0x27B]` from `t0`, the `2` the dispatch tree loads in a branch delay slot
on the way into the low arms (`li t0,0x2` at `0x801F6A9C`). Mule's arm 14 seats its last four parts on
the creature's display trio `+0x3C` (`SpawnAnchor::CreatureBody`), and arms
15 and 16 copy that trio over two of them on every pass
(`MULE_CREATURE_RIDERS`), so the two camera-facing domes ride with the
creature: seated on its floor point instead, they sat low in the frame and
the backdrop read dark under them. Mule's creature swims in on clip `1`:
arm 5 calls the seat installer `FUN_801F19EC` and then bumps `+0x1DA` and
`+0x1DC` on the same pass, the cuts of arms 6 and 7 set its cursor to `0x78`
and `0x20` (`sh` into the node's `+0x68`), and arm 9's bare `+0x1DA`
decrement leaves clip `0` to the swim-in's natural end, deep in arm 11. The
host seats the creature after the tick that asks for it, so the director's
creature writes wait for the seat rather than land on the installer's resets
(`World::apply_seru_seat_writes`), and the seat applies them on the pass that asked
([the seat pass](port.md#the-seat-pass-ticks-the-new-node)). Arm 15's `0x801F9398` is a VRAM-rect
scroller (op `0x1E`, rect `(0x2C0, 0, 0x3F, 0xFF)`, one halfword a step):
it rolls page `0x2B`, the swirl texture the caustic nodes sample. Through arm 15
the replay's rect matches retail VRAM reads exactly. In arm 16, where retail's
frames overrun their step most, it stands `9` and then `12` halfwords off,
which is most of that arm's low score. Arm 4's exit seats the bubble emitter `0x801F9194`, which
calls stager arm 1 from its seat run and from each walk step after: two volleys of twenty-four
on its first frame, one a frame for the next two. Each bubble is a kind-`4` sprite stepping one
of eight texture frames a pass (`+0xA8` by `0x20`), and all forty-eight of the first frame stand
one step along at its end ([a part seated during the walk](../move-vm.md#a-part-seated-during-the-walk)).
With the second volley a frame behind, arms 5 and 6 read `.825` and `.923` on every seat; walked
with the first they read `1.000` and `.998`. Grade `capture`. Otherwise not carried by any of them:
the writes to the other seats (the monster row's hiding, orbits and
restore, Mushura's walk and steering, Barra's seat swaps and arcs), the
other modules' stage words `ctx[+0x27A..+0x286]` beyond what the
presentation hook decodes, the camera block `0x80083FF8`, and pad rumble. Jedo's kill is the host's
(`World::apply_summon_body_writes`): on a fight that is not scripted arm 29
makes no damage call and arm 30 breaks every living monster up and kills it.

## Dead seats fade

The row polls wait on every dead monster's colour word
`+0x04` draining in the defeat fade. Two ways a dead body stood lit outside
it are closed in the tint pass: the fade gate compares the committed clip
against the cached knockdown entry `+0x1F1` itself (a knockdown committed on
the action channel, as a seat seeded dead from retail RAM carries it), and a
dead, idle, lit monster the death arm never reached - a hit on a seat a
module had frozen - enters the fade. That stand-in waits eight passes: a
kill's HP lands passes before the knockdown commits (four on Gimard's), and
a body put into the fade there drains to black first. A seat whose colour
word reads zero does not tick (`0x800474D4..0x800474E0`), so the knockdown
held on its frame `31` of `36`, never reached its natural end, and the
death arm with its defeat cue `0x0D` (`0x8004B27C`) never ran: the
Gobu Gobu films of Gimard, Iota, Barra, Slippery and Gizam lost the cue
retail plays in the cast's last arm, and Gimard's arm 12 read `.618`
against `.943` with the knockdown played out.

## The band lets go of a stalled module

A module still busy
`SUMMON_LINGER_STALL_FRAMES` ticks after its outcome is held on a poll the
engine cannot answer - a dead seat whose defeat fade never runs, so its
colour word `+0x04` never drains to the zero the row polls wait for - and the
summon stager's Linger phase ends the band anyway. The bound is twice the
longest post-hit tail a ported module runs (Palma's settle arm `0xC8`).
