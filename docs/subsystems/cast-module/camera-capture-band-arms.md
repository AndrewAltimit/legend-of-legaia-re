# Cast modules: capture-band camera arms and bodies

Part of [cast modules](../cast-module.md): ribbons, the impact selector, drain-paced arms, walking bodies and what outlives the body.

## The camera reaches the hit through the ribbons

A ribbon draws `7` words for its
bottom segment and `4` for each chained one, and how many segments it chains is
where its projected anchor stands under the GTE view the pass inherits
([the streak ribbon](../battle-actor-rendering.md#move-fx-streak-ribbon-fun_801e1d98)), so the ring's radius, its height and the camera's TR z
each move the count, and the hit at the end of arm 5 rolls on the words that
leaves. A `--ribbon-trace` recording logs each call's seed, anchor, corners and GTE
view ([oracle](../../tooling/cast-sequence-oracle.md#the-rand-stream)); held against
it, the port's ring stood three words short at every deal (it gained one word a
tick, and a step-`4` pass dealt on its first tick), its heights were the `% 255`
reading's, and on a pass whose countdown opens on its first tick the hit rolled
ahead of the scatter. Ported (`thunder_storm::ring_step`,
`World::seat_storm_scatter_pairs`, the early deal at the arm's hit), the anchors,
corners and seeds agree call for call, and on `--retail-steps --rand-track` both
recordings of `battle_jouind_gilium_lv3_thunder_storm_mid_cast` deal retail's three
numbers (`134` / `128` / `160` and `148` / `148` / `156`) where the port dealt
`159` / `160` / `147`. The GTE view at the call is the pose the previous pass left,
which is what the port reads. Grade `disassembly` + `capture`.

Arm 6 seats its scatter pairs (`jal 0x80050ED4` at `0x801F7834` / `0x801F784C`) ahead
of the loop that stores the fade word into every pooled part (`sh a0,0x78(v0)` at
`0x801F78D4`), so a pair seated on the pass takes the fade over the level its own
`CTRL_74` set. The two sides' `parts.csv` agree: every retail spark reads the fade plus
one ramp step. Seated after the store, the port's fresh sparks stood at full brightness
through the fade-out, a ring of blue discs retail's frames lack; seated before it, arm 6
reads `.855` against `.772` on `chitei2_gilium_thunder_storm`. Grade `disassembly` +
`capture`.

The scatter's density follows the frame step: retail reads step `4` through arms 4
to 6 and the engine's default is `2`, so the engine seats twice retail's sparks a
vsync ([the frame step](../battle-stage-camera/camera-action-shots.md#the-battle-frame-step-is-the-frames-own-cost)).

Arms 4 to 6 each arm the wash every pass: `0x202020` on arm 4 (its high half
set in the switch's delay slot, [presentation calls](port-presentation.md)), `0x102010` on
arms 5 and 6 (`0x801F7324`, `0x801F76C4`). The farthest bucket then holds the
subtractive quad, not the opaque clear, and the frames build on each other: a
retail ordering table of arm 4 rasterised on black shows thin ribbons on a dark
field, where the displayed frame holds a white cloud and a lavender wash, the
ribbons of each pass's seed over the passes before. Built that way, arm 4 reads
`.838`, `.835` and `.839` on the three Gilium films (`chitei2`, `jouind_lv3`,
`noaru_lv2`) against `.58` on a cleared target. Arm 3's exit pass draws on the
opaque clear and arm 4's body arms the wash from the pass after, so the first pass
that keeps the buffer builds on a page from before the arm: retail's frames
alternate, the page arm 3's exit drew white and the other one dark. Read off
`noaru_lv2`'s left edge, retail's passes go `208`, `144`, `160`, `52`, and the
engine's held `214`, `231`, `165`, `136` while its frame ring was seeded from the
last frame; with the ring kept from the module's residency
([renderer-port](../renderer-port/overlay.md#a-casts-frames-build-on-earlier-ones)) the
early pairs read `159` against `160` of luma and arm 4 `.862`. Grade `disassembly` +
`capture`.

<a id="prot-0959-megaton-press"></a>

**0959 Megaton Press** (`cast_module_camera::megaton_press_camera`) stages
the whole cast on the seat axis: arm 0 stands the caster at `(0, 0x140)`
facing `0x800` and the victim at `(0, -0x140)` facing `0`, stores yaw `0`,
TR z `0x1000` and the focus at the origin into the globals, then arms a
`0xC`-frame shot behind the caster at `3/4` of the framing depth. Its arms
then walk the globals directly, with `s = scalar` per vsync: TR z `+s/2`
through arms 1..6 (arm 3 spins the yaw `4s` a vsync, a full turn over its
`128`-vsync dwell, and cuts back to `0x800 - caster` as it passes), three
one-frame cuts on the caster's body point (arms 4..6, arm 4 also hiding the
victim with `+0x04 = 0`, `+0x21C = 0xFF` and arm 6 showing it again), the
climb of arms 7 / 8 (TR z `+16s`, TR y `-4s`, pitch `+s/8`), arm 9's shake
(the word `0x801F9628` seeded `0x100` by arm 8, decremented by the frame
step and added to TR y with an alternating sign once a battle frame), arm
`0xA`'s cut onto the sinking victim, arm `0xB`'s jump (the caster's height
`-(sin(12 w) * 1920 / 4017)` off the same word, now a clock), arm `0xD`'s
dive (focus z `+2s`, TR z `+28s`, the caster walked `-s/4` in z), arm
`0xE`'s rise of the victim back to the floor and arm `0xF`'s cut to its
landing. Arm `0x11` stands the pair at `z = 0x200` / `-0x200`. The anim-rate
stores ride the same seat writes; the director's table carries each one.

Arm `0x0A`'s passing pass sinks the victim by its whole step ahead of the gate
(`0x801F75BC..0x801F75C8`) and only then stores its height `-0x780`
(`0x801F7674`). The port's pass hands over on its first tick and repeats the
held arm's seat moves for the ticks it owes (`World::repeat_module_seat_moves`),
so it would sink the victim again after the store: Gala stands `24` units under Che
through arms `0x0B`..`0x0E`, a body the frame holds beside Che's, which reads as
Che drawn `8` pixels off. A passing tick's store takes that axis out of
the repeat. On retail's steps the film's arms `0x0B` and `0x0C` read `.999` against `.950` and
`.899` with the repeat, the cast `.978` against `.966`. Grade `disassembly` + `capture`
(a `LEGAIA_RAM_AT` image of the victim's `+0x36`).

The body's `+0x1DA` stores are arm 4 (`0x0A`, `0x801F6F40`), arm 7's victim knockdown (`0x801F7278`), arm `0x0A` (one up, `0x801F768C`), arm `0x0F` (`0`, `0x801F7FDC`) and arm `0x11` (the victim, `0x801F81AC`). Arms 5 and 6 bump `+0x1DC` with the byte unchanged (`0x801F7038`, `0x801F7120`): bit 0 commits the staged byte, so clip `0x0A` restarts on each and is still playing through arm 10. Only arm 7 stages a reaction, so the hits at `0x801F7A90` and `0x801F7EBC` land on the victim still parked in its get-up clip and sound nothing. `nivora_duel_pre_megaton_press` reads `.730` with cues `1.00` against `.647` with cues `.46` without these stores; `--rand-track` `.772` against `.671`. Grade `disassembly` + `capture`.

Arm `0xF` lands a hit (`FUN_801DD6B4(0x30)`) on every pass the threshold word
stands at or above the countdown, and lowers the word `scalar << 5` each
time: with arm `0xE`'s `+ scalar << 8` that is nine hits over the arm, which
with arms 7 and `0xD` (`0x80` each) is the eleven-hit total retail shows. The
director names each hit (`CaptureCamArm::hit_site`) and the band lands it
in-tick, `FUN_801DD6B4(power, ctx[+0x13], 0)` on seat 0 with the shape-A
clamp, pushing the raw roll as its popup first; the fold is waived. Every hit
stores `0` into the readout flag `DAT_8007B64C` and arm `0xF`'s pass raises
it to `0x78`, so the cluster opens once, already reading `11 HIT`
([battle-hud.md](../battle-hud.md)). In the captured duel Gala stands in the
Spirit stance (`+0x1DE == 4`): the defender roll doubles in `FUN_801DD864`
and the finisher halves the net, which puts the `0x80` hits at `67` / `71`
and the `0x30` hits at `24..30`, `378` in all. Unguarded the cast is the
fight: from `nivora_duel_che_vs_gala_start` (the monster-pick probe) it lands
`218`, `238` and nine hits of `~145` on a full `1446`-HP Gala and drops him.
Che casts it on every round whose mode counter `ctx[+0x28A]` reads `2` mod 3
(the monster AI's `0xA2..=0xA4` arm), so a player guards that round.

Arm `0x11` closes the cast: caster to `z = 0x200`, victim to `-0x200`, both rates
back at `8`, and a living victim staged to idle with the `+0x1DC` bump
(`0x801F81A8..0x801F81B4`, behind the HP test at `0x801F8158`). The phase chain
carries that store (`MEGATON_PRESS_CHAIN`). It cuts the knockdown the victim has
held frozen since arm 9, so state `0x71`'s settle test, which waits for a live
target on clip `0`, passes on its first pass. The engine plays a reaction on its
own channel, so the view's fold-back cuts it to idle when a non-acting seat comes
back staged `0` with the bump (`World::cut_battle_reaction_to_idle`). Without the
cut the engine's `0x71` holds `54` ticks on the knockdown and the Done band opens
on case 6's endpoint instead of easing from the module's last shot
(`nivora_duel_pre_megaton_press`: `0x51` `.889` against `.678` uncut).

Che jumps at rate `4`, not the `2` arm `0x0A` stores. The arm stores the caster's `2`
on every pass (`0x801F7598`) and, on the one that leaves, bumps her next clip
(`0x801F768C`); the action SM runs the module and the anim tick commits the clip after
it, and the commit lifts any rate but `8` to `4` (`0x8004B080`). A retail film's
`rates.csv` holds seat 3 at `4` from the arm-`0x0B` clip's first vsync, and its cursor
reaches `368` by the jump's end. The port commits a tick body's bump at once
(`World::write_cast_actor_state`), ahead of the director's seat writes, so without a rule the `2`
lands over the decay and the jump plays at half pace (cursor `184`): Che stands low
and near the camera through the arc and the landing. A rate the director stores on a
seat whose bump the same tick committed meets the decay
(`CastFxState::module_bump_commits`). With the drift-first order above,
`nivora_duel_pre_megaton_press` (`--retail-steps --rand-track`) reads arm `0x0B` `.95`
against `.78` without it, `0x0C` / `0x0D` `.90` / `.92` against `.92` / `.93` and `0x0E..0x11` `.83..93` against
`.70..87`; of the other enemy films only Koru's Thunder Needle meets the case, and its
film does not move. Arms 9 and `0x0A`, the rock rings, read `.98` / `.99` under `--rand-track` and
`.71` without it: their residue on the other seats is the `rand()` deal. Grade
`disassembly` + `capture`.

<a id="prot-0958-blazing-slash"></a>

**0958 Blazing Slash** (`cast_module_camera::blazing_slash_camera`) is the
third body of the same family: 26 arms off the 256-word table at the image
head, then `0xFF`, with eleven `FUN_801D829C` shots. Arm 0 stands the caster
at `(0, 0x80)` facing `0x800` and the victim at `(0, -0x80)` facing `0`,
stores yaw `0`, TR z `0x1000` and the focus at the origin, and arms a
`0xC`-frame shot behind the caster at half the framing depth. Arms 1..5 walk
TR z (`+s/4`, then `+s/8`) through a `0x40`-frame rise, a full yaw turn on
arm 3 and two one-frame cuts on the caster's body point (TR z `depth / 8`,
then `depth`). Arm 6 pulls in (`-4s` TR z, `-s/2` pitch) and cuts to the
victim as the first hit lands; arm 7 stands the caster at `z = 0x180` on clip
`0x0C`, and arm 8 zeroes its body radius so the runs pass through the victim.

Three runs follow, each a drift pair and a cut. Arms 9 / 10 carry the caster
`-8s` a vsync with the focus (`-7s`), yaw `-2s`, TR z `+8s`, TR y `-3s`; arm
11 cuts to the victim's body point and stands the caster at `z = -0x580`
facing `0`. Arms 12 / 13 run it back (`+7s`, yaw `+4s`), arm 14 cuts again
and stands it at `z = 0x140` facing `0x800`, and arms 15 / 16 run it through
once more (`-7s`, yaw `+3s`). Each run's first arm stages the victim's own
knockdown (`+0x1F1`) as it passes, turned (`0x800`, then `0`) and shoved
`0x300` along z on the second and third. The stage carries the `+0x1DC` bump, so the
seat's node tick cuts the clip it is in and steps the body by that entry's pro-rated
`+0x0E` (`0x80047950..0x80047A28`, `World::commit_bumped_clip`); the later shots frame
the body where the step left it. Arms 10, 13 and 16 hold the
victim's cursor at `0x10` or past.

Arm 18 stands the caster at `(-8, -0x400)` on clip `0x0A` behind a cut, arm
19 lifts the camera, arm 21 hops the caster forward (`+2s` a vsync, height
`-(sin(8 w) / 8)` off the countdown word `w`, stored once a pass from the word
the pass opens on: `lw` at `0x801F85FC` ahead of the pass's one drain,
`sh +0x36` at `0x801F8640`) and lands it at `z = -0x200`
with cue `0x56` and two records. Arm 22 zooms out (`+4s` TR z) while the
flame record `0x801F9348` is seated again each time the countdown falls to
the pacing word `0x801F93BC` (seeded `84 s`, lowered `12 s` a call), then
flushes the pool and cuts to the caster at `(0, 0x1C0)` on clip `0x0D`. Arm
24 waits for the victim to leave its knockdown clip, and arm 25 clears both
stages, zeroes `ctx[+0x6DA]` and cuts to the hand-back framing.

## Arm 24 puts the victim's fire out

Arms 6 and 7 store the impact selector
`+0x21F = 1` on the victim every pass (`0x801F7440`, `0x801F7574`), which is
what makes it shed fire puffs through the rest of the cast. Arm 24's leaving
pass clears it (`sb zero,0x21f(s1)` in the delay slot at `0x801F8B88`) when the
victim still stands: HP `+0x14C` non-zero, or a felled party victim whose
character record's `+0x6C0` word carries `0x80`. A felled victim takes the
other branch, which raises the battle-end signal and closes the move label
(`FUN_800319A8(0x21)`), and keeps its selector. A `--retail-parts` recording of
`nivora_duel_mid_blazing_slash` holds Vahn's selector at `1` from arm 6 through
arm 24 and `0` from arm 25 on (`tint.csv`). The port's table row
(`cast_module_impact`, `ImpactSeat::StandingVictim`) ends the puffs there, where
they had burned on over the hand-back framing: arm 25 reads `.943` against
`.902`. Grade `disassembly` + `capture`.

Records: arm 0 `0x801F8EB8`, arm 5 `0x801F9164`, arms 9 / 12 / 15
`0x801F91EC` / `0x801F9260` / `0x801F92D4`, arm 21 `0x801F9164` and
`0x801F9348`, all on the caster's live trio; arms 4, 6 and 22 flush.

The flames under the caster are the stager's (`FUN_801F8D30`,
`blazing_slash_stager_spawns`), paced by two emitters. `0x801F8EB8` calls arm 0
thirty-one times, eleven vsyncs apart, and each call seats the cone pair
`0x801F8ED4` / `0x801F8F30`, which rises and dies inside `38` vsyncs, so four
pairs stand at staggered levels through arms 1..4. `0x801F9164` calls arm 2
once (five flame rows and the ring `0x801F9188`) and then arm 1 thirty-one
times (the ring alone). Seated whole at the pager, as the port once did, one
cone pair and the rows grew unchecked through arm 4; a retail `--retail-parts`
film holds the staggered pairs. On `--retail-steps --rand-track` arms 1..4 read
`.976..990` for `.765..857`, arm 6 `.965` for `.836` and arm 22 `.862` for
`.623`. The stager differential seats what retail seats on every arm.

The six `FUN_801DD6B4` sites are the module's own hits, one shape each
(`0x801F74EC`, `0x801F7854`, `0x801F7CA4`, `0x801F80E4`, `0x801F8754`,
`0x801F88D8`): the wrapper's roll with `ctx[+0x13]` as the attacker, the popup
`FUN_801F44A0(roll, 0)`, the unsigned clamp to the live HP of
`0x801C9370[0]`, the roll added to that seat's `+0x10` and taken off its HP,
and the readout flag `0x8007B64C` cleared. Arms 6, 9, 12, 15 and 21 land
theirs as they pass, beside the knockdown each stages; arm 22 lands the sixth
on every paced flame call, so the victim takes it once a flame. Arm 23 stores
`0x78` into the readout flag as it passes, which is where the damage cluster
opens. Arm 7 zeroes the caster's committed-clip ring `+0x1FB..+0x21A` beside
its `0x0C` stage, so the dash leaves no after-image of the wind-up. The
director names each site on its pass (`CaptureCamArm::hit_site`) and the band
waives its fold, as for PROT 0959. A frozen seat
(`+0x21D = 0`) takes no root-motion step, so the victim the module freezes
mid-knockdown stands still. `nivora_duel_mid_blazing_slash` reads `.766` with cues `.74`,
against `.504` with cues `.00` without them. Grade `disassembly` + `capture`.

## Arm 22 paces on the whole pass's drain

The arm's one `subu` takes `scalar * step`
off the word and the pacing compare reads the stored word (`0x801F8878..0x801F888C`), so a
paced call lands on the pass whose whole drain reaches the pacing word. The port drains a
tick at a time; compared on the opening tick's word, wherever the pass's rest carries
the word under the pacing word the call comes a battle frame late. A `--watch 0x80009010`
recording names the cost: retail's call (`FUN_801DD6B4` at `0x801DD70C` / `74C` / `7EC`)
sits on the frames whose burning caster sheds one puff (`0x8004A634`, the accumulator
alternating one and two a frame on step `3`), the opening tick's compare sits on the two-puff frames, so
each hit rolls on other words and its numeral stacks over the last. Compared on the word
less the pass's rest, the draws and HP match the recording frame for frame: arm 22 reads
`.983` against `.804` on the opening tick's word and the film `.988` against `.977` on `--retail-steps --rand-track`, `.988` against
`.958` on `--retail-steps`, `.923` against `.917` plain. Grade `disassembly` + `capture`.

Arms `0x0D` / `0x0E` read `.967` / `.948` on `--retail-steps --rand-track`
(the film `.972`). What held them at `.44` / `.42`, with the camera on retail's to
a tick, was two things. The flame puffs
are a deal: a `--retail-parts` film puts the same number of effect-pool children per
arm on both sides, their centroids within the spread of the rolled offsets
(`fxpool.csv`, arm `0x0D` six against five about `(11, -268, -717)` and
`(-35, -224, -745)`). The popup is a shape. Retail's number is a primitive in the
ordering table, linked at slot 1 (`*(0x1F8003F4) + 4`, `jal 0x8003D2C4` at
`0x801DFC14`), and the film shows it first about four frames after the hit, low over
Vahn, rising to the top over the next two; the earlier hit's number stands beside it
until then. A `--popup-trace` recording reads the arm-13 hit's numeral pass by pass: its
first draw (ring timer `64`) projects a `7`-pixel square at `(153, 146)`, too small to
read; the next (`128`) returns depth `74`, under the near arm's `0x80`, and is reseated
as a `32`-pixel square at `(50, 144)`, low on the screen; then `(98, 55)` at depth `126`
(near again) and `(89, 14)`, clamped to row `32`. So the number appears low and climbs
because the close camera's square starts small and its anchor rises `3/2` of the timer
a frame, and the near arm, which the port lacked, decides where the second and third
draws stand. With it ported ([the numeral renderer](../battle-action-helpers.md#fun_801df6b8---damage-number-popup-renderer))
the engine's numeral for that hit stands on the near square too (view Z `1137`), and
the film's arms 13 and 14 read as before (`.43` / `.41`): what holds them is the
scene, not the number. The recording also pins the numeral's clock: every hit's first
draw is at timer `0x10 * step` (`64` on step `4`, `48` on step `3`) and the next one a
battle frame later, so the timer steps once a frame, in the draw. The engine had aged
it a vsync at a time from `1`, drawing `0x50` on the push and rising between draws, up
to a battle frame ahead; on the frame clock arms `0x0A..0x10` gain `.003..005`. Grade `capture` (puffs) and `disassembly` + `capture` (the
popup's link and its near arm).

<a id="prot-0960-plasma-strike"></a>

**0960 Plasma Strike** (`cast_module_camera::plasma_strike_camera`) is
Megaton Press's sibling body. Arm 0 stands Lu at `(0, 0x80)` and the victim at
`(0, -0x80)` with the same global stores and a `0xC`-frame shot at half the
framing depth, staging Lu's `0x0E` at rate `1`. Arms 1..4 walk TR z `+s/4` a
vsync (arm 3 spins the yaw a full turn); arm 4 stages `0x0C`, stores
`0x1000` into both backdrop records' `+0x78` and the stage byte `3`, so the
backdrop leaves the screen for the rest of the cast, and zeroes Lu's ring ids
(`sb zero,0x1fb(v0)` over `0x20` bytes, `0x801F7AA4..0x801F7AB4`), so no
after-image of the clip she leaves outlives the stage. Arm 5 cuts to the pair's
midpoint every pass and waits for Lu's clip `0x0D` to reach cursor `0x90`;
arm 6 waits for its loop counter to leave `0xFF`. As arm 5 passes it also stores zero
into the root speed `+0x0C` of Lu's action entry for clip `0x0D` (the record off
`0x801C9348`, `+0x80`; `0x801F7BF4..0x801F7C08`), which the anim tick's root-motion term
reads each tick, so her charge stops at `z = -0xC0` while the clip plays on
(`CaptureCamArm::caster_clip_speed`). Arms 7, 9 and `0xB` climb
(TR z `+16s`, yaw `-s`) and cut onto Lu's body at TR y `-5` times its display
height, with one-pass arms 8 and `0xA` between; arm `0xD` holds for cursor
`0x160`, fires the `0x1C0` burst and seats four records on the victim's floor
point; arm `0xE` hides the victim and cuts to TR `(-0x80, 0x200, 0x340)` on
Lu. The decoder reads arm 4's stage byte as `0` (its `s6` is loaded by the
phase switch ahead of the arm), so the director stores it.

Arm `0xD`'s pass stages the victim's knockdown with the `+0x1DC` bump and Lu's
close `0x0F` without one: the bump at `0x801F8208` is the victim's (`s3`), and
`li v0,0xF; sb v0,0x1da(s2)` (`0x801F820C..0x801F8214`) stores the caster's byte
alone. Lu therefore plays `0x0D` out from cursor `0x160` to its end (about `0x26A`)
and takes the close as arm `0xF` opens; bumped, the close cuts in at the burst and
Lu stands in another pose through arm `0xE`. `nivora_duel_pre_plasma_strike`
(`--retail-steps --rand-track`) reads arm `0xE` `.46` against `.36` bumped and arm `0xF` `.95`
against `.82`. Grade `disassembly` + `capture`.

Arm `0xE`'s exit pass makes the bump the close waits for: `lbu v0,0x1dc(s2)` / `addiu v0,v0,1`
/ `sb v0,0x1dc(s2)` on Lu (`0x801F83D8..0x801F83E8`), with no `+0x1DA` store, so the `0x0F`
arm `0xD` staged cuts `0x0D` on the pass arm `0xF` opens rather than at its end. On retail's
steps `0x0D` stands at cursor `608` when the arm turns, so the port's natural end put the
close two passes late and every after-image of arm `0xF` trailed a pose two passes old
(Lu's ring of `8` and `16`: `--ghost-trace` against `LEGAIA_DIAG_CAST_GHOSTS`). With the cut
(`CaptureSeatWrite::cut`) the close opens with the arm, and the film reads `.9893` against
`.9798` on `--retail-steps`; the
plain seat is unchanged (`.9293`), its `0x0D` already at its end when the arm turns. Grade
`disassembly` + `capture`.

The burst raises its numeral. Behind the wrapper call the arm pushes the popup
`FUN_801F44A0(roll, 0)` on the raw roll (`jal` at `0x801F817C`, ahead of the clamp,
the `+0x10` accumulate and the HP write), then clears the readout flag `0x8007B64C`
(`0x801F81BC`); arm `0xF` raises it to `0x78` as it passes (`0x801F84B8..0x801F84BC`),
which is where the `DAMAGE` cluster opens. Retail's film shows the burst's number
over Noa through arm `0xE` and the cluster through the Done band. The port pushes the
popup with the roll and holds the cluster (`BattleState::combo_cluster_held`) from the
cast's start to arm `0xF`'s pass; no earlier arm raises the flag, and the flurry's
banked hits write neither it nor HP. Grade `disassembly` + `capture`.

The flurry's hits are deals, not shapes. A `--hit-trace` recording of the cast shows all
seven of Lu's hits blocked by Noa's Spirit stance (`blocks.csv`, every row `blocked 1`;
category `4`, block entry `11`), so retail lands nothing until the burst and draws no
number before it. The engine rolls the same inputs (SPD `165` / `193`, ATK `123` /
`127`, `LEGAIA_DIAG_BLOCKS`) on its own `rand()` words and lets one of the seven through,
whose `37` and cluster then stand in frames retail holds clean. Grade `capture`.

<a id="capture-walk-in-bodies"></a>

## The walking bodies

PROT 0950 `0x5A`, 0951 `0x36` and `0x5B`, 0952 `0x5C`
and `0xB8`, 0955 `0x6F` and 0962's charge bodies share one walk-in: arm 0 turns
both seats (`+ 0x800` onto the caster, the victim back onto it) and stores phase
`1`, and arms 0 and 1 frame the caster through case 6 every pass. The bodies in
0951 and 0952 also store the yaw counter `ctx[+0x6DA] = 0x200` on arm 0. The port's
approach leg holds the module while the caster walks, so it makes these
calls on the body's behalf (`capture_approach_follows`,
`capture_approach_yaw_base`) and runs the walk on phase `1`.

The walk's framing style is two stores. Arm 0 rolls it,
`ctx[+0xD] = rand() % 4` (`0x801F71D0..0x801F71F8` in PROT 0952 `0x5C`; the same
at `0x801F6AC4`, and in PROT 0951 at `0x801F6AE0` and `0x801F78A0`), next to the
counter's `0x200`, and its case 6 frames on the roll. Every later pass of `0x70`
stores `1` in the delay slot of its module call (`0x801E50CC`), so arm 1's
case 6 frames half a turn round. `battle_tunnelc_xain_bloody_horns_mid_cast`,
taken on the arm-0 pass, holds endpoint yaw `3658` (`0x202 - 3000 + 0x800`, roll
`1`); a PCSX-Redux film of the same cast from `battle_tunnelc_xain_strike` holds
`1917` on its arm-0 pass (roll `0`, heading about `2690`).

Arm 0 makes its stores and its case 6 on both sides of its range poll: it turns
both seats (`0x801F7250..0x801F7270`), polls (`0x801F7278`), and from the
in-reach side (the thirty-two pushes below, phase `2` at once) or the walking
side reaches the case 6 at `0x801F72E4`. The port's approach leg makes the
arm's turn, stores and case 6 ahead of its own poll, so a caster already in
reach takes them too (`World::open_capture_walk_pass`); the film's counter then
reads `516` on arm 2 as retail's does, where the leg left it on the seed's
`2092`. The camera's own copy of `ctx[+0xD]` is a pass behind either store, so
the step hands the `0x70` pin to the host (`BattleActionHost::camera_variant_pinned`)
and the leg passes the live byte to `BattleCamera::arm_module_follow`. PROT 0941's Steal
frames on other arms and keeps its own director.

The arrival is not a stop. The pass that reads the range metric at zero runs
`FUN_80050BB8(caster, victim)` thirty-two times, which steps the caster back off
the victim's body while their body pairs overlap, and puts the victim's saved pair
back at the arm's tail. The walk clip stays staged for that pass, so its root motion
steps once more before arm 2 stages the wind-up. Scythe Wind's recording reads
`(376, -502)`, `(-64, +127)` of push, `(+38, -50)` of walk: `(350, -425)`.

`capture_cameras::the_walk_in_arrives_and_stands_off_as_the_hosts_leg_does` holds
the leg against the walk-in arms of all nine bodies. The range poll answers "out of
reach" for up to three polls and `FUN_80050BB8` runs live in the module image. Each
hold keeps the arm with the caster on the walk clip `1`, the leg's
`CAPTURE_WALK_ENTRY`. The arrival pass leaves the arm with the caster's live pair
where `World::settle_capture_approach` puts it, pushed or not. Grade `disassembly`.

Rolling Flare (PROT 0950 `0x5A`) walks further out than the others. Its arm 0 stores
the caster's size class `0x34` (record `+0x1F`) and body radius `0x680` (`+0x58`
behind `+0x22C`), so the range poll stops the walk at `0x340` units, and arm 2 and the
finish store `8` / `0x100` and `0x25` / `0x4A0` as literals, not a saved copy
(`capture_approach_reach`, `rolling_flare_camera`). Melt Spray (PROT 0955 `0x6F`)
shares the walk and its arm 4 jumps straight to `0xFF` on the victim's settle
(`0x801F8664`), so a chain that only advances climbs a pass at a time through 250
phases that name no arm.

<a id="prot-0962-koru-charge-bodies"></a>

**0962's charge bodies** (`blade_breath_camera`, `thunder_needle_camera`,
`gigaton_press_camera`) share the walk-in: arms 0 and 1 turn the caster onto
the victim's body pair (`FUN_80019B28`, `+ 0x800`; arm 0 also turns the victim
back) and frame it through the action SM's case 6 every pass (`jal
0x801D5854` with `a1 = 6`). The port's approach leg holds the module while
the caster walks, so it makes that call on the body's behalf
(`capture_approach_follows`). Arm 2 cues the voice, stages the wind-up clip
and arms one `0xC`-frame shot on the victim's live pair: pitch `-0x20`, yaw
`0x500 - facing` for `0xA2`; pitch `0x20`, yaw `0x800 - facing` for the other
two; TR `(0, 0x400, 0x800)` for all three. From there:

- **`0xA2` Blade Breath** (`0x801F7AE4`): arm 3 drifts TR z `-s/2`, pitch
  `-s/8` and yaw `-s/4` every pass and waits for the caster's cursor `0x300`;
  its pass flushes the pool, seats four records on the victim, lands the
  `0x200` hit, colours the victim `0x3FF` and frames through case 8. Arm 4
  holds case 8 until the victim's `+0x1D9` reads `0` or `8`.
- **`0xA3` Thunder Needle** (`0x801F74A0`): TR z `+s` on arms 3 and 4; arm 3
  waits for cursor `0xF0` (three records on the victim, the hit, victim colour
  `0x3FF00000`), arm 4 for cursor `0x1C0`, then bumps the caster's `+0x1DC`.
  It calls no case 8. The caster's node holds its floor clip through phases
  2 to 4. Arm 4 also draws sixteen streaks (`FUN_801E1D98`,
  trail `0xC`) on every pass, ahead of its gate, while its word `0x801F89B0`
  (zeroed on arm 2, stepped by the frame step once a pass ahead of the ring,
  `0x801F796C..0x801F7978`) is under `0x41`: streak `i`
  stands on the ground at angle `(i << 8) + (w & 0xFF)` and radius `w`
  about the caster's live pair (each lane `table * w >> 7` off the sine and
  cosine views), a ring of lightning that widens and turns for 64 vsyncs
  (`thunder_needle_ring`; the hosts draw it beside the clip-tag ribbon).
  The host deals the ring on a pass's first tick, so the word steps there by
  the whole frame step: stepped one a tick, each ring stands `step - 1` short
  of retail's, its streaks draw fewer `rand()` words, and every later bolt's
  zigzag draws on a shifted stream (Koru's Thunder Needle film, arm 4 `.949`
  against `.876` stepped one a tick).
- **`0xA4` Gigaton Press** (`0x801F6D54`): arm 3 drifts TR z `+2s` and lifts
  the caster on `-sin(16 w) / 8` off a word stepped by the frame step, waiting
  for cursor `0x100`; its pass seats five records on the caster at the pass's
  jump height (`sh v0,0x36(s2)` at `0x801F70E0`, the records off `caster +
  0x34` at `0x801F70FC..0x801F7178`), only then grounds it (`sh zero` at
  `0x801F72AC`) and lands the hit. The strike comes late in the jump, where
  the height is below the floor, so the pillar and its disc stand that deep:
  stood on the floor instead, the disc lies edge-on under arm 4's low camera
  (`CaptureCamArm::spawn_caster_y`; Koru's Gigaton Press film, arm 4 `.887`
  against `.875` on the floor). The height is the passing pass's: the word steps by the whole
  frame step ahead of the cursor gate, so on a step-`4` pass the records stand
  on `w = 128 + 4` (`50` deep, a `--retail-parts` recording's pillar at
  `y = 50`), where the port's pass, handing over on its first tick, read
  `w = 129` (`12`) and stood the pillar's base `38` units high, which read as
  the floor covering it. Arm 4 shakes TR y by a word seeded `0x100`, its sign flipping
  a pass and the word falling `s d / 2`, until the victim settles: its playing
  clip `+0x1D9` on idle `0` or the down clip `8`, whatever its HP
  (`0x801F7440..0x801F7454`, and Blade Breath's arm 4 the same). The host
  feeds that rule (`capture_victim_settle`, `World::capture_victim_settled`),
  where the other capture bodies take a standing victim on `0` and a fallen
  one on `8`. Arm 3's
  pass also seats sixteen falling rocks after the five caster records and
  before the hit (`0x801F717C..0x801F7294`, `gigaton_press_debris`): point
  `i` on a ring of radius `0x400` round the victim's ground pair at angle
  `i << 8`, on the floor, unturned, each one of four records
  (`0x801F8588..0x801F866C`) by its own `rand() % 4`. The four differ only
  in their start height (`-0x500` to `-0xB00`) and in how long they fall, so
  which rock comes down where, and when, is the rand stream's. A retail RAM
  read on the arm's pass holds the BIOS seed (`0x80009010`) one draw ahead
  of the picks; the cast-sequence oracle's `--rand-at 0x70:3` holds the
  engine's stream on that word, and without it the engine's frames carry
  another fall pattern.

The hit lands on the arm's pass, mid-band (`CaptureCamArm::folds_hit` folds
the owed cast there), so the victim's reaction plays out under arm 4 as
retail's does.

<a id="prot-0960-neo-star-slash"></a>

**0960 Neo Star Slash** (`neo_star_slash_camera`, the Sim-Seru Gaza's `0xA6`)
frames the caster throughout: arm 0's `0xC`-frame shot at TR
`(0, 0x800, depth / 2)`, arm 2's low cut (pitch `0xC0`, TR z `3 depth`) with
seven records on the caster, arm 3's cut (pitch `0x60`, TR
`(0, 0x300, 3 depth / 4)`) that also hides every party seat (`+0x04 = 0`,
`+0x21C = 0xFF`), and arm 4's flush, white and red fades and the party shown
again. TR z drifts `+s/2` (arms 1, 2), `-s/2` (3), `+8s` (4, 5) and `+4s` (6).
Its one damage site is `FUN_801DD4B0(0x2C6, ...)` per live party seat at arm
6 (`0x801F7280`), not the `0x1C0` of the image's other body
(`capture_site_power`). Arm 5 seats two records on the caster, three on each
point of a ten-point
ring about it (`SpawnAnchor::CasterRing`: angle `(i << 12) / 10`, radius
`0x1000 / 3`) and three on every live party seat. Arm 4's pass freezes the
caster (`sb zero,0x21d(s4)` at `0x801F6F8C`, past its gate and the two fades):
a recording holds Gaza on cursor `288` at rate `0` through arms 5 and 6, the
`0xFF` arm, `0x71` and `0x50`, and the Done band's restore runs the clip on
from there on `0x51`. The band's close does not wait on a frozen caster, whose
clip cannot end (`World::close_caster_stages`). Grade `disassembly` + `capture`.
Arm 5's spawns all sit behind its countdown's expiry (`bgtz t0,0x801F74B0` at
`0x801F708C`), so they are seated on arm 6's first pass. Its two caster
records are radius-`0x800` cylinders textured off page `0x9` / `0x8A` (op `0x1F`
ORs texture mode `2` into `+0x9E`): `0x801F8D44` with word `0xC1000000`, which
keeps the dispatcher's winding test, and `0x801F8DA8` with `0xC9000000`,
which draws both sides ([renderer](../renderer/culling.md#the-field-pass-culls-back-faces)).

<a id="prot-0965-doomsday"></a>

**0965 Doomsday** (`doomsday_camera`, the evolved Cort's `0xB6`) is the
longest capture body, about 1900 vsyncs. Arm 0 stages Cort's clip `7` and
arms a `0x20`-frame shot behind it (pitch `0x100`, TR `(0, 0x200, 0x1800)`);
arms 2 and 3 pull out (pitch `-12d`, TR y `+192d`, TR z `-224d` a pass) while
arm 2 lifts Cort on `-sin(lift) / 2` and fades to white. Arm 3 flushes the
pool, stores the stage byte `3`, takes the backdrop off and hides the party
and Cort; arms 7..`0x0A` cut between the origin and Cort (TR z `0x4650`, the
`0x2C00` overhead, the `-0x1964` and `-0xA8C` reverse shots, the last
re-armed every pass over `0x20` frames), toggling the party and Cort hidden
and shown and the stage byte with them. Arm `0x0B` shows the party, lines it
up at half of the seat table `0x800775E0`'s x for the party count with
`z = 0` and heading `0x800` (`DOOMSDAY_LINE_UP_X`), and lands the `0x600`
sweep; the `0xFF` arm puts every seat back. The spawns are at the origin.
Arm 8 is the one arm whose stack still holds its cut when it spawns: its
two records and the ten its loop seats (`0x801F7EE4`) take the cut's trios,
the caster's negated pair `(-x, 0, -z)` and the angles `(-0x200, 0x800 -
facing, 0)`, not the origin, and the loop stores ring words into each part
it seats, `+0xB6 = 0x240 k`, `+0xB4 = 0x300 k` and the level
`+0x78 = 0x180 k` for `k = 1..10` (`0x801F73C4..0x801F73F8`,
`doomsday_ring_part_words`): ten nested rings. Arm 6's `0x801F7DF0` is
the other ring source: its program calls the stager `FUN_801F7B74` (op
`0x20`, arm 1) every twenty-four frames, and each call seats one
`0x801F7E0C` on it, a ring that widens off its own `+0xB4` / `+0xB6` rates
- the expanding rings behind arms 7 and 8 (`doomsday_stager_spawns`; a
retail state 120 vsyncs into arm 8 holds eight of them, `+0xB4`
stepped `0x300` apart). The tick stores `0xFF` on arm
`0x0C`'s pass (`DOOMSDAY_LAST_ARM`), so the phase does not walk past the
body's last arm.

## What outlives the body

Arm `0x0B`'s flush halts every module part, and the cast scene
ends on the pass after (the port drops it once every part is halted). What a `--retail-parts`
recording (`cort_evolved_card_pre_doomsday__B6`) still lists past arm `0x0C` is the battle
overlay's, not the module's: the party's hit flashes (`0x801F5484`, colour `0xC9000000`, level
`1024`, one on each lined-up member at `(296, -402, 195)`, `(-291, -324, 50)`, `(6, -359, 177)`)
seated on the pass arm `0x0B` rolls the damage, and three widening rings (`0x801F5EB0`, colour
`0xD9000000`) `21` vsyncs on. The port seats both in its effect-script scene on the same pass,
at the same points, and their programs ramp and halt where retail's do (the rings at level
`4608`, `33` vsyncs in). Retail's list keeps two of them linked after their halt to the end of
the recording: each sits on a node the flush freed (the flash at `0x800821A4` keeps the
flushed ring's `+0xB4` / `+0xB6`, `7872` / `5904`) and the probe's walk lists it twice a vsync,
so the halt's unlink frees one link and the walk still reaches it, halted at level `4608`
(its tick goes to the halt handler at `0x80023040`; whether that links anything is not traced).
Grade `capture`; the double link is inference from the doubled listing. Doomsday's Done band
costs `531..538` on nine `0x51` frames where the engine prices `484..493`, and those nodes
outlive that stretch, so they are not its cause.

Three arms spawn their fade through one call site, `0x801F7624`, laid out
in arm `0x0A`. Arm `0x0A` falls into it with its own words (kind `1`, a
`0x20`-frame white rise after a `0x20` delay, held); arm 2 stores kind `1`,
`0x40` frames, no delay, held, and jumps to `0x801F7620`; arm 6 stores
kind `2` (subtractive), `0x20` frames after a `0xE0` delay, held, and jumps
to `0x801F7624` - the fade to black that closes arm 7, `0xE0` vsyncs into
its `0x100`. The presentation decoder
([`cast_presentation`](../../../crates/overlay-images/src/cast_presentation.rs))
places a site in every arm laid out over it or jumping into its straight
block, and follows such a forward `j` when it folds the template, so each
arm spawns its own fade.

The rest of the measured set carries its gate as a countdown table with no camera arms
(`cast_module_camera::capture_countdown`: per arm, the drain form and the
re-arm store): PROT 0940's `0x50` / `0xAE`, 0941's `0x51` and `0xB9`, 0943's
`0x40` and `0xB5`, 0944's `0x53`, 0950's `0x5A` and `0xAB`, and 0956's `0x71`.
Dividing each seed by the capture's per-tick drain reproduces the
[measured dwells](timing.md#capture-class-walks) arm for arm. PROT 0962's `0xA2` /
`0xA3` / `0xA4` drain no module word: their gates are the caster's cursor and
the victim's settle, which their directors carry.
