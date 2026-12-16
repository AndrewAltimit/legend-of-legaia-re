# Module notes: enemy cell stagers and late monster casts

Part of [cast modules](../cast-module.md): the enemy cells' stagers, Cross Beam, Scythe Wind, Chaos Flare, Fatal Decision, Terror Scream, Death Game and Evil Seru Magic.

## The stagers of the enemy cells

A part's op `0x20` reaches a module's stager. A charge record whose whole program is
that call draws nothing itself: PROT 0942's Power Up glow and PROT 0941's column come
from `FUN_801F8118` and `FUN_801F7DB0`, not from the record the arm seats. The table at
`0x801F6734` names one stager per image; `enemy_cast_stager_spawns` carries PROT 0935,
0941, 0942, 0951 and 0964, `blazing_slash_stager_spawns` carries PROT 0958's
([Blazing Slash](camera-capture-band-arms.md#prot-0958-blazing-slash)), and `rolling_flare_stager_spawns` /
`genocidal_cannon_stager_spawns` carry PROT 0950's and 0963's;
`World::runs_part_stager_calls` names every image whose calls run. A cell's calls run
only under a body directed arm by arm; under a body the pager seats whole they are
dropped, since the whole set already holds what they would seat.

**PROT 0950's stager** `FUN_801F8208` has one arm: arm 0 seats `0x801F8610` on its
caller at the caller's own scale `+0x72` (`lh a3,0x72(v0)` at `0x801F8224`), and
every other arm returns. Under Shadow Break (`0xAB`, directed per arm) its parts call
it over and over (the engine's film seats a stream of them while the record
`0x801F85EC` lives), where a whole-set seat at arm 0 stands one; `deroa_jette_shadow_break` reads
`.971` against `.937` on the whole-set seat plain and `.984` against `.952` on `--retail-steps --rand-track` (arm 1
`.961` against `.737`). Rolling Flare's body (`0x5A`, `0x801F79F8`) seats none of the cell's
records: it calls neither `FUN_80021B04` nor `FUN_80050ED4`, so no part reaches the stager, and a
`--retail-parts` recording of `battle_rugi_gola_gola_v2_rolling_flare_mid_cast` holds no live part
until the hit's burn at vsync `232`. Paged whole, the ten records (`0x801F8240..0x801F8654`) drew a
red floor ring and a fire pillar from arm 1; the port seats none for it, as for Melt Spray
(`capture_director_seats_all`), and the film reads `.980` against `.975` plain and on its own
steps against `.974`. Grade `disassembly` and `capture`.

**PROT 0963's stager** `FUN_801F81A0` (Genocidal Cannon) has four arms, each seat
through `FUN_80050ED4` on the caller's `+0x24` angles at its scale `+0x72`. Arm 0
seats `0x801F8678` on the caller's `+0x3C` trio. Arms 1 and 3 aim off battle slot 3
(`lw v0,0xC(v1)` off `0x801C9370`): its `+0x34` trio with `y = -0x300`, pushed `0xC0`
along its facing `+0x46` (`x += trunc(sin f * 0xC0 / 4096)`, `z += trunc(cos f *
0xC0 / 4096)`, `0x801F8214..0x801F82E0`); arm 1 seats `0x801F8940` and then
`0x801F8984` there, arm 3 `0x801F8984` alone. Arm 2 writes the fade template
`0x801C9070` (additive `(0xFF, 0xF0, 0xC0)` to black over `0x18` frames) and spawns
it with `FUN_80024E80(.., 1)`. The body is directed arm by arm
(`cast_module_camera::genocidal_cannon_camera`), so its parts' calls run. The stager
differential covers both images. Grade `disassembly`.

**PROT 0963's body** `0x801F6A20` opens on a one-frame cut `0x4E20` out on the caster,
turned on the party row's centroid (`FUN_801DCEAC(8)`), and pulls in at `256` units of TR z a
frame step through arms 1 and 2 with the party hidden. Arms 3 to `0x0B` cut close on the caster
and seat its runs of records (three on arm 3, the same six on arms 7, 9 and `0x0B`), the caster's
rate swinging between `3` and `4`; arm `0x0C` hides the caster, shows the party and cuts on the
origin; arm `0x0E` seats twelve records at the origin beside the party sweep; arm `0x0F` pulls
back to TR z `0x3C00`; arm `0x10` shows the caster and hides the party again, and arm `0x11` shows
them at rate `8`. Every gate drains the bare frame step. Arms 2 and 6 also rewrite the
bounds `+0x85` / `+0x86` of clip 8's action entry (`record[+0x6C]`): `0x0C..0x11` for the
charge, `0x15..0x17` once the cannon is up; the window test reads the committed entry every
tick, so the playing clip loops on the new frames at once. The colour wash (scanline mode `1`,
`ctx[+0x27A..+0x286]`), the armed wash `FUN_8004695C(0x202020)`, the fades and arm `0x0C`'s kill
of arm 0's parked part come from the presentation decode; the words behind `0x800845C8` are
rumble.

The wash's starfield is the side-band page the turn streamed. The stream's base is
`3 * record[+0x1C]`, and Songi's third form uses that byte as its cannon latch: the AI arm
stores `0x17` (`0x801EBB84..0x801EBC34`), so a cannon turn streams group `0x17`, `readef.DAT` slot `0x45`,
the starfield, where the record's own group `0x16` holds another page; the body's arm `0x11`
stores `0x16` back (`0x801F80F8`). The engine streams the latch (`monster_ai_state.b3_armed`).

The page scrolls under the wash, and the body's pool flushes do not stop it. Arm 0 seats its
two records through `FUN_80021B04` itself (`jal` at `0x801F6B48` and `0x801F6B60`), not through
the pool wrapper `FUN_80050ED4`, so neither is in the table `0x801C90F0` that the flush
`FUN_80050E74` walks. The first, `0x801F8490`, is a render-mode-`4` scroller with period `0`
and a row a vsync over `(512, 0, 128, 256)`. Arms 2, 3 and 7 take the frame step off the
wash's `v` base (twice on 2 and 7, `0x801F6D14`, `0x801F6F60`, `0x801F7224`), so the stars
fall on arm 2, stand still through arm 3, and from arm 6 on, where nothing moves the base,
rise by the step a pass. A retail RAM image of arm 6 holds the scroller live and off the
table. The port's flush spares both records (`GENOCIDAL_CANNON_FLUSH_SPARES`); halted at the
first flush, the page stood still from arm 6 and every later frame's stars were retail's a
growing number of rows off. Grade `disassembly` + `capture`.

Film from `noaru_songi_pre_genocidal_cannon`, per arm, with the records seated
per arm, the latched stream and the loop bounds against the director alone: arm 3 `.995` against `.184`, arm 6 `.975` against `.484`,
arm `0x0F` `.994` against `.201`, arm `0x10` `.996` against `.284`, arm 2 `1.000` against `.392`; mean `.975`
(the mid-cast `--physical` film `.974`), sound `1.000`. Grade `disassembly` (the arms), `capture` (the film).

The white over arms 8, `0x0A` and `0x0C` is the stager's arm 2 fade, spawned by a pulse record's
op `0x20` inside the part tick. Retail's part walker runs after the pass has ticked its fade
actors, so the fade first steps, and first draws, a pass after the call: retail's first white
frame is already one step down the ramp, where a fade stepped on the call's pass draws the template's own colour a
pass earlier. A stager fade joins the fades on the next pass
(`ScreenFxState::module_fades_next_pass`): the mid-cast film reads `.981` against `.974` on the call's pass, arms 8,
`0x0A` and `0x0C` `.998` / `.994` / `.998` against `.926` / `.924` / `.962`. Grade `capture`.

Arms 8 and `0x0A` also set the caster's anim node back: `lw v1,0x22c(s3)` then `sh 0x110,
0x68(v1)` (`0x801F73EC..0x801F73FC`, `0x801F75F4..0x801F7604`), frame `0x11` of the charge clip,
from which it plays back up into the `0x15..0x17` loop. Without the store the engine's Songi
stands in the loop through arms 9 and `0x0B` while retail's rises out of its crouch; with it the
mid-cast film reads `.987` against `.981`, arm 9 `.997` against `.852` and arm `0x0B` `.998` against `.813`;
with both, the pre-cast film reads `.987` against `.975`. Grade `disassembly` (the store),
`capture` (the film).

Arm 6 arms the wash `0x202020` every pass (`0x801F6FA8..0x801F6FB0`), so its frames
build on the page two frames back, and the white the arms before it raised decays off
those pages. The arm's passes run under the cast's streaming clip at span `5`, a vsync
past the step, and a page read a fixed eight vsyncs back is one
frame newer than retail's, so the white brightens and falls a frame ahead. Read two
spans back ([renderer-port](../renderer-port/overlay.md#a-casts-frames-build-on-earlier-ones)), the mid-cast
film's arm 6 reads `.993` against `.975` eight vsyncs back and arm 3 `.998` against `.995`, mean `.990` against `.987`.
Grade `disassembly` (the arm), `capture` (the film).

## PROT 0948 (Cross Beam)

The image's other routine, `0x801F726C`, is the beam's packet builder, called
only from arm 3 of the body (`0x801F6EF4`) ahead of the arm's gate, so it
draws on every tick the arm holds. It writes no actor or context state. It
advances its own counter (`0x801F8858`, zeroed by arm 2) by `step * 2` and
builds every packet from that counter and the sine table: two `POLY_G4` beams
swept up from the bottom corners along
`(sin[16 i] / 12, 0xE0 - sin[12 i] / 32)`, each a red-to-yellow head and a
trail of core, glow and flare quads that dims by `2` per segment, the right
beam the left's mirror run `0x20` steps behind, all under ABR 1.
`World::cross_beam_draw` carries the counter and `legaia_render_kernels::cast_beam`
builds the packets for both hosts.

The stager `FUN_801F8504` has one arm: arm `0` spawns a subtractive screen fade, `0x15`
frames from `(0, 0x20, 0x20)` to black, with id `0x80` (`0x801F8510..0x801F8550`; any
other arm returns at `0x801F8508`). Record `0x801F867C` calls it after its opening
`WAIT 0x3F`: the red cast the beams flare under. The port makes the call
(`CROSS_BEAM_STAGER_FADE`), and the three Cross Beam films' charge arm reads
`.993` / `.994` / `.995` against `.980` / `.976` / `.974` without it. Grade `disassembly` + `capture`.

The fade's id is its ordering-table entry: at `0x80` it links among the bodies, so it washes what stands behind it and leaves the beams in front white. The port sorts a battle fade with such an id into the scene (`screen_layers::scene_fade_prim`).

## PROT 0951 (Scythe Wind)

`cast_module_camera::scythe_wind_camera` carries arms 2 to 5 of the `0x5B` body
(`0x801F77E8`); arms 0 and 1 are the walk into reach. Arm 2 slows both seats to
rate `1`, and arms 3 and 4 put each back as they pass. Arms 3 to 5 re-aim a
twelve-frame shot on every pass, so the framing trails a countdown-driven endpoint
rather than cutting. Below `scalar << 6`, arm 4 seats four scattered records a
pass, each on five `rand()` draws of the world stream. Arm 0's `MoveImage` copies
the CLUT at `(0xD0, 0x1DC)` onto `(0xE0, 0x1DC)`; the wind draws through the copy.
Each of arms 3 to 5 calls the builder `FUN_801D829C` ahead of its hold (`0x801F7CD4`,
`0x801F7E08`, `0x801F80B0`), so the tween table the RAM holds is the current pass's,
built off that pass's gap; Bloody Horns' arms 3 to 6 do the same (`0x801F7624`,
`0x801F7798`, `0x801F78EC`, `0x801F7A7C`). Both bodies build their arm-2 shot once
(`cast_module_camera::capture_shot_rearms_every_pass`).

**The arms pin both seats.** Arm 0 saves the victim's `+0x34..+0x3B` at `0x801F89D4`
(`0x801F78E8..0x801F790C`) and arm 2 the caster's at `0x801F89DC`
(`0x801F7AEC..0x801F7B10`). Arms 0 to 2 write the victim's back every pass, arms 3 and 4
both (`0x801F7BF4..0x801F7C44`, `0x801F7D2C..0x801F7D78`), ahead of the shot, the wind's
record (`FUN_80021B04` on `victim + 0x34`, `0x801F7CEC`) and the knock-back bearing.
Arm 5 writes neither, so the knock-back carries the victim off. Unpinned, the victim the
walk-in nudged stands `(-1, -819)` beside retail's `(0, -812)`, and the wind's rings with
it. Pinned, the `dohaty_nova_v2_pre_scythe_wind` film reads `.856` against `.854` unpinned (arm 3 `.894`
against `.885`) and `tunnelb_nova_pre_scythe_wind` `.906` against `.891` (arm 4 `.890` against `.875`,
`0x51` `.884` against `.857`). Grade `disassembly` + `capture`.

## PROT 0951 (Chaos Flare)

<a id="prot-0951-chaos-flare"></a>

`cast_module_camera::chaos_flare_camera` carries the `0x36` body (`0x801F6A20`, twelve
arms through the table at `0x801F69D8`); arms 0 and 1 are the walk into reach. Arm 2
turns the caster on the victim, steps it back an eighth of its heading's sine and cosine,
cuts on it (pitch `0x70`, TR `(0, 0x800, 0x800)`), stages the charge clip `8` with the
bump at rate `2`, seats the charge's seven records through `FUN_80050ED4`
(`0x801F83FC` .. `0x801F8978`) and hides every party seat but the victim. Arm 6 flushes
the pool and seats the flare's seven (`0x801F8644` .. `0x801F895C`), takes the backdrop
off and stores stage byte `3`; arm 8 cuts on the victim for the strike; arm 10 flushes
again and clears the stage byte; arm 11 shows every seat with HP at rate `8`. Arms 3, 5,
8, 9 and 11 drift the camera every pass, held or not. The records' op `0x20` calls run
the module's stager (`FUN_801F81DC`).

Without the director the pager seated all of the image's records at once and the camera
held `0x6F`'s pose: a `--physical` film of `battle_noaru_songi_chaos_flare_mid_cast`
read `.233` frame by frame, `.703` with it. Its charge clip `8` goes in on arm 2's pass
(`capture_caster_stage_arms`), not ahead of the module. Not carried: the light words behind
`0x800845C8`. Grade `disassembly` + `capture`.

**Arms 2 and 6 move the charge clip's loop.** Each writes the bounds `+0x85` / `+0x86` of
the action entry at `record[+0x6C]` (the record `0x801C9348` names, the caster's): `0x0C` /
`0x11` on arm 2 (`0x801F6E94..0x801F6EC0`) and `0x15` / `0x17` on arm 6
(`0x801F7214..0x801F7238`), the stores Genocidal Cannon's arms 2 and 6 make on the same clip
`8`. The entry's count `+0x84` is `0xFF`, so through arms 3 to 5 Songi holds the crouch of
frames `12..17` and from arm 6 the rear of `21..23`: a `body.csv` of the recording reads the
cursor cycling `200..268` and then `338..366`, where a restaged clip `8` runs through to its
end and stands on idle from arm 6. The director's arm-2 seat write stages `8` with the bump
itself, so the stage row's arm-2 restage (`stage_caster_on_arm_pass`) finds the clip already
committed and would release its fresh park; a stage row leaves a clip the pass has already
committed alone. On `--retail-steps --rand-track` the film reads `.984` against `.838` restaged (arm 5
`.995` against `.598`, arm 6 `.995` against `.644`, arm 8 `.996` against `.640`), cues `1.000`. Grade
`disassembly` + `capture`.

The strike's knockdown plays at rate `2` (arm 8's exit, `sb v1,0x21d(s1)` at
`0x801F7498`), and arms 9 and 10 hold it there: on every pass, ahead of the gate, each
stores `2` into the victim's `+0x21D` while its playing clip `+0x1D9` is still its
knockdown `+0x1F1`, else `0`, which stops the clip it went on to where it stands
(`0x801F7520..0x801F753C`, `0x801F75C0..0x801F75DC`); arm 10's passing pass ends on `2`
(`0x801F76DC`). Without the hold the knockdown ran at the reaction's own rate, twice as
fast, and its two `0x17` steps on `battle_noaru_songi_chaos_flare_mid_cast` landed `48` and
`68` ticks ahead of retail's (cue score `.750`); with it every cue matches on the plain
run and on `--retail-steps --rand-track` (`1.000`), the film reads `.818` against `.800`,
and the band's exit `0x71` `.963` against `.458`. Grade `disassembly` + `capture`.

## PROT 0954 (Fatal Decision)

<a id="prot-0954-fatal-decision-is-ported-whole"></a>

A roulette. Its body (`0x801F6A58`, thirteen arms and a terminal `0xFF`) runs
the whole cast: camera, records, wheel and outcome. Port:
`cast_fatal_decision` (the arms) and `world::battle::fatal_decision` (the
battle side), dispatched ahead of every other body; nothing of it reaches the
fold.

- **The wheel.** Arm 4 fills eight slots at `0x801F9020` from the caster's
  formation id (`rand() % 8` for `0x77`, `% 12` for `0x78`, `% 16` for
  `0x79`), blanks a Stone slot when the victim already carries a Rot bit
  (`& 0x38`), and blanks slot `rand() % 8` when no slot came out blank. A
  monster victim trades the four party-only outcomes for monster ones (Stone
  to Death, Rot to Halve HP, Steal to Halve ATK, Gold to Halve DEF). Each
  slot spawns its outcome's icon record (`0x801F86DC + id * 0x4C`) at render
  scale `0x20`; the sprite is authored `0x1000` wide.
- **The spin.** Arm 5 spirals the icons out to the ring
  (`sin * r / 6 >> 10`, `r` growing a frame-delta a frame) while the angle
  `0x801F9010` falls `32` a delta. Arm 6 holds the ring (radius `85`)
  spinning.
- **Who stops it.** Arm 6 holds while the countdown is positive and the
  packed pad edge misses the confirm mask `_DAT_800846D0`. The countdown is
  `scalar * 1200` for a party victim, with "Press the (button) to decide your
  fate!" in the message bar, and `scalar << 6` for a monster victim. The edge
  is `_DAT_8007B874 | _DAT_8007B938` (`0x801F76C4..0x801F76E0`), so a confirm
  held across the pad pump's 32-vsync window stops the wheel as a press does.
  The port reads the engine's confirm (Cross), pressed or held through the
  window.
- **The landing.** Arm 7 decelerates over `scalar << 9` drained `2 * scalar`
  a frame, snaps the angle back to the slot boundary it crosses, flashes white
  (`FUN_80024E80`, a `0x20`-frame ramp, which the actor walk steps on its
  spawn pass as it does the action SM's fades; see
  [the fade spawn](../battle-action.md)), retires the backdrop, spawns the
  three landing records and raises cue `0x14A` (`0x14B` on the full heal). The
  slot at angle `0x800` is the outcome. Arm 9 opens the ring out, grows that
  icon (`+0x72` and `+0x16` up a delta a frame) and puts its name
  (`0x801F8D50 + id * 0x28`) in the move-name label.
- **The outcome.** Arm 10 retires the icons and applies one of sixteen
  effects through the jump table `0x801F6A18`: nothing; HP and max HP halved;
  HP to zero; MP and max MP halved; MP and max MP to zero; Venom, Toxic, all
  three Rot limbs, Curse; Numb or Stone, each also cancelling a queued item
  action and handing the item back; the ATK pair or both defence pairs halved
  with a floor of `1`; a full heal that clears every status bit; one bag item
  destroyed (the PROT 0941 draw over the whole 256-slot bag, written into the
  thief's cell and cleared in the same arm, so a slain caster hands nothing
  back); a tenth of the gold. The HP and MP arms do nothing to a petrified
  victim. Nothing, Numb, Stone and the full heal skip arm 11 (the victim's
  reaction clip), as do the HP / MP arms on a petrified victim and a steal
  that finds nothing.

- **The tick.** The epilogue every arm leaves through (`0x801F8530..0x801F859C`)
  takes the angle's remainder over `0x200` and calls
  `FUN_8004FE5C(0xFD, ctx[+0x13])` when it rose since the last pass, so the wheel
  clicks once a slot, about every sixteen vsyncs while it spins. The router's ring
  id is `0x299`.
- **The reaction is staged, then framed.** Arm 11 stores the reaction entry in
  `+0x1DA` and the commit bit `+0x1DC = 1` (`0x801F83E8..0x801F83F0`), turns the
  victim, and frames through case 8 (`jal 0x801D5854` at `0x801F8438`); the
  victim's own anim tick commits the clip after the pass (`0x8004BDE0`). Case 8's
  live-target arm therefore reads the clip the victim still plays: a `--watch`
  recording of `jou_nightmare_forced_fatal_decision` holds `+0x1D9 = 0` through
  arm 11's pass, so the arm takes the idle height (`height[char] - 0x140`, TR y
  `640`) rather than `-4 * +0x3E` over the flinch. The port stages the entry
  (`World::stage_battle_reaction_entry`, bits `1`).
- **The settle.** Arm 12 reads the victim's clip off the reaction channel, and a
  party seat at zero HP settles on its Defeat pose, the engine's clip `8`.
- **Once a pass.** Retail enters the body once a battle frame and every drain, spin,
  spread and snap scales by the frame step (`lbu 0x7f(0x1F800314)`), so the host runs
  it on the tick that opens a pass at that pass's step and holds on the rest
  (`World::run_fatal_decision`). Arm 7's slowdown spins by `step * word / 128` on the
  pass's drained word; run a vsync at a time it spun on each tick's, and above step 1
  the wheel could stop on another slot.
- **The spin's frames.** Arm 6 drains its countdown `scalar * step` a pass
  (`0x801F75EC..0x801F7630`), so how long the wheel spins, and where it stops, is
  the arm's frame steps. On `kor_shade_pre_fatal_decision`'s recording the arm's
  first `57` frames cost `549`..`596` hblanks and the rest about `183`, so the
  ring reads `3` for `72` frames and `1` after, `1202` vsyncs in all. The port's
  capture table names the cheap `1` for the arm, and on that step the dear frames run three
  vsyncs long, a third of a drain each: the spin holds `78` vsyncs
  longer. The arm's two cost classes are capture tail rows
  (`CAPTURE_ARM_COST_TAILS`): `219` vsyncs at `3` and `983` at `1`. Which slot
  the wheel lands on is also the slots arm 4 fills off `rand()`, so the arms
  before it count too: arms 1 and 4 open over the step-`3` edge and run just
  under it, and on the table's `3` arm 1 took two more passes than retail's and
  the fill dealt another wheel (Halve HP, where retail's lands an outcome with
  no reaction). With their rows the film lands retail's outcome on the port's
  own steps.

- **The message bar.** The body calls the element spawner on the bar four
  times with mode `0` and once with mode `1`. Arm 5's exit raises the stop
  prompt (`li a0,0x5b` / `move a1,zero` / `jal 0x801D8DE8` at
  `0x801F7564..0x801F7598`), and the steal and gold outcomes raise their lines
  the same way (`0x801F82EC`, `0x801F8374`): each spawns the bar at seat A and
  glides it up. Arm 6's exit, on a party victim, calls it with mode `1`
  (`li a0,0x5b` at `0x801F7704`, `li a1,0x1` in the delay slot of the `jal`
  at `0x801F7708`): the bar spawns at seat B and glides down to seat A with
  its line still on it, under the display's last rows, and the readout shows
  again as its frame clears the plate. The call at `0x801F7CD4` is not the
  bar's: it is arm 9 re-opening the move-name label, element `0x4C`.
- **The outcome stays in the label.** Arm 9 stores the outcome's name pointer
  into the label's own placement record (`sw v0,0x734(a2)` at `0x801F7CD8`,
  the table at `0x80076C10`) and nothing in the body puts the spell's name
  back, so the label reads the outcome through arms 10 to 12 and the Done
  band.
- **The camera's counter.** Arm 10 zeroes the yaw ladder and the framing style
  as its countdown passes (`sh zero,0x6da(a0)` / `sb zero,0xd(a0)` at
  `0x801F7D68..0x801F7D6C`), so the case-8 framings arms 11 and 12 arm each
  pass, and the Done band's pan, count from `0`. The band stores the style `1`
  back on its next pass and the `0xFF` arm (`0x801F8504..0x801F852C`) holds no
  `sb zero,0xd`, so the Done band's case 6 frames half a turn round
  (`capture_exit_clears_style`). A recording of Shade's cast reads the counter
  `4288` on arm 10's last pass and `0` on arm 12's first, and the `0x50`
  endpoint `4580` on counter `146` over heading `1710`.

Against a recording of `kor_shade_pre_fatal_decision` on its own frame steps
the three read arm 12 `.975` against `.928` without them, `0x50` `.988` against `.898` and `0x51`
`.997` against `.737`. On the engine's own steps arm 6 stays low: retail runs the
hold on step `1` for most of its `1202` vsyncs, which is the frame's cost and
not the body's. Grade `disassembly` + `capture`.

The full heal on a party victim (`0x801F80A0..0x801F8114`) reloads the seat's
CLUT row from `ctx[+0x894 + seat * 0x1E0]` (`FUN_800583C8`), re-arms the four
status latches `+0x220..+0x223` and expands cue group `2` on the seat
(`FUN_801E22C8(0x808080, 0xFFFFF, seat, 2)`). In the port the reload is the
status-word sync's restore (a mark leaving `+0x16E` uploads the pristine row and
re-arms the latches, as `FUN_8005133C` does), and `World::apply_fatal_outcome`
expands the group through `battle_action::expand_cue_group_on`, the item
applier's expander. Arm 12's settle wait has no bound in retail; the port lets
go after `600` ticks.

**The icon art is the caster's own side-band page.** The icons sample texture
page `0x8A` (8bpp at `(640, 0)`) through CLUT row `490`, the side-band
applier's second texture target. A capture-class cast streams nothing of its
own (the band has no case `0x32`), so what sits there is what the caster's
turn streamed. The initiative scheduler `FUN_801DABA4` seeds the applier's
base byte with `3 * monster_record[+0x1C]` on every monster turn. The
roulette's casters (monster ids `119..=121`, Evil Shadow / Shade / Nightmare)
all carry group `7`, so the turn streams `readef.DAT` slots 21 and 22, and
slot 22 is the 4x4 icon sheet
([summon-readef.md](../../formats/summon-readef.md)). A retail capture of a
Skeleton fight (group `7` too) holds that page at `(640, 0)` with its CLUT on
row 490. The engine streams nothing per turn;
`engine-core::battle_sideband_textures` writes every formation group's pages
into the battle-entry VRAM log both hosts replay.

## PROT 0955 (Terror Scream)

`cast_module_camera::terror_scream_camera` carries the `0x70` body (`0x801F767C`).
Its opening frames by the caster's own monster id: Terror Face (`0x7F`) stages clip
`7` on the far framing and a slow pitch drift, `0x28..=0x2A` clip `9` and
`0x83..=0x85` clip `8` on the near framing and a yaw drift. Arms 1 and 2 each cut
to a seat and seat the same four ring records on it, the caster and then the victim.

The cue and the framing fork on different bands. Arm 0 plays cue `0x190` for
`0x7D..=0x7F` (`0x801F7758..0x801F77B8`), but its shot fork (`0x801F78B8..0x801F78F0`)
and arm 1's drift fork (`0x801F7A30..0x801F7A60`) frame only `0x7F`, `0x28..=0x2A`
and `0x83..=0x85`: Gold Face `0x7D` and Lava Face `0x7E` would hear the cue under an
unmoved camera, where the director frames the near shot. No retail cast reaches that.
The AI picker `FUN_801E9FD4` queues `0x70` from one arm of its monster-id switch
(`li v0,0x70` at `0x801EB3FC`, the disc's only immediate `0x70` stored to `+0x1DF`),
which the jump table `0x801CF1CC` enters for `0x28`, `0x29`, `0x2A`, `0x7F` and `0x85`,
and no monster record's magic window `+0x20..+0x27` holds `0x70`. Gold Face sits in a
scripted formation and Lava Face in random ones, but both take the switch's common
tail; Medusa `0x83` and Nurga `0x84` never cast it either. The
`capture_cameras` differential holds the census
(`terror_scream_casters_all_sit_in_a_framed_band`). Grade `disassembly` + disc data.

Arm 0 writes its victim into the line arm 3 raises: it finds the `0xC1` name escape of the string at `0x801F9AD0` (`FUN_8003CBF8`) and stores the victim's character id less one behind it (`0x801F7860..0x801F7898`). The image's own operand is `0`, so an unpatched line names Vahn whoever froze.

Arm 4 drains its word and then waits on the victim, and the wait forks on the victim's
seat before its HP (`sltiu v0,s1,0x3` at `0x801F7EB0`): a standing victim settles on
idle clip `0`, a fallen party seat on the down clip `8`, and a fallen monster seat only
once its prim word `+0x04` reads `0`, with no clip read at all (`0x801F7EE4..0x801F7F18`).
Melt Spray (`0x801F85F8..0x801F8660`) and Kiss of Death (`0x801F8E14..0x801F8E7C`)
carry the same fork, so every PROT 0955 body takes
`CaptureVictimSettle::PartyRestMonsterFaded`: a monster the cast felled holds the arm
through its defeat fade. A pass the wait holds is still one drain of the word
(`ModuleCountdown::drain_above_or_unsettled`); the port drained the rest of the pass
again on each held tick. The `capture_cameras` differential aims every third Terror Scream
round at a monster seat and fells some of them. Grade `disassembly`.

## PROT 0955 (White Shield, Power Charge, Melt Spray)

<a id="prot-0955-white-shield-power-charge-melt-spray"></a>

The cell's three other bodies each place their own records, so none takes the pager's
whole-image placement (`capture_director_seats_all`). The two that draw something do it
through the cell's stager `FUN_801F9370`, reached from a record's op `0x20`: arm 0 seats
`0x801F93EC`, arm 1 `0x801F9744`, each on the caller's `+0x14` / `+0x24` at its `+0x72`.

- **White Shield** (`0x60`, `white_shield_camera`). Arm 0 seats `0x801F93D4` on the
  caster seat (`0x801F8FB4..0x801F8FC8`), a twenty-byte record whose op `0x20` calls stager
  arm 0: the shield column the frame holds through arms 1 and 2.
- **Power Charge** (`0x72`, `power_charge_camera`). Arm 0 frames the caster's display pair
  (pitch `-0x80`, TR `(0, 0x300, ctx[+0x6D0] / 2)`, `0xC` frames), hides every seat with HP
  and shows the caster on tint `7` (`0x801F72D4..0x801F732C`), stages clip `0x0A` and
  seats `0x801F972C`, which calls stager arm 1: the aura. Arm 1 drifts pitch `+2` and TR y
  and z by the frame product until its gate, then cuts to `(0, 0x300, ctx[+0x6D0])`; arm 2
  is the buff; `0xFF` shows every seat with HP.
- **Melt Spray** (`0x6F`, `melt_spray_camera`) makes no spawn call at all. Its arm 2
  stages the spray clip `7` with the bump, and arm 3 clears the staged byte once that clip
  plays (`0x801F828C..0x801F82A0`).

Power Charge's `0x0A` and Melt Spray's `7` are staged on the arm that stores them
(`capture_caster_stage_arms`), and the module runs on while they play; staged ahead of
the module, the caster plays its whole clip before arm 0 runs. Without the stager and the
directors, all three draw the pager's records - other bodies' rings and lips - at the
caster's feet, or nothing. Frame by frame against `--physical` films of the `*_mid_cast`
states, with them against without: White Shield `.797` against `.577`, Power Charge `.898` against `.587`, Melt Spray `.827` against
`.795`. Grade `disassembly` + `capture`.

White Shield's arm 1 reads `14` game vsyncs on a `--retail-steps` film against the engine's
`11`, and the cast is not slow: arm 0 seeds the word on its first pass and steps the phase
there (`0x801F9068..0x801F9078`), so retail's recording opens on phase `1` with that pass
already counted, where the engine's opens on phase `0` for the pass's `3` ticks. Phases 0
and 1 together run `14` on both sides. Grade `disassembly` + `capture`.

## PROT 0957 (Death Game)

<a id="prot-0957-death-game"></a>

Body B (`0x801F798C`, the `0x76` arm) is `cast_module_camera::death_game_camera`:
four cards dealt face up, shuffled, one picked, and the card's result on the caster
and its victim. Only monsters cast it, but the player steers it: arm 5 reads the pad
on a monster's turn. Its word `0x801FA278` drains `8 * delta`, and the arm lengths
below match a retail recording (`battle_jou_puera_v3_death_game_mid_cast`).

| Arm | What it does | Word |
|---|---|---|
| 0 (`0x801F7ADC`) | cue `0x153`; the caster turned on its victim, every live seat hidden, the caster shown at rate `2`; the deal; a cut behind the caster | `= 0x700` |
| 1 (`0x801F7D14`) | rate `2`, TR z `+8`, TR y `-1`; on the pass four records `0x801F9C20` | `= 0x200` |
| 2 (`0x801F7E04`) | rate `0`, the same drift; on the pass the four faces, by each card's value | `= 0x600` |
| 3 (`0x801F7F50`) | the labels beneath the cards while the word is in `0x180..=0x580` | - |
| 4 (`0x801F8130`) | thirteen swaps of sixteen frames | `= 0x960` |
| 5 (`0x801F87F0`) | the sprites and the pad, until confirm or a spent word | `= 0x200` |
| 6 (`0x801F8BEC`) | the sprites with the digit frozen; then the pick | - |
| 7 (`0x801F8F0C`) | thirty-two frames: the pick to the centre, the others away and off | `= 0x100` |
| 8 (`0x801F9054`) | cue `0x154`, `+0x74 \|= 0x81000000` on the pick | `+= 0x200` |
| 9 (`0x801F90C4`) | TR z `-8`, the pick's `+0x78 += 32`, `+0x72 -= 32` a vsync, off at `0x1000`; then the result | below |
| `0xFF` (`0x801F9964`) | every live seat shown at rate `8`; done | - |

**The deal** (`0x801F7BB8..0x801F7C30`) draws `rand() % 4` until each of `1..=4` has
found a free card, so it makes a variable number of draws. The caster's monster byte
`0x8007BD09 + ctx[+0x13]` then stacks it: `0x9D` turns the first `3` or `4` into a
`1`, and `0x9E` turns all of them, which leaves three `1`s and one `2`
(`battle_jou_puera_v3_death_game_mid_cast`). Each swap opens on
`FUN_8004FE5C(0x44, caster)` (ring id `0x2C5`) and two `rand() % 4`, both redrawn
until they differ, then one `rand()` whose low bit picks the crossing: the depth axis
alone, or depth and height together.

**The cards change record as they run.** A card's own script calls the module's
stager `0x801F99F4` through op `0x20`. Arm 0 turns a face to its back
(`0x801F9E54`), arm 1 turns a pick up by the table's value
(`0x801F9EB0..0x801F9FC4`), both storing the new part into the caller's handle at
`0x801FA2B8`, and arm 4 seats `0x801FA088` with no handle. Arm 5's pick spawns
`0x801FA020` on each handle's live point, so the body reads each card's point rather
than holding its own: the script is what walks a card in.

Arms 2 and 3 store the caller's height `+0x16` (`0x801F9B64..0x801F9B78`). A face falls
at `0x23` a step for `0xB` waits, is stood on `-0x1C`, rises at `-8` for three more and
is stood on `-0x3C`. How far the fall overshoots depends on the frame step; the two
stores take that out, so the cards rest on one line in every fight. The port makes them
inside the card's own step (`death_game_card_height`).

**The pad.** Bits `0x2000` / `0x8000` of `0x8007B874` move the target `0x801FA2AE` by
`+0x4C` / `-0x4C` with cue `0x22`. A step past `0x158` lands on `0x10C` and one below
`-0x23` on `0x28`, so it stops at both ends. The cursor `0x801FA2AC` eases a third of
the way a pass. A confirm press (`0x800846D0`) or the spent word plays cue `0x21`.
The module is entered once a pass, so a press is one step; the port runs a pass as a
frame step of one-vsync ticks and feeds the pad to the first alone.
What it feeds is the word the pad pump builds once at the start of a game frame,
`held & !prev` against the frame before ([the dance's pad pump](../minigame-dance.md)),
so the first tick builds it from the held pad against the held pad the last pass
read (`DeathGame::pad_held_at_pass`). Under the battle frame cadence a pass opens
on one tick of its two- or three-tick frame; read as the host's per-tick edge, a
press that began on another tick of the frame was lost although it was still held,
and with the immediate pad a pointer whose presses kept missing the pass's tick
stood still until the timer took the leftmost card. Where the pad changes only on
frame boundaries (the retail-faithful pipeline) the two words are the same.
The swap's frame counter `0x801FA27C` moves the same way: by the pass's step, once,
on the opening tick (`0x801F8240..0x801F8264`, `0x801F84CC..0x801F84F0`), clamped to
`16` before the end test, and the next swap is drawn on the pass that opens it. Moved
a tick at a time, a step of `3` runs each swap one tick short and draws the next swap
inside the pass that ended the last. Arm 9 drains and grows the pick a pass at a time
too, so a tick that leaves ahead of the pass's last takes the rest of both.
So the shuffle follows the frame steps: each swap's draws come off the word the
frame driver has reached on the pass that opens it, and a film whose
passes run another step than retail's ends its swaps on other passes, deals other
crossings and turns another card up: `taiku_puera_death_game` runs arms 2 and 3 on step
`4` where retail's run `3`, picks a `1` (arm 10) where retail picks the `2` (arm 11) and
reads `.877`. On `--retail-steps` it takes arm 11: the gap is the frame step's, not the
module's. Grade `capture`.
Arm 6's pick is the handle whose `+0x14` equals `(target - 0x28) * 192 / 76 - 0x120`.

**The two sprites** are screen-space `0x2C` `POLY_FT4` (textured, opaque, colour
`0x808080`), tag `9`, linked at entry `1`, drawn through `battle_fx_prims` on both
hosts:

| Sprite | Arms | Geometry and texture |
|---|---|---|
| Countdown digit | `5` (`0x801F8818..0x801F88DC`), `6` (`0x801F8BEC..0x801F8CBC`) | `(0x94, 8)..(0xAB, 0x1F)`; texture page `0x29`, CLUT `0x7A40`; `u = 24 q .. 24 q + 0x17`, `v = 0 .. 0x17`, with `q = (t + 0x1DF) / 480` the seconds left on the word (arm 6 freezes it at the pick's value, `0x801FA27C`) |
| Pointer | `5` (`0x801F89FC..0x801F8B1C`), `6` (`0x801F8D40..0x801F8E4C`) | `(x - 10, 0x8A)..(x + 0x19, 0xB1)` with `x` the cursor; texture page `0x28`, CLUT `0x7A08`; two frames `0x24` texels apart (`u = 0xB0` or `0xD4`) flipping every 16 vsyncs of the counter `0x801FA280`, `v = 0x88 .. 0xAF` |

**The results** (`0x801F91EC`), which owe the band's fold nothing:

| Card | Stores | Next arm |
|---|---|---|
| `1` (`0x801F922C`) | The victim brought before the caster, a twelfth of the unit circle out, turned to it; its whole bar gone, `+0x10` taking it; its `+0x1F1` staged. The caster on rate `8`, clip `0` | 10: TR z `-8` until the victim's `+0x1D9` is `8` |
| `2` (`0x801F935C`) | The caster's HP `0` with no damage word, `+0x21C` and capture state `+0x225` at `2`, its `+0x1F1` staged | 11: TR z `-8` until its colour word is `0` |
| `3` (`0x801F9390`) | Each loses `(hp + 3) >> 2` with a number pop (`FUN_801F44A0`) and staged `+0x1F1`; the victim brought before the caster on rate `4` | 12: the focus between them, TR z `+8`, until both settle |
| `4` (`0x801F95D0`) | Each gains `(max + 3) >> 2`, capped at what it is missing, with `FUN_801E22C8(0x808080, 0xFFFFF, seat, 2)` and cue `0x20F`; the victim brought before the caster | 13: TR z `+8`, word `+= 0x800` |

**The move-name label** goes with the faces: arm 2's face pass calls
`FUN_800319A8(0x21)` (`0x801F7F34..0x801F7F40`), which destroys the text window
`0x21`, the id placement record 76 opens the monster cast's label under. The port
raises `ModuleCamState::move_label_closed` there, and the battle HUD leaves the label
off for the rest of the cast. PROT 0966 (Evil Seru Magic) makes the same call on arm
10's pass (`0x801F7058`).

`0x801FA2B8`'s four handles, the deal and the swap words are
`cast_module_camera::DeathGame`; `World::feed_death_game` makes the draws and reads
the pad ahead of a pass, and `carry_death_game_pass` plays the cues and writes through
the handles after it. Result `4`'s two `FUN_801E22C8` calls expand cue group `2` on
the caster and the victim through `battle_action::expand_cue_group_on`.

**The labels** (arm 3, `0x801F7F50..0x801F810C`) draw while the drained word is in
`0x180..=0x580`: two `FUN_80036888` lines under each card, at `y = 0x90` and `0x9C`, each
centred on the card's column by its `FUN_80035F04` width, `x = i * 0x4C + 0x30 - (width >>
1)`. The card's value picks the pair out of the victim's name (`+0x1BC`) and the module's
five head strings (`0x801F69D8 + 8 n`): `1` the victim over head `0`, `2` head `1` (the
caster's name) over head `0`, `3` head `2` over head `3`, `4` head `2` over head `4`. The
port is `DeathGame::labels` with `engine-battle-hud::battle_death_game_labels`, which reads
the head strings off the module image and is drawn by the battle HUD's builder on both
hosts in the captions' ink. A retail frame of `battle_jou_puera_v3_death_game_mid_cast` in
arm 3 and the engine's on the same pass put an equal label on the same pixels.

## PROT 0966 (Evil Seru Magic)

<a id="prot-0966-evil-seru-magic"></a>
<a id="prot-0966-evil-seru-magic-is-ported-whole"></a>

Cort's Evil Seru Magic (action `0xAD`) runs one tick body, `0x801F6A74`: 8944
bytes, 29 arms behind `sltiu a1, 0x1D`, the longest choreography in the band.
Arms 5..9 are the table default and never entered; arm 4 writes
`ctx[+0x279] = 10` itself. The body returns `1` until arm 28's gate passes.
Its countdown `0x801FA464` is armed in absolute vsyncs and drained by the
frame delta alone, with no speed scalar. The whole cast runs `0xCC4` vsyncs,
close to a minute. It is ported whole.

- **The camera** is `cast_module_camera::evil_seru_magic_camera`: arm 0's
  `0x30`-frame opening shot, eight cuts and arm 22's re-armed `0x24`-frame
  shot, plus the drifts the arms add to pitch, yaw and all three TR globals.
  This is the only body that walks TR x `0x800840B8`.
- **The seats** are `cast_module_ticks::evil_seru_magic_seat_writes`. The
  party is hidden (`+0x04 = 0`, `+0x21C = 0xFF`) from arm 0, shown at arm 10,
  hidden at 18 and shown at 21. The caster stages clip `6` at rate `2` on arm
  1's pass, hides at arm 10, comes back on clip `0` at arm 21, takes the
  defeat-fade tint state `2` at arm 23 and is shown again at arm 27. Because
  the body stages its own caster, it has no row in the caster-stage table.
- **Arm 10 seats Juggernaut.** The arm calls the seat installer `FUN_801F19EC`
  (`0x801F70E4`), which installs the cast's streamed actor record as seat 7,
  Juggernaut's body (the caption reads "Juggernaut"; the engine seats
  `summon.dat` group `72`, the `0x99` cast's). The arm then stands it at
  `z = 0x1C0`, `x = 0`, heading `0x800`, rate `0`, with the node's floor clip
  `+0x42 = 2` and object-effect row 1's bounds `(-0x300, 0)`
  (`0x801F7108..0x801F7148`). From there the body runs PROT 0927's creature
  stores on the same arm numbers: rate `8` on arm 11's pass, rate `0` once
  the cursor reaches `0x240` (arm 12) or `0x2D0` (arm 14), a stage with the
  bump on the passes of arms 13, 18 (rate `8`) and 23 (rate `2`), clip `3` bare
  on every arm-19 pass and `5` on every arm-24 pass, arm 18's lift to
  `y = 0x100`, `z = 0x800`, arm 19's walk of `3 * dt` a pass
  (`0x801F7C94..0x801F7CA8`), the floor clip off on arm 26 and the hide and
  node kill on arm 27 (`0x801F8918..0x801F8990`). The bare stores wait for the
  playing clip's end, as the recording's creature rows read (clip `2` runs to
  cursor `1024`, clip `4` to `1536`). Port `esm_creature_writes`,
  `World::evil_seru_magic_creature`. Grade `disassembly` + `capture`.
- **Arm 20 names the creature.** Arm 10 closes the spell label's window
  (`FUN_800319A8(0x21)`, `0x801F7058`), and arm 20's pass prints the streamed
  record's name `rec[0]` (`*(0x801C9348 + 0x10)`) as a frameless line at
  `y = 0x96`, centred on `0xA6` (`0x801F7DDC..0x801F7E28`). Arm 27's pass
  takes it down (`FUN_800319A8(0)`, `0x801F87E0`), both behind their gates.
  The recording shows the Seru-plated "Juggernaut" from arm 20's pass to arm
  27's. Port: the director's `CaptureCamArm::caption`, the move label's
  monster branch reading `ESM_CREATURE_SPELL`'s record name
  (`capture_caption_record_cast`). Grade `disassembly` + `capture`.
- **Arm 26's pass spawns three fades** (`0x801F84F8..0x801F85AC`, each
  `FUN_80024E80(0x801C9070, 1)`): a `0x40`-frame white flash to black, a
  `0x100`-frame blue grade from `(0x10, 0x10, 0x20)` to `(0x80, 0x80, 0xFF)`
  held, whose actor goes into the part pool's word `0x801C92E8`
  (`0x801F857C`) so arm 27's pool flush ends it, and the white-in after a
  `0xC0` delay that arm 27's fade replaces. Port
  `EVIL_SERU_MAGIC_ARM26_SIDE_FADES` beside the seat's fade. Grade
  `disassembly` + `capture`.
- **Two of its records are in no pool word.** Arm 10 seats `0x801F98B4` and arm 26
  `0x801FA268` straight through `FUN_80021B04` (`0x801F729C`, `0x801F84D0`), every
  other body record through the pool wrapper. Both are page scrollers (op `0x1E`), and
  the pool flushes of arms 26 and 27 (`0x801F8404`, `0x801F8794`) do not reach them: a
  `--retail-parts` recording holds both live to arm 28, and RAM images of arm 27 roll
  the page `(576, 0)` a row a vsync. Arm 27's white burst samples that page (CLUT
  `0x7A40`, the bank-3 split disc `0xE9000000`); flushed with the rest, the engine's
  page stood still from arm 27's first pass, `68` rows behind by its middle, and the
  burst drew a clean disc where retail's is torn by the page's streaks. Spared
  (`capture_arm_flush_spares`), arm 27 reads `.9999` against `.8905` on
  `--retail-steps`. Doomsday's arm-3 scroller `0x801F7C8C` is seated the same way
  (`0x801F6EA8`) and still halts on arm 8's pass: a `--retail-parts` recording holds it
  halted there. Grade `disassembly` + `capture`.
- **The first two hits are the stager's.** Arm 10 seats record `0x801F937C`,
  whose script is `WAIT 0x7F` then op `0x20` with arm `4`, and record
  `0x801F94D0`, `WAIT 0x187` then op `0x20` with arm `3`. Op `0x20` calls
  `gp[+0x714]`, which holds the stager `0x801F8D64` in the
  `cort_evil_seru_magic_mid_cast` capture. Arm 4 (`0x801F8E4C`) is the `0x100`
  never-kill sweep, and arm 3 (`0x801F8E38`) adds `0xC` to the shake word and
  falls into it, so the party row is swept twice before the tick's hit. A
  retail recording of the cast (`chitei2_cort_pre_mystic_circle` with the
  action rewritten to `0xAD`) drops every member's HP on three frames: arm
  11's last, arm 14's first and arm 26's pass. Each wait is `n << 3`, drained
  `scalar * delta` a battle frame. The port runs both calls off the seated
  records' own programs, inside the calling part's frame as retail's stager
  does (`World::run_summon_part_stager_calls`), and reports the hits on the
  module's next tick: the recording's HP falls one battle frame ahead of the
  hit's cues. A host that seats no record lands them on the passes of arms 11
  and 13. Grade `disassembly` + `capture`.
- **The stager is PROT 0927's over its own records.** Nine arms behind
  `sltiu a1, 9` and the table at `0x801F6A50`: arms 0, 1, 2, 6 and 8 seat
  records on the calling part (`evil_seru_magic_stager_spawns`: the pulses
  record `0x801F94D0` and `0x801F937C` loop out every `0x0B` vsyncs, the four
  records `0x801F96B8` seats seven times, the pair arm 26's emitter
  `0x801FA2D0` seats for as long as it lives), arm 5 is the long salmon flash,
  and arm 7 jitters its caller's `+0x84` / `+0x28` off three `rand()`s, the six
  rays of arm 23. The seats land on the caller's frame, as
  [Gilium's and Juggernaut's](notes-summon-creatures.md) do. The salmon
  fades of arms 3..5 spawn inside the part walk, which runs after the pass has
  ticked its fade actors, so each first steps and first draws on the next
  pass, the frame after the HP falls; joined at once, the flash comes up a pass
  ahead of retail's on all three sweeps (`ScreenFxState::module_fades_next_pass`;
  the film's arms 11, 14 and 18 read `.961` / `.955` / `.947` against `.992` /
  `.983` / `.992` with it). Grade
  `disassembly`, each arm held to the module image by the
  [differential](../../tooling/retail-kernel-differential.md); the cast's
  [film](../../tooling/cast-sequence-oracle/seru-set.md#evil-seru-magic) reads `.788` with
  the calls run, against `.672` without.
- **The last hit is the tick's.** Arm 26 walks `actor_table[0 .. ctx[+0]]`,
  skips a dead or non-targetable seat, and calls
  `FUN_801DD4B0(0x327, ctx[+0x13], seat)` with the shape-A clamp
  (`0x801F8610` / `0x801F863C`), so it can kill a member the sweeps left
  low. It also stages the seat's knockdown at rate `2`.
- **Every hit raises its numeral.** Both the stager's sweep (`jal 0x801F44A0`
  at `0x801F8F1C`, behind the wrapper at `0x801F8F08`) and arm 26's hit
  (`0x801F8624`, behind `0x801F8610`) push each rolled seat's raw roll through
  the popup push before the clamp, and the band's fold is waived for these
  hits, so nothing else raises them. The recording shows the numbers over the
  party after each sweep and through arm 27, and so does the port. Port `World::push_sweep_popups` from both. Grade `disassembly` +
  `capture`.
- **Arms 12..15 cut each get-up two keyframes short.** Each arm opens, ahead
  of its countdown, on the same walk over the party row (`0x801F7418` in arm
  12, copies at `0x801F75FC`, `0x801F77CC`, `0x801F7998`): a seat whose
  committed clip `+0x1D9` is its get-up `+0x1F2` and whose node cursor has
  reached `stream[1] - 2` (`node[+0x4C][+0x88][1]`) gets `+0x1DA = 0` with the
  `+0x1DC` bump. The module runs ahead of the pass's anim tick, which advances
  the cursor once more and takes the bump's bit 0 to the cut (`FUN_80047430`
  `0x800478F4` -> `0x80047A3C`), so the get-up ends on keyframe `frames - 1`,
  a pass before its natural end, and its effect record gated on `frames + 1`
  never fires. Every other seat off its idle, the get-up before its release
  included, slides instead: `+0x38 +=
  dt * 0x801FA460[id]` (`0, 1, 1, 2` by character id), `dt` the frame delta
  `0x1F800393` (one vsync a tick on the engine's clock, not the battle frame
  step), and Noa's release takes `0x10` off it (`esm_get_up_slide`). A watch on the seats' `+0x1DA` / `+0x1DC` names the stores
  (`0x801F765C` / `0x801F7674`, `stream[1] - 2` = `23`, `26`, `13`) and the cut
  at `0x80047A40` on one pass. Port `evil_seru_magic_seat_writes` with
  `esm_releases_get_up`, held to the image by the differential
  (`esm_release.rs`). Grade `disassembly` + `capture`.
- **Arm 27 lets the knockdown play.** Every pass it stores rate `2` on each
  party seat and then `0` only on a seat whose committed clip `+0x1D9` is not
  its knockdown `+0x1F1` (`beq` at `0x801F8730` over the store at
  `0x801F8738`): a struck member falls at rate `2` and freezes where the clip
  ends, until arm 28 stores `2` again. The recording walks each member's node
  cursor through the arm and reads rate `0` from the clip's end.

- **Arm 0 stands the party in a half-size row.** For party seat `i` of `n`
  the loop (`0x801F6BE0..0x801F6D1C`) saves `+0x34..+0x3B` and the heading,
  then stores `+0x34` = the formation point's x (`0x800775E0 + (n * 3 + i) *
  8`) over six toward zero (`mult 0x2AAAAAAB` / `mfhi`, `2^32 / 6` with no
  shift), `+0x38 = 0x190`, `+0x46 = 0`, node `+0x72 = 0x800` and the node
  radius `+0x58` halved, which the separation pass reads as well. Arm 18's
  pass stands every party seat at `z = -0x400` as it hides them
  (`0x801F7C10..0x801F7C28`), in front of Juggernaut, and arm 26's
  knockdowns walk them on toward the lens. Arm 21 lifts the caster to
  `+0x36 = -0x380`, `x = 0`, `z = 0x400`, heading `0x800` at the same half
  scale (`0x801F7E80..0x801F7EB4`). Arm 27's pass copies every saved seat
  back and doubles the scales and radii (`0x801F8828..0x801F8904`), and only
  then reads the caster's `+0x34` / `+0x38` / `+0x46` for its shot
  (`0x801F8930..0x801F895C`), so arm 28 frames the restored pose; arm 28
  copies the party's back on every pass (`0x801F89E0..0x801F8A3C`). RAM dumps
  of a recording of the cast hold the row at `x = 0, -100, 100` and
  `z = 400` on arm 10, `-1024` from arm 19 to arm 26, the radius at `320`,
  and the caster at `z = 1024` from arm 21. Port `World::evil_seru_magic_row`
  over `esm_row_x`. Grade `disassembly` + `capture`.

- **Arm 0 halves each member's entry-5 end step.** The halfword it halves
  beside the scale is `+0x0E` of the sixth pointer of the member's action-entry
  table `0x801C9360[i]` (`lw 0x14` / `lhu 0xE` / `sra` at `0x801F6CD0..0x801F6D04`,
  saved at `0x801FA49C`): the end-of-clip displacement the commit paths apply in
  proportion to how far the clip got. Arm 27 copies it back. The port rewrites
  the installed entry in place (`esm_half_end_step`). The get-up releases of arms
  12..15 take it: the bump's bit-0 cut steps each member along its facing by the
  halved step times the cut's frame over the clip's count
  (`0x80047950..0x80047A28`), and the row stands there from the release on
  (`World::cut_battle_reaction_to_idle`). Grade `disassembly` + `capture`.
- **The halved radius is the shadow's.** Arm 0's `+0x58` store
  (`0x801F6CB4..0x801F6CC4`) sizes each member's ground shadow and distance fade
  as well as the separation, so the row's shadows stand at half their radius
  through arms 11 to 27 (`World::battle_actor_draw_plan`). Grade `disassembly` +
  `capture`.
- **Juggernaut's first frame is his clip's.** Arm 10 raises the node's `+0x42`
  (`0x801F7110`) and freezes the rate (`sb zero,0x21d(s4)`, `0x801F7140`) right
  behind the installer, and the same pass's node tick decodes keyframe `0`: row
  1's slab keeps none of him, and arm 11 opens on the party alone. The host seats
  the creature after the module's tick, so the seat runs that node tick itself
  (`World::seat_summon_actor`); without it the rest mesh stood over the stage for
  a pass. Grade `disassembly` + `capture`.

Arm 10 seats the creature at seat 7: Juggernaut's body (`jal 0x801F19EC` at
`0x801F70E4`), carried by `World::evil_seru_magic_creature` with the stores of
`0x801F70E4..0x801F7148`. From arm 20's pass the creature record's name stands at
the closed spell label's place until arm 27 takes it down (`0x801F7DDC..0x801F7E28`;
the battle HUD's `capture_caption_record_cast`). The screen fades are carried on
the engine's one fade seat; arm 26 spawns three at once, and the seat keeps the
last, the delayed white-in that arm 27 fades out of.
