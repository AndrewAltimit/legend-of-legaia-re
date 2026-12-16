# Module notes: Aluru, Slippery, the flute and summon holds

Part of [cast modules](../cast-module.md): PROT 0916, 0920 and 0925, summon countdown holds, the side-band poll arm and the 0918 / 0922 / 0927 directors.

## PROT 0916 (Aluru)

<a id="prot-0916-aluru"></a>

The blast lands as a horizontal beam of light: four full-width `0x3B`
`POLY_G4` drawn inline by the tick (`0x801F7E74..0x801F8548`), a white core
line at `y = 0x70` with a green-tinted band above and below it and a yellow
one either side, all four under ABR 1 (a `SetDrawMode` of tpage `0x3F`
linked after them at the same entry, the framing depth `ctx[+0x6D0] >> 3`).
Arm `0x11` draws them once at rest on the pass its `ctx[+0x6D8]` drain runs
out; arms `0x12` and `0x13` grow that word by `rate * speed` a pass and draw
them every pass spread by `(i16)ctx[+0x6D8] / 24` rows, until it passes
`192 * speed` (`capture`: arm `0x12` 35 vsyncs, `0x13` 160).
The entry puts the victim in front of the light: it stands nearer than the framing
depth and draws after the bands, a dark figure in the glow. The port tests the bands at
that entry's depth (`cast_aluru::aluru_band_prims_linked`); drawn over the finished
scene they washed the victim out (arm `0x12` `.972`, arm `0x13` `.969` on the `0x8E`
film).

Arm `0` draws the module's verdict into `0x801F9010` (`0` kills): `rand() %
(0x11 - level) < 8` kills, where `level` is the caster's level for the spell;
a scripted fight (`ctx[+0x287]`) against a record with `+0x20` set skips the
draw and never kills, unless the victim carries `+0x16E` bit `4`. A kill
trains the spell on the same pass: the arm adds `0xC` to the caster's XP word
for the cast spell (`+0x5D0` off `0x80084140`, `0x801F6E7C..0x801F6E88`; the
slot the `+0x13D` search found, `0x20` when it found none) unless the
special-battle word `_DAT_8007BAC0` is up. The kill waives the fold, so this is
the cast's whole gain, and on an unlearned spell it is what the level check at
`0x36` levels on, raising the "magic level increased" banner. The kill
path zeroes the victim's HP on arm `0x11`'s pass (`0x801F7E14`), breaks it up
through arm `0x13` (`+0x1BA += 2 * frame * scalar` on the victim,
`0x801F81AC`) and stores `0xFF` as that arm ends, raising banner element
`0x5B` (`FUN_801D8DE8(0x5B, 0)` at `0x801F87BC`, `ctx[+0x18] = 0x5B`). Its
line is composed on arm `0x11`'s kill pass: the victim's name `+0x1BC` and the
overlay string at `0x801F8FEC` into `0x801F9014` (`FUN_8003CA78` /
`FUN_8003CAC4` at `0x801F7E54` / `0x801F7E64`), with `0x800774AC` pointed at
it, which is the "has been annihilated" window a retail Done band shows under
the magic-level banner; the same pass adds one to the caster's record `+0x9C`
(`0x801F7E48..0x801F7E58`). Both are ported
([instant kills](notes-directors.md#instant-kills-records-and-result-lines)). The damage path rolls `FUN_801DD0AC(0x12, 7, victim)` as arm `0x12`
leaves for `0x13` (`0x801F85A8`), steps on to arm `0x14` and stores `0xFF`
once the victim has settled.

**Arm 14 backs the creature off.** The arm's pass writes `-16` straight into the
creature's running clip entry (`lw v0,-0x6CA8(v0)` / `lw v1,0x50(v0)` / `sh
v0,0xc(v1)` at `0x801F7994..0x801F79A8`), beside its fade spawn and the `scalar * 55`
countdown; the disc's speed is `0`. A negative root speed steps every pass with no
range test (`bltz` at `0x80047D3C`), so from arm 15 on the creature walks back along
its facing. A `--watch` of its `+0x38` on the `0x8E` film reads only the anim tick's
root-motion store (`0x80047DC0`), `-24` a step-`3` pass, `z` `-2307` to `-3075` over
arms 15..18. `World::apply_aluru_seat_writes` makes the store. Grade `disassembly` +
`capture`.

Port: `cast_module_camera::aluru_direct` carries the whole chain
(`ModuleProfile::director_body`, hit arm `0x12`): the gates on the band word,
every shot and the arms 5 / 6 yaw drift, the captions, the spawn calls of arms
3, 4, 9 and 14, the creature's assembly (`+0x1BA` stored `0x800` on arm 4,
drained to `0x400` and `0`) and the band spread. `World::draw_aluru_verdict`
draws the verdict once per cast on the world's `rand()` stream (the Nighto
skip rule), `World::apply_summon_body_writes` makes the kill path's HP and
colour-word stores and waives the fold, and `World::aluru_band_draw` hands
the spread to `legaia_render_kernels::cast_aluru` in both hosts' screen
layers.

**Arm 4 holds the band in `0x35`.** Arm 3's countdown is the band word itself: the pass
that hears the drive idle stores `ctx[+0x6D8] = scalar * 20` (`0x801F703C`), and arm 4
drains it by `step * scalar` (`0x801F7058..0x801F7064`) on top of the action SM's own
`step` a pass. `0x35` re-reads the word after the stager call and leaves only once it is
negative, so retail runs arms 3 and 4 in `0x35` and enters `0x36` on the pass arm 5
opens (`160`, `133`, .. `25`, then `-2` at step `3` on the `0x8E` film). With
the countdown on the director alone, the SM's word stands at `0` from arm 3 on and the
band leaves for `0x36` on arm 4's first pass, which also puts arm 4 under another key than
the recording's: on the recording's own steps it runs a vsync a pass where retail runs
step `3`, and its white flare (`0x801F8B3C`) stops at level `4096` where retail's last
pass lands `4864` and draws on. PROT 0916 shares the word
(`BAND_WORD_MODULES`, [the band word](camera.md#summon-band-camera)), and arm 5 reads `.979` against
`.662` on the director's countdown on `--retail-steps --rand-track`, the film `.978` against `.930` (plain `.965` against
`.942`). Grade `disassembly` + `capture`.

The wash over the blast is a held fade arm 15 parks at `ctx[+0x102C]`
(`0x801F7BC4..0x801F7C24`). Arms `0x12` and `0x13` share their tail, and its end sits
behind `word > 3 * scalar << 6` (`slt` at `0x801F86AC`): the kill of the parked fade
and the `0x1E`-frame white fall that replaces it run only on arm `0x13`'s last pass.
Arm 15's pass also ends the three arm-14 records through their handles
(`0x801F7B24..0x801F7B64`) and hides the creature. Arm `0x11`'s pass puts the victim on
rate `1` and the flat `0xC8` tint (the grey silhouette), turned to the creature's facing
plus `0x800`, and arms `0x12` / `0x13` hold that while its clip is `0`; the damage path
leaves it on rate `2`, impact `2`, `+0x21C = 0` beside its roll, and arm `0xFF` hides
the victim (`World::apply_aluru_seat_writes`). The victim the summon band hid comes back
before that: arm 4's pass drops its `+0x21C` (`sb zero,0x21c(s3)` at `0x801F71E0`, `s3`
the caster's `+0x1DD` seat) and arm 7's pass stores the neutral word
(`0x801F74C0..0x801F74D0`), so the far shots of arms 13 and 14 hold it in frame.

**The assembly.** Arm 4's pass seats the creature (`jal 0x801F19EC` at
`0x801F7074`) and then dresses it: colour word `+0x04 = 0x3FFFFFFF`, blend
`+0x0C = 0x1000` and `+0x21C = 0xFF` (`0x801F70AC..0x801F7134`), so every lane
stands at `0x3FF` and the tint pass draws the shards white, and its node's
deformation byte `+0x6D = 1` (`sb t3,0x6d(v0)` at `0x801F71B8`, `t3` the `1`
the prologue spills to `sp+0x3C`). The same pass writes that row of the table
`0x8007BE60` (`0x801F71BC..0x801F71D8`): offset `(0, 0, 0)`, `+6 = -0x800`,
flags `0xC`, the view-Y sweep with shrink PROT 0912 re-forms Freed under, its
front starting twice as far down
([renderer](../renderer.md#the-shatter-renderer-fun_80029888--fun_80029dd8)). As
`+0x1BA` drains through arms 5 and 6 the creature comes together from the floor
up instead of spinning in from every side, and arm 6's exit drops `+0x21C`
(`sb zero,0x21c(s2)` at `0x801F7430`), which hands the white word back to the
tint ease. The engine's host seats the creature's mesh when it has bound it,
which can be after arm 4's pass, so the port lands the stores on the first pass
of arms 4..6 the seat exists on (`World::apply_aluru_seat_writes`); ahead of
the seat the installer's reset would undo them. Measured on
`party_basic_attack_vs_gobu_gobu` `0x8E`: arms 5 and 6 read `.684` / `.682`
with the default row (the shards strewn over the screen) and `.701` / `.731`
with row 1. The white past the colour word's doubling is the creature's own
palette: arm 4's four spawn records (`0x801F8F4C..0x801F8FC4`) are mode-3 CLUT
cyclers over `(0..0x50, 486)` with saturation `-181` and value `+181` (retail
`parts.csv`), and a retail RAM / VRAM read on arm 5 holds that row near white
(`(208..248)` grey ramps where arm 6's end reads `(104..152)`). Row `486` is
the creature's because the seat installer always uploads its pool into battle
texture slot 2 (`li a3,0x2` in `jal 0x80055468`'s delay slot, `0x801F1D14`;
[summon-readef](../../formats/summon-readef.md#actor-record-slot-last-streamed-slot-of-a-group)).
The port seated the creature in the first slot past the monsters', so the
cyclers whitened an empty row; seated in slot 2, arms 5 and 6 read `.753` /
`.811`.

The kill path's arm `0x11` pass rewrites that row as offset `(0, 0, -0x200)`
with the same front and flags and points the victim's node at it
(`0x801F7DD8..0x801F7E0C`), so the victim arm `0x13` breaks up comes apart from
the floor up as well.

Not carried: the kill tallies in the character record and banner `0x5B`; the arm `0x14` framing focuses the
victim's seat rather than its `+0x3C` / `+0x40` pair; arm `0xFF`'s hide on a living
victim, whose way back is not read.

## PROT 0920 (Slippery)

<a id="prot-0920-slippery"></a>

Deadly Rain is the module's per-frame routine `0x801F7B88`
([SCUS calls into slot B at one VA (PROT 0920)](anatomy.md#scus-calls-into-slot-b-at-one-va-prot-0920)) plus the tick that
sets its words. The tick's arms are countdown gates on `0x801F8440` (drained
`rate * speed` a pass) with camera writes; arm `0` sets the colour word
`0x801F8444 = 0x808080` and frees the `0x400` records, arm `5`'s exit seeds
the budget `_DAT_8007BDC0 = 0x204`, arm `6` drains it by `2 * rate` a pass
(`0x801F70CC`) and pins it at `4` on its exit, arm `9` steps the colour
towards red once a vsync and pins `0xFF4040` on its exit, where the damage
lands on every living monster, and the `0xFF` arm clears the budget.

On each call the routine:

1. gives every free record a `rand()` whose remainder by the budget must be
   zero to seed it - `x`, `z` in `0x600 - rand() % 0xC00`, `y` in
   `-0x400 - rand() % 0x400`, length `0x100 + rand() % 0x80` - so the budget
   is the spawn odds, `1` in `0x204` falling to `1` in `4`;
2. drifts every live record against the creature's facing by
   `(trig * 4 rate) >> 12` and drops it `rate << 6`;
3. frees a record whose `y` turns positive and, while fewer than `16` have
   this call, projects it on the ground and spawns a splash from the module
   record `0x801F81F0` where `IR3 > 0x100` and its `SX` or `SY` is on screen;
4. draws every other record as an additive `0x53` `LINE_G2` from its
   projection to the projection of the point `2 len / 3` higher and upwind,
   the head in the colour word scaled by `0x100 - min(IR3 + IR3', 0x8000) /
   128`, the tail black, linked at its depth with a `SetDrawMode` of ABR 1.

The `RTPS` calls run on the GTE state the battle draw tick leaves: the
camera rotation scaled by the battle world scale `4` and
`TR = tr + (R * stored_focus) >> 12` (`capture`: the control registers at
the routine's entry reproduce exactly).

Port: `cast_module_camera::slippery_direct` carries the whole phase chain
(`ModuleProfile::director_body`), so the band lasts as long as retail's and
the outcome lands at arm `9`'s exit; `CastFxState::slippery_rain_words` writes the
budget and colour words around it; `World::step_module_rain` makes the call
once a battle frame through `legaia_render_kernels::cast_rain` on the world's
`rand()` stream, at that frame's step; both hosts draw `World::module_rain_lines` through
`engine-screens`. The call is the draw tick's, latched once a frame by `ctx[+0x272]`
(`0x80048104..0x800481B0`), and its rate is the step: the arm runs at step `4`, so a
call per vsync at rate `1` fell each drop a quarter as far and rolled its spawns four
times as often, and the storm stood about four times as dense as retail's. On retail's
cadence a module pass is `step` one-vsync ticks, and the call is the last one's: the draw
tick runs behind the module's whole pass, so the routine reads the budget the pass left
(arm 6's `2 * step` drain is the spawn odds) and the pass that seeds it already rains. A
`0x92` recording draws `1033` words on the frame that leaves arm 5 and `1031`, `1025`,
`1024` on the next three, one roll a free record and four words a seeded drop; called on
every tick the port drew about `4100`. With the one call the plain film holds retail's
words through arm 9. Grade `capture`. Arm `3`'s exit
prints the spell name at the label's place and arm `5`'s exit the attack name over it
(`0x801F6E08..0x801F6E94`, `0x801F6F70..0x801F6FC0`). Arm `8`'s exit frames the cast's target off the creature's
target byte `+0x1DD` (the caster's, copied by the installer at
`0x801F1D98..0x801F1DB8`): Slippery's own group code frames the monster row's
centre through `FUN_801DCEAC` with its extent doubled into TR z
(`0x801F7564..0x801F7590`). Arm `9`'s exit, past the hit, tints every struck monster magenta (`+0x04 =
0x3FF003FF`, `+0x0C = 0x1000`) and seats the two purple rings `0x801F8344` / `0x801F8398`
and the burst `0x801F83EC` on the camera focus, on the creature's angle trio
(`0x801F7910..0x801F79E8`, `World::slippery_hit_exit`); its purple flash is the
presentation decoder's. Without the rings arm 10 read `.830` frame by frame, `.900`
with them. Arm `9`'s hit loop also turns each struck seat to the camera's focus
point ([struck seats' facing](notes-seru.md#a-strike-turns-the-seat-it-hits)), and arm `10`
holds, its countdown spent, until every monster is idle or faded
(`0x801F7A90..0x801F7B1C`, `slippery_direct`). Not carried: the breath parts and
fades. Arm `6` builds the storm under the stage byte `2` that hides the backdrop:
every fourth pass one of the four cloud records `0x801F8244..0x801F8304`, `rand() % 4`,
stands a quarter of the trig table behind the creature at `y = -0x280`, and the arm's exit
halts them all (`World::slippery_storm_clouds`). The exit is the arm's opening test: the
pass's whole drain is subtracted and `bgtz` at `0x801F70D8` either holds on to the spawn
counter (`0x801F7194..`) or takes the halting loop (`0x801F715C..0x801F7184`), so a pass
that leaves seats no cloud. The port's pass runs `delta` one-vsync ticks and can leave on
any of them, so the halt runs on the leaving tick and the first tick seats only when the
whole pass holds: retail's part list holds no cloud a frame into arm 7. The clouds are
bank-3 quads ([effect VM](../effect-vm.md#the-sprite-arms-draw)). The splashes are default-arm rings
(`+0x9E = 1`, ten columns, radius `16` and height `32` growing at `+0xC0` / `+0xC2`) in the
rain colour, which the routine writes into the record before each spawn; it then stores
the landing point's `min(IR3, 0x2000) >> 1` into the part's `+0x78`, so a splash starts on
its depth cue and its `LEVEL_RATE` fades it from there. The routine runs in the draw tick,
behind the frame's part walk, so a splash takes only the seater's run on the frame it lands
and its first part tick a frame later (`SummonPartRuntime::after_walk`); stepped on its
spawn frame it stood one stage larger and fainter than retail's. A storm holds up to `64` live at
once on both sides. Each streak
is depth-tested at the entry it links at (`rain_line_prims`), so the creature covers the ones
behind it. The call follows everything the module's pass does, the hit's roll included
(`World::run_due_module_rain`): with the rain's draws ahead of the roll the `0x92` film hit for
`792` where retail hits for `717`.

Arm 10 of the `0x92` film stays near `.977` with the words, the damage and the camera on retail's. Its recording
lacks every streak whose head is right of its tail. PCSX-Redux's software `drawSoftwareLineShade`
overwrites one end's colour with the other's when `dx < 0`, so such a line takes the tail's black at
both ends and adds nothing. The routine has no such test, so the port keeps those streaks.
Grade `capture`, with the emulator's source for the cause. Slippery's seat arm stores
only a height (`+0x36 = -(scalar << 8)`, `0x801F6D18..0x801F6D28`) and a clip
bump, so the creature hangs over the caster where `FUN_801F19EC` leaves it.

## PROT 0925 (the Spikefish flute)

<a id="prot-0925-the-spikefish-flute-flees-or-skips-the-round"></a>

Arm 8 of `FUN_801F6A00` carries the outcome. With the no-escape byte
`ctx[+0x287]` clear it stages the party's flee (the run band's staging:
members walk off at facing `0x800`, the group re-centred on `(0, 0x400)`; where
the run band halves `x` and quarters `z` by arithmetic shift, rounding down,
the flute divides toward zero, `0x801F7480..0x801F74B4`), the
reverse-angle camera (`0x801F78C8`, armed after the arm's own far shot and so the one
that stands), the escape line and the plaque's exit (`FUN_801D8DE8(0x43, 0)` /
`(0x44, 1)`, `0x801F7900..0x801F7910`), live HP floored at `1`, and stores `ctx[7] = 0x65` with
`ctx[+0x6D8] = 0x3C` and the escape outcome, so the action SM leaves the
summon band for the run band's wait and then the escape teardown. It also halts
the creature's node, its shards with it (`0x801F799C..0x801F79B0`). The
flee also writes the eye trio after its camera call (`0x801F7924..0x801F7950`), so the shot
opens from that eye (`BattleCamera::pull_flute_flee_eye`). On a
scripted fight none of that runs, except the arm's **round tail**, which runs
on every fight (`0x801F79B4..0x801F7A88`):

- every living party seat bumps the turn cursor `ctx[+0x1A]`, and a seat
  still due an Item turn has the item refunded (`FUN_800421D4`);
- the cursor is then decremented once, and seats `0..2` have their initiative
  key `+0x16C` zeroed.

The cursor moves by the living party, not by the members who still had a
turn. Cast early in a round of a scripted fight, the flute pushes the cursor
past the monsters still due to act: the round ends before they move, and the
next round's picker (`FUN_801DABA4`, run at the round top before the
round-end check in state `0x5A`) chooses their action afresh. A boss's charged
move chosen the round before (an evolved Cort's Final Crisis) is lost that
way, and Koru's four-turn strip counts a round in which Koru never acted. That
is retail behaviour and the port reproduces it:
`cast_module_ticks::spikefish_round_tail`, `World::spikefish_outcome`, and
the action SM's write-back carries the module's cursor and flee stores over
its own context (`World::step_battle`).

## Summon countdown holds

<a id="summon-countdown-holds"></a>

PROT 0918 (Kemaro), 0919 (Spoon), 0922 (Puera), 0924 (Ultimate Rave), 0925
(the Spikefish flute) and 0927 (Juggernaut) each keep one countdown word in
their own image and open most arms on it: drain, store, return busy while it
is positive, and on the tick it is not run the arm's writes, re-arm the word
and advance. Their tick bodies are ported; the holds are
`cast_module_camera::summon_holds`, one table per module, run as a director
ahead of the body. 0919's and 0924's carry the body's camera, captions and spawns
(`spoon_direct`, `ultimate_rave_direct`). 0925's adds the body's
camera writes (`spikefish_direct`), all literal: arm 0 cuts to pitch `0`,
TR `(0, 0x500, 0x300)`; arm 3 drifts TR y `-2` and TR z `+8` a frame step;
arm 5 drifts TR y `+12`, TR z `+8`, yaw `+8` and pitch `-1` a step and
cuts to pitch `0x80`, TR `(0, 0x1400, 0x4000)` on its pass; arms 6 and 8
re-arm a `0x40`- and a `0x20`-frame tween to TR `(0, 0x2400, 0x2400)` and
`(0, 0x2400, 0x4E20)` on every pass ahead of their gates. Every shot's
focus is the stage origin. 0918, 0922 and 0927 have
full directors over the same tables ([below](#prot-0918-0922-and-0927-directors)).
Each module's profile paces the band, so `0x36` lasts as long as the module.

PROT 0925's records wait for their arms: arm 4's pass seats the ring emitter
`0x801F7D3C` on the creature and arm 6's halts it (handle `0x801F801C`), arm 6's
seats the ray part `0x801F7F2C`, arm 7's the five shells `0x801F7DB0..0x801F7EE0`,
and arm 8's flushes the pool. Every ring but the first is seated with an earlier
one behind the emitter, so the part walk reaches it on that frame and it first
shows one step along (level `0x1000 - 0x80 * step`). The creature's stores are
`World::apply_spikefish_writes`: the seat's colour word `0x3FFFFFFF` and node
scale `0x300`, arm 5's `+0x72 += 10 * step`, arm 6's freeze (`+0x21D = 0`) with
the red tint state `+0x21C = 3`. Seating the record set at the band's entry
draws every additive shell over the whole cast, which is a white frame.

Arm 5's grow sits ahead of its countdown test (`0x801F7018..0x801F7030`, `bgtz`
at `0x801F7044`), so the pass that leaves the arm grows by its whole step too.
The port's one-vsync ticks stop on the tick that hands over, so that tick grows
its pass's owed ticks with it (`module_cam.countdown.1`). Grown only to the
handing-over tick, the blowfish stood up to 30 units of scale short of retail's
through arms 6 to 8 (the recording's leaving pass runs at step 4), and every
edge of it drew off retail's. With the whole pass, `item_spikefish_flute` scores
strict `exact` .9933 and its Gobu Gobu twin .9950.

PROT 0924's finale is a one-in-128 kill. Arm 0 draws `rand()`
(`0x801F6B0C`) and raises the word `0x801F7C4C` only when the low seven bits
are zero; arm 2 picks its cue off the word (`0x189` on the kill path, `0x18A`
otherwise), arm 9 puts up the module's own "Ultimate Rave" title off the
kill path, and arm 10 - head-table word 10, `0x801F75A8` - zeroes the
victim's HP and stages its knockdown only on it (`beq a0,zero` at
`0x801F7664`, the store at `0x801F76A0`). The port draws the verdict at the
arming seam - the module's first tick - from the world `rand()` stream
(`World::ultimate_rave_verdict` over `ultimate_rave_kill_verdict`), raises
the cue it picks (`ultimate_rave_cue`) there, and lands the kill on arm 10's
pass. The head-cue census reads `0x189` for 0924 because the scan takes the
kill path's literal; a missed roll plays `0x18A`.

Its exit is three stores. Arm 10's pass clips the creature at the floor
(`sh v0,0x42(v1)` at `0x801F7668`) and arm 11 sinks it through, `+0x36 += 4 * step`. Past
arm 11's countdown (`bgtz` at `0x801F77C8`) the module clears the stage byte
`ctx[+0x278]`, closes the caption and zeroes the yaw counter `ctx[+0x6DA]`
(`0x801F77E0..0x801F77E8`), so the backdrop stays black until the creature is gone and
the Done band frames the caster from yaw `0`.

Both flutes keep the Item category while they cast: the seed arm swaps the queue head
for the spell id ([the summon override](../battle-action/inner-dispatch.md#the-item-arms-summon-override)),
so a HUD that reads module captions for category `2` alone shows none of theirs.

| PROT | word | drain | gate shapes beyond the plain countdown |
|---|---|---|---|
| 0918 | `0x801F92E4` | `scalar * step` | arm 6 counts the creature record's `+0x72` up `4 * scalar` a frame to `0x1000`; arm 17 has no gate |
| 0919 | `0x801F8E5C` | `scalar * step` | arm 1 drains with no gate |
| 0922 | `0x801FA0B8` | `scalar * step`, positive words only | arm 8 walks the creature's clip frame `+0x68` back from `0x1D0` while it drains; arm 24 waits for every monster seat to settle |
| 0924 | `0x801F7C48` | `step` | arm 1 drains with no gate |
| 0925 | `0x801F800C` | `step` | none |
| 0927 | `0x801F9C8C` | `step` | none |

The arms that store a literal phase are the tick bodies': PROT 0927's arm 2
stores `0x0B` and its arm 21 steps by two (arms 3..10 and 22 are never
reached), PROT 0922's arm 20 steps by two, PROT 0918's arm `0x13` stores
`0xFF`, and the terminal arms (0922's 24, 0924's 11, 0925's 9, 0927's 28) end
the module without advancing. The stream waits every module opens with
(`ctx[+0x276]`, `FUN_8003F2B8(1)`) pass at once: the engine's creature is
resident.

Measured against the cast-sequence oracle's retail captures (`0x90`, `0x94`,
`0x99` on seat 3), every arm retail runs at a frame step of `1` to `3`
matches the table within a battle frame. Arms retail runs at step `4` read
up to twice their countdown in vsyncs: a frame that takes longer than four
vsyncs still drains four vsyncs' worth, so those arms carry the lag of a
scene the hardware cannot draw at speed, and the port keeps the countdown.

## The side-band poll arm

<a id="the-side-band-poll-arm"></a>

Every summon image `0903..=0934` reads the side-band applier stage
`ctx[+0x276]` once (`lbu v0,0x276(..)`, then `bne v0,zero` to the busy
return) and, once it reads zero, issues its creature seek
`FUN_8003EAE4(0, n)` and moves on. The arm that holds the read, from each
image's phase switch (a `beq` on the register holding `1` counted as phase
`1`):

| Arm | Modules |
|---|---|
| 1 | 0904, 0909, 0910, 0911, 0912, 0913, 0916, 0917, 0919, 0920, 0921, 0922, 0923, 0925, 0927, 0928, 0929, 0933 |
| 2 | 0903, 0905, 0906, 0907, 0908, 0914, 0915, 0918, 0930, 0931, 0932, 0934 |

(0924 has no dump; 0926 is the null image.) PROT 0923's arm 1 drains its countdown
`0x801FA4F8` ahead of the poll (`0x801F6BEC..0x801F6C2C`) and seeks `FUN_8003EAE4(0, 0xD)` after it, so
the word keeps draining while the byte holds the arm: `gilium_summon_mid_cast` stands on arm 1 with the
word at `456`, `56` under the `0x200` arm 0 stored. In retail the byte is up from
state `0x32` until the applier has read the cast's last slot, about `30`
vsyncs a slot ([cast-sequence oracle](../../tooling/cast-sequence-oracle.md#waits-the-engine-does-not-run)),
so the arm holds for whatever of that the band head did not cover. The
engine's side-band is resident, but the byte is up for the reads' CD time
(`World::tick_sideband_token`, `sideband_token_vsyncs`), and
`cast_module_camera::sideband_wait_arm` names the arm: the band holds a director
there while the byte is up. The poll holds the arm's way out, not what runs ahead of it: PROT 0917's arm 1 finishes its rise first, PROT 0919's drifts while its word runs, and PROT 0920's arm 1 pushes TR z out by `p` every pass before it reads the byte. The band keeps a held pass's drift and nudge both; it kept only the drift, so Slippery's camera fell `p` behind for every pass the read held it. The summon-camera differential holds the byte up for the first three passes of every image's poll arm. Among the
corpus's summon states only `jedo_summon_mid_cast` sits in a poll arm with the
byte still up (`8`, one pass into the sustain).

## PROT 0918, 0922 and 0927 directors

<a id="prot-0918-0922-and-0927-directors"></a>

Gola Gola's arm `0xD` exit shot reads the yaw global back after the pass's own
drift (`0x801F74F0..0x801F74FC`, the read at `0x801F7630`), so its yaw gap is
zero and the drift of arm `0xE` runs on it (`gola_gola_direct`).

Kemaro (`0x90`), Puera (`0x94`) and Juggernaut (`0x99`) run a director
over their hold tables that carries every camera write of the body, read off
each image's own disassembly: the `FUN_801D829C` cuts on the arms' passes,
and the drifts the arms add to the camera globals (pitch / yaw `0x8007B790`
/ `0x8007B792`, TR `0x800840B8..C0`) on every pass, held or not - Puera's
only while its countdown is still positive, since its drifts sit past the
`blez`. Ports: `cast_module_camera::kemaro_direct`, `puera_direct`,
`juggernaut_direct`. Kemaro's arm 4 drifts only while its drained countdown
stays above `scalar << 5`, tested once a pass on the whole pass's drain, so the pass
that crosses drifts none of its frames; tested per tick it drifted three of four
(pitch `3970`, TR z `4316` against retail's `3976`, `4348`). Juggernaut's cuts and drifts are PROT 0966's one for one
(the Evil Seru Magic body is the same choreography, numbered differently).

Each director reports its spawn calls, so the records are seated on the arm
that makes the call rather than all at once on the stager's first tick.
Every anchor is a literal stack trio or a seat: Puera's arm 13 seats two
rings and its arm 18 a standing ring of 23, each point off the trig table the
arm indexes. The fades are the presentation hook's, decoded off the image
([Presentation calls](port-presentation.md)); the captions are the arms' own
(`ModuleCaption::ModuleString` prints the string at the head of 0927's
image, its attack name).

Beside the directors an engine-side pass applies each arm's seat writes
(`World::apply_kemaro_writes`, `apply_puera_writes`, `apply_juggernaut_writes`):

| PROT | Writes |
|---|---|
| 0918 | the victim's flinch on arm 15's pass, the one reaction of the cast: arm `0x12`'s hit stages none, and arm `0x13` drops it to clip `0` at rate `8` and fades it if dead; the victim moved to `(0, -0x800)` and back, hidden and re-shown; the creature's spin as it grows (`facing = +0x72 * 6`), its landing at `z = 0x400`; `ctx[+0x278] = 2` on arm 4, `3` on arm 16 |
| 0922 | the monsters re-formed at half their alternate-family seats and restored on arm 24; the creature's sink, its ring pose `(0, -0x1100, -0x1100)` and rise; the part halts each arm makes by handle; arm 18's ring re-seated as the crystals on arm 19's pass and dropped by arm 20 ([below](#puera-crystals)); `ctx[+0x278]` `0` / `2` / `0` on arms 0 / 11 / 12, `3` from the stager, which only its parts' op-`0x20` calls reach, and `0` with `ctx[+0x27A]` on arm 23's pass, which puts the stage back under arm 24 |
| 0927 | `ctx[+0x278] = 3` and the backdrop pair dropped on arm 0; the monster row re-formed off `0x80077628` at half scale and half node radius (`+0x72`, `+0x58`, which its ground shadow reads) and restored; party and monsters hidden and re-shown; the creature's clips and rates; its emergence clipped by object-effect row 1 (`+0x42 = 2`); the pool flushes of arms 26 / 27; its stager run off the parts' calls (spawn arms, the salmon fades, the shake word `0x801F9C90` the epilogue runs down on TR y, and arm 4's sweep, which lands the outcome) |

0927's epilogue copies the first of arm 23's fourteen kept handles over the other
thirteen on every pass, held or not (`+0x14..+0x1B`, `0x801F832C..0x801F8570`): the
first record's program carries the point, and the rings and the ray fan of arms 24..26
stand on it (`World::juggernaut_ride_lead`, records `JUGGERNAUT_ARM23_LEAD` and
`JUGGERNAUT_ARM23_RIDERS`). PROT 0966 keeps the same copy at `0x801F8AF0..0x801F8D30`
(`World::evil_seru_ride_lead`, records `EVIL_SERU_ARM23_LEAD` and
`EVIL_SERU_ARM23_RIDERS`), until arm 26 flushes the pool and zeroes the lead's handle.

0927's clip stores of arms 19 and 24 are bare (`sb v0,0x1da(s3)` at
`0x801F7524` and `0x801F7AD4`, no `+0x1DC` bump), so they commit at the
playing clip's natural end, as on the other
[clip-gated creatures](../battle-actor-rendering.md#one-staged-anim-channel-actor0x1da):
arm 23 commits clip `4` at rate `2` and the head holds it through arm 24,
not clip `5`'s lunge toward the camera.

`ctx[+0x278]` bit 0 with the stage ambient on its floor also takes the
ground grid off the screen
([battle-stage-camera.md](../battle-stage-camera/background.md#near-colour-and-depth-cue)),
which is the black stage of Juggernaut's summoning.

**Puera's clips.** Arm 5 stages clip `1` bare at rate `8`
(`0x801F6EE4`); arm 7 parks it at cursor `0x1D0` at rate `0`, every pass once
the cursor reads `0x1C0` or more (`0x801F7070..0x801F7114`); arm 8 walks the
cursor back a frame product a pass and leaves clip `2` with the bump at rate
`8` (`0x801F7180..0x801F719C`); arm 9 bumps clip `3`, arm 10 stores `4` bare
and arm 18 bumps `5` (`0x801F8000`). Port: `cast_module_camera::puera_direct`.

Kemaro's arm 8 lifts and lands the creature as its word drains: height
`-(6w + sin(4w) / 4)` while the word `w` is at or under `scalar << 6`
(`0x801F7640..0x801F7674`), then `z = 0x400`, facing `0x800` and pitch
`+0x44 = (w << 4) & 0xFFF` under `scalar << 5` (`0x801F7690..0x801F76A8`), height
and pitch `0` on the pass (`World::apply_kemaro_writes`).

Kemaro's arm 9 restarts the appear clip as it stages the next. Its exit bumps
the staged byte bare and zeroes the node's cursor beside it (`sb v0,0x1da(s3)`
at `0x801F782C`, `sh zero,0x68(v1)` at `0x801F7830`, no `+0x1DC` bump), so clip
`0` plays through once more from its first frame and clip `1` commits at that
cycle's end: the `0x90` recording's creature row reads cursor `432`, then `16`
on the exit's frame with `+0x1D9` still `0` through the whole of arm 10. With
the stage alone the appear clip ran out two frames later and clip `1` cut in
under arm 10's shot (`.943` on the film, `.999` with the cursor store, on its
own steps and on retail's). Port: `kemaro_direct`
(`ModuleCamState::creature_seek`). Grade `disassembly` + `capture`.

<a id="the-tr-y-shakes-are-a-frames"></a>

**The TR y shakes are a frame's.** Kemaro's arm 4 and Puera's arms 14 and 15
store TR y straight on every pass off a word they bump once a pass: Kemaro's
parity halfword `0x801F92F8` (`0x801F7088..0x801F70C4`) gives `0x600` and
`countdown / 2 + 0x600` on alternate passes while its countdown is above
`scalar << 5`, and `0x600` below it; Puera's alternation word `0x801FA0BC`
(zeroed on arm 13's way out, the word its rumble reads too) gives `0x400` on an
odd read, else `0x500` on arm 14 and `countdown * 8 / scalar + 0x400` on arm 15
(`0x801F7A0C..0x801F7A60`, `0x801F7BDC..0x801F7C6C`), the store ahead of the
arm's gate. Kemaro's arm 4 also takes `product / 4` off the **pitch** halfword
`0x8007B790`, not the yaw (`lhu v0,-0x4870(a0)` at `0x801F710C`). PROT 0927's
epilogue shake runs the same once a frame: the tick body steps its word
`0x801F9C90` once a call, and the battle frame driver calls it once a frame.
The directors (`kemaro_arm4_shake`, `puera_shake`) and
`World::juggernaut_shake` take each word once a pass, on the pass's last tick
or the tick that leaves the arm. Stepped on every vsync of a step-`4` pass,
Juggernaut's twenty-frame swing on arm 12 would run out in five frames as a flat
`-16` a frame. On the Gobu Gobu films the engine's camera holds retail's
pitch and TR y pass for pass through these arms (`camera.csv`), and the films
read `0x90` `.976` (arm 5 `.967`), `0x94` `.937`
(arms 14 and 15 `1.000` / `.998`), `0x99` `.899` (arm 12
`.889`). Grade `disassembly` + `capture`.

Kemaro's spear draws through object-effect row 1: arm 9's pass stores
`[-0x400, 0, 0, -0x8000, 0x320]` and arm 13 moves the row with the spear; on the boot row the
spear is clipped away. Arm `0x13`'s pass halts the seven parts it holds handles on, the cliff
slab among them (`World::apply_kemaro_writes`). Gilium's arm 5 walks the portal's six bolts in to
its middle as the word drains (`0x801F72F8..0x801F73F0`, `gilium_bolt_seat`).

Not carried: Kemaro's arm-`0x12` quiver (`0x801F86E4..0x801F8758`), its arm-12 absolute pose store and the
heights its arms 13..17 walk the arm-9 parts through, and 0927's second,
kill-capable hit at arm 26: the band folds the cast once.

<a id="puera-crystals"></a>

**Puera's glow and crystals.** The yellow glow at the screen's edge through
arms 13..19 is arm 12's record `0x801F939C`, a camera-locked additive ring
that only the GTE's divide cap brings on screen
([renderer](../renderer/limits.md#the-gtes-register-limits)); arm 13's `0x801F93E8`,
an additive polar-textured disc of radius `0x680` on the stage, is a
separate part. Arm 18 seats twenty-three spikes (`0x801F989C`, effect-library
mesh `0x19`) on a standing ring before the creature; arm 19's pass
(`0x801F8318..0x801F85B8`) deals each a height from a shuffled table of
`1..=23` (`rand() % 23`, redrawn while the slot is taken), puts it on a floor
ring of radius `0x2000 / 7` at `y = -0x2000 - (k << 10)`, and turns it by
three more draws (pitch and roll `rand() % 0x101 - 0x80`, yaw `rand() & 0xFFF`;
two further draws per part are overwritten). Arm 20 drops them `(step *
scalar) << 7` a pass, held or not, until each lands on `y = -0x100`, and
each landing raises the pad's rumble. Ports:
`cast_module_camera::puera_crystal_seats` / `puera_crystal_fall`, applied by
`World::apply_puera_writes`. 

**Puera's structure breaks up.** Arm 23 (`0x801F8A98..0x801F8D10`) drains its word by the whole
pass and then steps the parts arm 13 stood. Under `scalar << 6` the body's four (handles `1..=4`)
gain `2 * step` of shatter word `+0x7A`; under `56 * scalar` the rim's twelve (handles `5..=16`)
gain `step`. Rim part `i` falls once the word is under `48` times byte `i` of arm 19's height
table (`0x801FA0D0`): down `2 * step * scalar`, out `4 * step` on each axis, pitching by half the
product, its sign from bit 0 of byte `i + 12`. The pass halts handles `0..=26`. Ports:
`puera_body_shatter`, `puera_rim_step`, `World::break_puera_structure`.
Grade `disassembly`, with the parts of a `--retail-parts` recording.

Arm 20's half-step drift lands on the pitch
`0x8007B790` (`0x801F8704..0x801F871C`), not the yaw. The monsters' half render scale under 0927 (`+0x72 = 0x800` on
arm 0, back to `0x1000` on arm 27) is carried (`BattleActor::render_scale`).
