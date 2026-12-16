# The displayed frame: casters, strikes and shots

Part of the [retail comparison corpus](../retail-compare.md): per-case rules for casters, strikes and camera shots on the displayed frame.

<a id="a-casters-heading-on-a-cast-on-itself"></a>

## Caster heading on a self-targeted cast

The cast begin skips its facing store for a self target (`beq v0,t2` at `0x801E4350`), so a monster casting on itself keeps the heading its last turn left, and a module frames from it. The seed stands the caster on the capture's (`RetailBattle::seeded_facing`): `battle_nilboa_neo_grude_power_up_mid_cast` holds heading `0` on the Power Up shot's yaw `0x800 - facing`, where the replay stands at `2048` and frames the half-turn.

<a id="a-casts-target-keeps-the-heading-its-last-turn-left"></a>

## Target heading during a cast

The cast-begin arm turns the acting seat alone (`0x801E4334..0x801E43A4`
stores `actor[+0x46]` of the caster and nothing of its target), and a replayed
cast is dispatched at the fight's first prompt, where every monster still
stands on its seat's `0x800`. So the seed stands a cast's target on the
capture's heading as it does a bystander while the target still idles in the
RAM (clip `0`), which is to say until the cast reaches it
(`RetailBattle::seeded_facing`); the caster keeps the replay's, which the
cast writes, and so does a target already on a reaction clip.
`flute_lippian_midcast` and `flute_spikefish_midcast` hold the Gobu Gobu on
`2138` and `2136`, the headings its own strike at Vahn left, and read `exact`
`.9995` and `.9996` (`.9357` and `.9302` with the monster on `0x800`, its
whole body a few degrees round).

<a id="a-caster-held-on-its-ground-through-the-cast"></a>

## Caster position during a cast

A monster's magic cast spawns its effects from its clip's effect script at
the caster's live pair, rotated by its heading, and nothing in the magic band
moves a monster caster. The image child therefore stands the acting monster
on the capture's ground from cast begin `0x28` through the pre-cast wait
`0x29` (`ground_snap::hold_cast_caster`), not only at the captured phase: the
replay's earlier rounds can leave it elsewhere, and its effects then spawn off
retail's (`battle_retona_viguro_lv2_thunder_break_mid_cast` seeded Thunder
Break's two masters from `(-509, 1099)` against retail's caster at
`(-434, 874)`). Only the capture's own caster is held, and only on a
capture of a monster's magic cast: the snap is that capture's ground, and
held through every monster cast of the replayed fight it moved a strike
capture's fight off the headless seed's, so the strike never reached its
phase (`battle_rugi_barra_strike`).

<a id="a-monsters-strike-stands-on-the-walked-back-pose"></a>

## Camera pose of a monster's strike

The image child's alignment takes retail's live pose only on the components
whose endpoint the replay's framing agrees with. In a monster's strike loop the
replay's case 7 reads the body pairs a pass newer than the arm that built
retail's table, so the focus disagrees by a few steps and stays the engine's:
`battle_korb2_aluru_strike`'s endpoint `(54, 60)` is the midpoint on the
attacker's body at `(131, 146)`, and the RAM's body reads `(176, 173)`. `0x1E` arms case 7 on
every pass, so the walk back along the table is retail's own pose, and the
child stands on it (`RetailBattle::stand_on_displayed_pose`,
`LEGAIA_BATTLE_CAM_STAND_DISPLAYED`). The camera channel still reads the law.
It is not a general rule: over every other battle state the same stand loses
(`.656` on `cort_evolved_final_crisis_mid_cast`, `.318` on
`battle_rugi_barra_windcutter_mid_cast`), because a shot armed
once holds a table that does not describe the passes behind it.

<a id="a-party-strike-stands-on-the-walked-back-pose-too"></a>

## Camera pose of a party strike

`0x1E` arms case 7 on every pass whoever strikes, so a party seat's strike-loop
capture stands on the walked-back pose as a monster's does. Aligned onto
agreeing endpoints instead, the image measured the seat: a party strike's
attacker turns onto the target as the swing carries it round, and the replay's
glide set out from its own history, so `battle_jou_party_gala_chain_mid` drew
its frame at yaw `2897` where retail's frame stood at `2972`. Retail films of
the strike (`cast-sequence.py --physical --retail-only` from the matching
`_open` or `_mid` state, which replays to the later capture exactly) put the
displayed frame two passes back: seated on the film's own pose there,
`battle_jou_party_gala_chain_mid` reads `image` `.992`,
`battle_garmel_party_noa_lizard_tail_mid` `.996` and
`battle_ropeway_party_gala_flying_knee_late` `.985`; seated one pass back,
`.821`, `.788` and `.818`.

The walk back chases the endpoint each earlier pass armed, and in a party strike
both halves of it move (`walker_end_shift`'s party arm, `party_strike_end_shift`):

- **Focus.** Case 7 focuses the midpoint of the attacker's and the target's body
  pairs. The swing's root motion carries the one and the hits knock back the
  other, so each pass's midpoint comes off both actors' rings (position slot,
  cursor slot and clip record, decoded as `framing_body` does). Gala's chain
  endpoint z stood `19`, `-10`, `-36` on the RAM's arm and the two before it.
- **Yaw.** Case 7's yaw is `ctx[+0x6DA] + 0x900 - heading`, half a turn on for
  an odd style `ctx[+0xD]`, armed before the pass re-faces the attacker. The
  heading the RAM's arm read is therefore the table's own (Gala `129` under a
  stored `157`), and the one before it is rebuilt from the rings as the bearing
  from the attacker's live pair onto the target's body pair, on whichever slot
  pairing rebuilds both of those headings. Across a target clip commit inside
  those slots the rebuild is not trusted (a hit reaction re-faces the target, and
  the rings keep no heading): the pass takes the counter's drift alone.
- A gap that changes side. An endpoint that turned past the pose (the
  attacker crossing the yaw it frames) was chased from the other side; the walk
  back then steps the other way rather than stopping.

The headless camera channel reads the same fact: where the snap stands the
attacker on the heading its pass stored, the strike's turn as the RAM states it
(`RetailBattle::strike_arm_turn`) is taken back off the probe's yaw
(`ground_snap::strike_heading_target`), so the channel reads the counter and the
law rather than an eight-unit slack.

What the RAM cannot recover is the heading on the pass a target's hit
reaction re-faced it: the rings keep no heading, so the target's ring slot from
before the re-face decodes turned by the new one. An earlier state of the same
strike still holds the old heading, and the scenario names it as its
`strike_source`; the walk back decodes that slot on the source's heading where
the source holds the target on the same clip record
(`retail_compare_battle::with_earlier_headings`). From
`battle_ropeway_party_gala_flying_knee_mid` the late capture's slot-`3` target
pose decodes to `(28, -21)`, the retail film's, where the RAM's heading put it at
`(24, -14)`, and the walk back lands on yaw `2149` (`2143` before; retail's frame
stood at `2152`). The last three units were the attacker's side of the same
store: of the ring pairings that rebuild both the heading the RAM's pass stored
and the one its arm read, the walk back took the first within the slack, `(0,
1)`, `2` off each, which reads `819` two passes back. The arm's heading is the
table's own and exact, where the stored one depends on where in the pass the
state was cut, so a pairing is ranked on the arm's heading first: `(1, 1)`
rebuilds the arm's `807` exactly (the store `4` off) and reads the film's
`822`. The pairing is named by hand
where a film confirms it: a target can turn between two states without a clip
commit, and from `battle_garmel_party_noa_lizard_tail_open` the
`battle_garmel_party_noa_lizard_tail_mid` walk back turns `73` units and loses `.104`. Nor does it settle the pass steps where the history and the
floor disagree (`battle_jou_party_vahn_chain_late`: steps read `3, 3`, the film
ran `4, 3`, yaw `3198` against `3206`).

<a id="a-shot-whose-endpoint-walks-with-the-clip"></a>

## Shot endpoint on the anim cursor

The magic band's case `0xA` re-arms on the anim cursor, so its yaw endpoint moved
on the passes the table no longer holds. `clip_clock_end_shift` reads that move
off the cursor ring when the RAM's endpoint fits the case's law, and the walk back
runs against it (`displayed_cam_live_steps`'s `end_shift`). This is a read of the
capture and changes no game state.

<a id="a-case-6-framings-yaw-walks-with-the-counter"></a>

## Yaw of a case-6 framing

The states that arm case 6 before anything else on every pass (`0x14..=0x19`, `0x32`, `0x37`, `0x3C..=0x40`, `0x46`, `0x47`; `0x3E` at `0x801E3E14`) aim the yaw at `ctx[+0x6DA] - facing`, half a turn on for an odd style, and the action SM's prologue drifts that counter `step * 4 / 3` (at least `1`) on every pass ahead of the arm (`0x801E29E4..0x801E2A24`, skipped under camera option `2`).
So each pass back chased an endpoint its successor's drift short of the RAM's, and the walk back runs against those drifts pass by pass (`case6_counter_yaw_drift`), wherever the RAM's yaw endpoint is that law over the seat or its target.

`battle_taiku_topaz_hyper_heal_mid_cast` is the knife edge it settles: the RAM arms `4042` on counter `2093` at step `4`, so the passes behind it chased `4037` and `4033`, and the ghost pose lands on yaw `3878` (`3869` on the RAM's endpoint). The near-camera test there puts Vahn `1293` from the test point against a radius of `1299`, where the RAM's endpoint left him `1300` out, one unit past it, and retail draws him as the ghost. Grade `disassembly`.

The strike loop `0x1E` re-arms case 7 every pass (`li a1,0x7` at `0x801E36EC`) on the same counter, yaw `ctx[+0x6DA] + 0x900 - heading`, so a monster's strike walks back against the drift as well. The arm reads the heading the pass before stored and the pass then re-faces the attacker (`0x801E371C`), so the RAM's heading stands a few units off the one the endpoint subtracted (`0..=5` on the library's first swings; the law is accepted within `8`).

On a first swing the sweep onto the two-shot is still fast, and the drift decides which of the oldest pass's two exact roots the frame stood on: `battle_dohaty_dohati_strike` walks back to yaw `2620` where the RAM's endpoint alone gave `2617`, and a sweep of the displayed yaw scores best on `2620` (`image` `1.000`; `battle_noaru_slippery_v2_strike` `705` to `708`, `.999`).

Over the battle states twenty stills rise and six fall by at most `.003` (`battle_korb2_kemaro_strike`, `battle_retockin_skull_knight_strike`), net `+.036`.

A walker whose turn `walk_heading` reads, and a party seat (`party_strike_end_shift`), carry the drift in their own shift and are left to it. Grade `disassembly` for the law, `capture` for the roots.

The turn on top of the drift is left out on a monster seat, because the rings do not rebuild it. The re-face is the same store for either side: `0x801E36F0..0x801E371C` bears from the target's body pair onto the attacker's live pair, `+ 0x800`, on every pass of `0x1E`, and the approach poll's (`0x801E3568..0x801E3588`) from the target's live pair. On the library's first monster swings the rings rebuild the two headings the RAM holds (the arm's, off the table, and the stored one) to within two units on slots `2` and `1`.
Taken one slot further for the heading the oldest pass's arm read, neither law predicts the yaw the displayed frame stands on. A sweep of that pass's endpoint shift reads best on `-16..-8` for `battle_vozz_mushrin_strike`, where the body-pair rebuild gives `+30` and the live-pair one `+62`. It reads best on `-12..-8` for `battle_stone_zenoir_v2_strike` (`+4` / `+30`), and on `0..8` for `battle_map02_wolf_strike` (`+0` / `+39`).
Slot `3` there is the walk's record, stood up to `92` units from slot `2`, so it is not the live pair the arrival pass bore from. Applied as a party seat's turn is, the rebuild costs the strike set `.16` net (`.085` of it on `battle_vozz_mushrin_strike`). Grade `disassembly` for the store, `capture` for the sweeps.

The two rows that read lowest disagree on which pass turned. `battle_kor_shade_strike` (a second swing, `ctx[+0x15] = 2`) walks back to yaw `2539` and a sweep reads `1.000` on `2547..2549`: on the walker's re-arm that is an endpoint `25..30` lower on the pass before the RAM's, a heading near `2190` read where the RAM's arm read `2165`. The body-pair store over every ring slot reads `2157..2165` and the live-pair one `2181..2185`, which lands on the two roots `2545` / `2548`. `battle_vozz_mushrin_strike` wants no turn on that arm: its sweep reads best on the upper root of the RAM's own heading. No single law over the rings fits both.
The walker tasks name both frames without the heading: `battle_kor_shade_strike`'s pass before the RAM's ran a task that left the yaw at `2098` and set out from `2548`, and `battle_vozz_mushrin_strike`'s set out from `700` ([the walker tasks](displayed-frame.md#the-walker-tasks-name-the-root); `1.000`, `1.000`).
Grade `capture`.

The tasks name the body's heading too: each endpoint holds the one the pass before it drew
([the striker's heading](displayed-frame-floor.md#the-strikers-heading)).
The ring laws below stand where a turn is too wide to be the loop's own.

The body's own heading follows the same two laws. A capture on the strike loop's
first passes, its stream cursor `ctx[+0x15]` still `0`, shows a frame two passes
back whose clip-record slot can still hold the monster's walk entry: that pass
ran the approach, which bears off the target's live pair, and the RAM's heading
is the loop's, off its body pair. The image child stands the attacker on the
approach's bearing over position-ring slot `3` there
(`ram_read::displayed_walk_heading`, the displayed seat's facing).
`battle_noaru_songi_strike`'s Songi holds `2269` off Gala's body pair `(9, -33)`
and drew `2298` off his live pair `(0, 0)`; `battle_garmel_vera_v2_strike`
`1.000`, `battle_garmel_zeto_strike` and `battle_jou_mad_golem_forced_strike`
`1.000`, `battle_map02_death_wings_strike` `1.000`. A later swing's walk entry
is the strike's own (Frog's hop, `ctx[+0x15] = 2`) and keeps the RAM's heading.
Grade `disassembly` for the laws, `capture` for the slot.

A module cast that walks its caster in has the same two laws a pass earlier.
The cast-begin store faces the caster on its target's live pair
(`0x801E4334..0x801E43A4`), and the walking arms re-face it every pass on the
target's body pair ahead of their step (PROT 0952's arms 0 and 1,
`0x801F7240..0x801F7260` and `0x801F735C..0x801F7380`). A capture saved
two passes into the walk shows the frame before arm 0's first pass, the
caster still on its starting pair: the position ring's displayed slot and the
one before it hold one pair and the live slot another. There the image child
stands the caster on the cast-begin bearing over the displayed slot
(`ram_read::displayed_cast_begin_heading`). A PCSX-Redux write watch from
`tunnelc_xain_pre_bloody_horns` reads the order: `0x801E43A4` stores `3010`
(Xain at `(594, 202)`, Gala live at `(-766, 71)`), arm 0 stores `2996` twenty
vsyncs later and steps him to `(550, 196)`, and arm 1 holds `2996..3006` along
the walk. Grade `disassembly` for the laws, `capture` for the order.

The strike loop re-arms case 7 on the walker's re-arm law every pass, as the magic band re-arms case `0xA`, so its oldest pass carries the second root to the image child too (`displayed_cam_live_alt`), and the child takes it only where its own forward replay lands there (`pick_displayed_roots`). A seated strike replay rarely walks retail's sweep: `battle_vozz_mushrin_strike`'s upper root is yaw `700`, where a sweep reads best, but its replay's gate stands `33` units off the RAM's and names neither root, and `battle_stone_zenoir_v2_strike`'s (`705`) lands three hundred units off both.
`battle_nilboa_aluru_v2_strike` takes the upper pitch (`24` to `26`, `image` `.991`), and no other state moves. Where the walker tasks chain, they name the root and no second root goes to the child.

<a id="a-shot-that-re-aims-every-pass"></a>

## Shots re-armed every pass

The alignment takes only the components whose endpoint the replay's framing agrees
with, which suits a shot armed once. A shot re-armed every pass reads its inputs on
its own clock, so it agrees on nothing and the child would keep the replay's pose.
The strike loop (a monster's or a party seat's) and Scythe Wind's arms `3..=5` stand on the walked-back pose
outright instead (`RetailBattle::stand_on_displayed_pose`,
`LEGAIA_BATTLE_CAM_STAND_DISPLAYED`).

Terror Scream's arms `1..=4` stand there too. Each drifts the live camera every
pass, straight into the eye words and past the table's endpoint, so no endpoint
the replay's framing agrees on names them: arm 1 drifts pitch, TR y and TR z
for Terror Face (`0x7F`) and pitch, yaw and TR y for the other casters, and arms
2 to 4 drift TR z (`+= 2 * step * scalar` into `0x800840C0`,
`0x801F7C0C..0x801F7C4C`, PROT 0955;
[cast-module](../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0955-terror-scream)).
`battle_taiku_terror_face_terror_scream_mid_cast` reads `.609` on the agreeing
components and `.9999` on the displayed pose.

So does a walk-in body's capture whose displayed pass the walker tasks still
name (`RetailBattle::walk_entry_chained`). Its walk began inside the display
lag ([a walk-in body](displayed-frame.md#a-walk-in-body-across-arm-0)), and the chain walks back across
the table the band entry left, which the RAM's own table no longer holds, so
the frame stands on the chained pose rather than on the replay's own
(`LEGAIA_BATTLE_CAM_OWN_DISPLAYED` stays off). `battle_tunnelc_xain_bloody_horns_mid_cast`
reads `.764` on the replay's pose and `.916` on the chain's (yaw `3100`, TR z
`5030`), its twin `_2` `.792` and `.914`.

<a id="a-capture-band-retake-counts-from-the-rams-pass"></a>

## Capture-band retakes

A monster's capture on the capture band's module tick (`0x70`) gates on the
module's countdown (`SpanGate::CaptureFade`), which can open a pass after the
replay pass whose parts are the RAM's: `battle_nilboa_neo_grude_power_up_mid_cast`'s
emitter `0x801F81B8` and its three rings `0x801F81D0` read waits `88` / `24`,
`120`, `216` in the RAM and on child ticks `989..992`, and the countdown's
gate opens on `992`, where the next pass has run. Counted back from the gate
the retake lands a pass too new. The parent hands the child the RAM's live
module parts as `(record, wait)` (`RetailBattle::part_ages`,
`LEGAIA_CAPTURE_PART_AGES`); the child notes the latest run of ticks its own
parts held that multiset, and when the gate opens on that run or within a
pass past it, counts the lag back from the run's first tick. A harness seat. A capture whose parts never hold the RAM's multiset
keeps the gate tick (`cort_evolved_ultra_charge_mid_cast`, whose rings the
replay stands on its own clock).

The same captures' image step: a monster's `0x70` capture past arm 0, with
the module's parts live and fifteen or sixteen newest passes on one other
step, runs the image child on that step (`RetailBattle::image_frame_step_seed`).
With the [mid-walk seat](../../subsystems/move-vm.md#a-part-seated-during-the-walk)
a part takes its first tick on its seat's own pass, and on the child's default
step `2` that pass is half of retail's: Ultra Charge's rings stood `16` off
the RAM's wait phase until the child ran retail's `4`. The headless seed keeps the default, since its camera read `.998`
seeded; an arm-0 capture keeps it too, where seeded twenty frames parted on
the camera.

<a id="a-shot-armed-after-the-displayed-frame"></a>

## Shots armed after the displayed frame

The magic band's shot arms on the first `0x2B` pass
([battle-action](../../subsystems/battle-action.md#the-cast-effect-drivers-camera-script)),
so a monster's cast captured two passes into `0x2B` displays the case-6
framing the shot replaced, and the gate's case 7 or `0xE` is a different
framing, not a later reading of the same one. The child's first run checks
when its camera armed the shot it stands on
(`BattleCamera::spell_shot_armed_at`). On a monster's magic-band clip age
(`RetailBattle::retake_on_shot_only`, `LEGAIA_CAPTURE_RETAKE_SHOT`) it
retakes when that shot was armed after the retake's tick, and the state rule
does not refuse the tick: two passes back from a step-`4` capture is the
commit pass itself, which reads `0x2A`.

The drive runs the capture's own step through `0x2A` and `0x2B`
(`RetailBattle::frame_step_seed`), since the gate is an accumulator: on the
engine's default step, accumulator `48` lands a pass later than retail's three
step-`3` passes, the clip's cursor reads `32` for retail's `36`, and two
passes back is already on the shot.

The step can rise inside `0x2B`. A pass runs on the step the frames before it
left in the ring ([the frame step](../../subsystems/battle-stage-camera/frame-cost-lead-in.md#a-pass-runs-on-the-step-the-frames-before-it-left)),
so the first `0x2B` pass, which draws the breath and arms the shot, runs on the
`0x29` frames' step and only the passes after it pay for it. Caruban's Fire
Breath on a full party (`battle_rugi_caruban_2_` / `_3_fire_breath_mid_cast`)
holds accumulator `64` over steps `2`, `3`, `3`: its ring reads `553`, `550`,
then `451` and older entries near `450`. The seed waits until the accumulator
has counted the passes before the run (`RetailBattle::step_run_accum_hold`,
`BattleState::frame_step_seed_after_accum`, `LEGAIA_BATTLE_FRAME_STEP_AFTER_ACCUM`),
and the display lag takes the pass behind the run at the ordinary step
(`drive_display_lag`). Seated over all three passes, the replay reached `72`
on a `24` lattice, its displayed frame stood a pass too far into the shot, and
the camera yaw read `3521` for retail's `3493` (`image` `.654` / `.687`, camera
`.994`; with the hold `.929` / `.938`, camera `1.000`). This is a harness seat:
the step is retail's measured one, and the engine's own cost table does not
price the breath. The hold is self-checking: it is taken only when the
history's per-pass gains add up to the capture's accumulator exactly, and only
when the passes before the run ran at the replay's ordinary step, which is the
step the replay counts them on (`battle_deene_ironman_jagged_earth_mid_cast`
runs three step-`3` passes ahead of its step-`4` run, and keeps the whole-state
seed).

What the retake frames depends on the shot. A shot still walking (the group
breaths' six-frame case 9) leaves retail's table in the RAM, so the retake
stands on the pose walked back along it (`BattleCamera::stand_on_pose`). A
one-frame shot lands on its arming pass and keeps nothing of the framing before
it, so the frame on screen is the case-6 walk, stated below.

The case-6 walk under a one-frame shot. On the second `0x2B` pass (accumulator
`2 * 8 * step`) the display shows the `0x2A` terminator pass. Its pose is law
from what the RAM still holds (`RetailBattle::retake_stale_walk_pose`):

- **The passes** come off the frame history: the seed `0x0C`, `0x28`, then
  `0x29` draining the `0x14` timer that `0x28` stores (`0x801E43C4`) by each
  pass's step to the pass that reads negative, then the terminator
  (`case6_walk_passes`). That is fourteen passes at step `2`, ten at step `3`.
- **Each armed pass** moves `ceil(gap / 0xC) * step`. The terminator arms nothing
  and walks on the increment before it (`case6_walk`). Over the recordings
  `retona_viguro_v2_pre_thunder_break` and
  `noaru_slippery_v2_pre_poisonous_breath` this lands on the terminator row's
  pitch, TR y, TR z and focus exactly, and the engine's live walk reads the same
  row by row, so these frames measured the instrument and not the game.
- **The ends** are case 6's: pitch `0`, TR y `0x500`, TR z the prescaled
  `ctx[+0x6D0]`, focus the caster.
- **The start** is the earlier actor's framing, or the prompt's far framing on a
  round's first actor (`walk_start`).

The terminator pass in the RAM. A capture on `0x2B` at accumulator `0` holds the
terminator pass itself: it stored `0x2B` and armed nothing, so the RAM's tween
table is the one the `0x2A` pass before it armed, and both passes of the display
lag moved `increment * step` on it rather than the widening share a re-armed
walk takes (`chain_terminator_pass`, walked by `displayed_module_cam_live`). The
table says so: its largest increment is not what a re-arm on the RAM's pass
stores and is what one a pass earlier stores.
`battle_garmel_zenoir_fire_claw_mid_cast` holds yaw `3311` on increment `12`
with `70` to go at step `3` (a re-arm there would store `9`); its frame draws at
yaw `3239`, TR z `5493`, where the re-arm walk had put `3209` / `5448`. The
camera channel reads the RAM's pose and was `1.000` throughout.

One pass into `0x2B` the display is older again: it stands on `0x29`'s exit, an
armed pass, with the terminator still to come (`case6_walk_passes`'s
`shot_passes`). `battle_kor_gaza_166_astral_wave_mid_cast` is that case, and its
ring reads step `3` under a newest `4`, so the walk comes off the ring and not
off the newest step. Its earlier actor is party seat `1`'s Spirit on style `2`
(pitch `0x80`, TR y `0x400`): the plain start leaves the walk at pitch `0`, and
the frame reads the whole 3D layer a pixel left and two up of the engine's with
the HUD in place (`.937`); off the style-`2` start the walk lands on pitch `9`,
TR y `1262` and the frame reads `.985` at yaw `438`. The shift is not the
screen offset: the state's GTE holds `OFX = 160`, `OFY = 114`, and nothing but
`SetGeomOffset` writes them (no `ctc2` to registers `24` / `25` in any
overlay or PROT entry).

Three inputs are not in the RAM. `FUN_801DABA4` picks the highest key among ties
by `rand()` and zeroes spent keys, so it leaves no battle order behind; the
earlier action's style byte `ctx[+0xD]` has been overwritten; and the seed arms
yaw on the caster's old heading, which `0x28` has since replaced. The law takes
the last party member to act on a Spirit (`gauge_actor`), the plain style and a
caster at home; a turning shot's yaw stays law (`retake_turning_yaw`). Where the
style or the heading matters, the walker tasks carry it: every capture that once
needed a style or yaw read off its own frame chains them, and stands on the pose
they name (below), so no capture carries a fitted pin.

The walker tasks settle the walk. Where the tasks the pool still holds chain
back across the display lag ([the walker
tasks](displayed-frame.md#the-walker-tasks-name-the-root)), they name the
displayed pose outright, and the case-6 walk and its start stand aside, as they
do under a turning shot (`retake_stale_walk_pose` returns the chained pose). The
inferred walk stood a few units off it:
`battle_retona_viguro_lv2_thunder_break_mid_cast` at pitch `2`, TR y `1270`, TR
z `5226` against the chain's `5`, `1257`, `5187`, and
`battle_kor_gaza_166_astral_wave_mid_cast` at pitch `9`, TR z `5153`, focus
`(48, 686)` against `6`, `5171`, `(43, 696)`. Over the two hundred cast stills
nine rise and none falls, the others among them Moldy Breath, Windcutter on
Barra and Boogie Pump (`1.000`) and `battle_vozz_viguro_thunder_break_mid_cast`.

A turning case `0xE` shot leaves the framing it replaced in its own yaw: the
case aims the live yaw `step * 4` on every pass (`0x801DCB18`), and the
accumulator counts its passes, so the RAM's yaw walks back onto the case-6 yaw
(`RetailBattle::retake_turning_yaw`, `LEGAIA_CAPTURE_RETAKE_YAW`). Retail's own
recording of Aluru Cannon reads `629` on the pass before the shot and `645` on
its first. On a step-`4` capture the display is one pass older again, a case-6
step off that yaw.

Such a capture is also one the RAM can walk the whole way back
(`RetailBattle::retake_turning_pose`, `LEGAIA_CAPTURE_RETAKE_POSE`). The shot
closes every component in one frame, so the tween table's steps name the pose
of the terminator pass before it, and that pass armed nothing: it walked on the
increment of the pass before it, the one the display shows, which armed case 6
at `ceil(gap / 0xC)` and walked in the same pass. Both moves share one
increment, which is the older gap's, so the gap inverts (`stale_pass_gap`).
Retail's recording walks TR z `4772`, `4808`, `4856` to `4915` on steps `3` and
`4`. Yaw's endpoint is the counter less the prologue's drift since that pass,
minus the facing. `recent_pass_steps` reads the capture inside the frame
driver's wait, past the pass's own bookkeeping, so its slot `k` is the step of
the pass `k - 1` back: Aluru Cannon's ring reads `4, 4, 4, 3`, and step `3` is
the armed pass's, as the recording shows and as the pose's score peaks.

The table's steps are unsigned. Pitch and TR y take the sign nearer case 6's
endpoint. The focus takes the bearing of the earlier actor this round that best
fits the two focus steps, since case 6 walks off the framing of the action
before; that sign is inference. A round's first action walks off the far
framing and keeps the yaw-only retake.

TR z is read, not inferred. Case 6 reaches the shot's depth from whichever
side the earlier framing left it, and the older ordering table drew the pass
before the shot, so its floor quads say which: each sign's pass-before pose is
scored against them (`camera_pool::older_ground_quads`, the same floor fit
that confirms an arrival walk back's step), and the walk comes from below where no floor table names that pass
(`RetailBattle::turning_tr_z_sign`). The two Aluru Cannon captures part on it.
`battle_korb2_aluru_cannon_mid_cast`'s walk comes up from a party Spirit's
depth, its older floor standing at TR z `4836` under the shot's `4915`.
`battle_jou_aluru_v3_aluru_cannon_mid_cast`'s comes down from a far framing:
TR z `5036`, focus `(-578, 793)`, every corner of that floor within a pixel.
Walked back from below, its frame stood about `450` units of eye depth too
near the caster, the floor's texture fell on other pixels everywhere, and the
frame read `.948`; from above it reads `.993`.

The walker tasks settle both captures without a root
([the walker tasks](displayed-frame.md#the-walker-tasks-name-the-root)), and the retake returns
their pose where they chain. The RAM's table is a cut (every increment the
whole gap, `d = 1`), so it set out from where the case-6 task left the camera:
korb2's yaw `3825` on increment `18`. That task walked seven vsyncs from where
the task before it left the yaw (`3699`): `ceil(210 / 0xC) = 18` fits no
other sum, so it walked the pass that armed it and the `0x2A` terminator pass
after it, which arms nothing (`0x801E4774..0x801E479C`). Which of the two ran
step `4` (both history entries read `0x2BC`, the clamp or a raw `700`) the
case-6 endpoint says: the task armed on `3909`, and the counter less the
caster's heading now reads `3919`, two drifts of `5`, so the terminator pass
was step `4` and the displayed frame stands at yaw `3753`, focus x `496`.
  On jou the same walk lands on yaw `15`. Grade `disassembly` for the walk, `capture` for the drift.

A monster's capture-band gate within the lag of the band's entry retakes the
same way (`RetailBattle::retake_across_band_entry`,
`LEGAIA_CAPTURE_RETAKE_ENTRY`): its displayed frame is the pass before the
first arm spawned its parts. `battle_map01_lippian_kiss_of_death_mid_cast`'s
gate frame draws PROT 0955's shell parts around the caster, and retail's screen
holds none of them.
