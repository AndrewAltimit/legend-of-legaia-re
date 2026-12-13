# Battle states: an ease-out camera carries its history

Part of the [retail comparison corpus](../retail-compare.md): the battle camera's eased tween, its yaw counter and the pins that align a capture's glide.

Retail rebuilds its camera tween every frame
([battle](../../subsystems/battle.md#battle-camera-exact)), so a capture's camera
words are a framing *plus* the distance still to close, and that distance
depends on where the camera stood before and how long it has been easing.
The capture's step table (`ctx[+0x118C]`) records the endpoint, so the target
is checkable even where the pose is not.

## The glide's origin is aligned, the endpoint is not

On a capture the pad
drive reached, both sides start the in-flight glide from retail's
live camera for every component whose engine endpoint agrees with the step
table's (`BattleCamera::align_glide_origin`; the headless seed before it
samples `camera`, the image child on the captured phase through
`LEGAIA_BATTLE_CAM_ALIGN`). Angles agree within `2` units, the eye trio within
`2`, the focus within `8` world units. A component whose endpoint disagrees
keeps the engine's own value, so a wrong framing - a yaw base, a focus on the
wrong body - still reads as one; what the alignment removes is the start,
which is the previous framing's leftover (an earlier action's side-and-tilt
coin, the orbit's clock at the commit) and is recorded nowhere in the state.
It is the in-action twin of [the orbit alignment](battle-seeding.md).

The yaw has a second tier, for a framing of the same bodies on ground a few
units off. Its endpoint carries a heading, which a replay lands within a band
of and not on, so an endpoint up to `64` units from the step table's - with
the two focus endpoints within `256` world units, X and Z summed - is still
the same framing. When the two eases then close on their endpoints from
**opposite** sides, the live yaws differ by where each glide set out from:
the engine's is put as far short of its own endpoint as retail's live yaw
stood from its, and the channel reads the endpoints' difference. Eases on the
same side, and an engine glide that has landed, keep the engine's own yaw.
`rim_elm_gimard_victory` is the case: its endpoints stand `24` apart, retail
`27` under its own and the engine `97` over.

That placement is the `camera` channel's. The image child then stands such a
yaw on the displayed one (`BattleCamera::seat_eased_yaw`): drawn at the
engine's endpoint less retail's distance, the frame turns by the endpoints'
difference. A party strike's recover glide re-arms its yaw endpoint on the
striker's walk back every pass (`battle_rikuroa_party_vahn_chain_open`: `592`,
`566`, `537`, `510` on the passes after the state, a PCSX-Redux read of the
step table), so a replay a pass apart lands `28` off, and the bodies the
[near-camera ghost](../../subsystems/battle-actor-rendering.md#the-near-camera-ghost-pass-fun_8004dc68)
draws beside the eye swing a third of the screen on it.

The focus follows the yaw's phase. A yaw whose endpoint agrees to the unit
takes retail's live value - retail's point in its ease - and a focus
endpoint a few units off (a midpoint of body pairs a replay lands within a
step of) would otherwise draw at another point of the ease than the yaw.
Over the same bodies (the yaw tier's focus band) each such focus component
is put as far short of the engine's endpoint as retail's live focus stood
from its, while the engine glides. `player_steal_skeleton_pre` is the case:
yaw `3239` four passes into its ease onto `2358`, the case-7 focus `110` /
`122` short of an endpoint the engine's lands `16` off, where the engine's
own glide had closed to `20` short (`camera` `.976` to `1.0`, `image` `.786`
to `.929`; `battle_noa_miracle_art_combo`'s displayed frame `.644` to
`.782`). Under a yaw that is itself only within the ease band, the focus
keeps the engine's own: carried there, `rim_elm_gimard_victory` (focus
endpoints `102` apart), `rim_elm_gimard_seru_capture_before` and
`battle_melee_hit_spark` all fell.

## The yaw counter

The yaw counter `ctx[+0x6DA]` is aligned the same way, as the clock it is.
The action SM's prologue adds `max(1, 4 * frame_step / 3)` to it every pass
(`0x801E29E4..0x801E2A24`), from whichever rung of the per-action ladder the
seed or the swing-clip commit stored
([battle](../../subsystems/battle.md#battle-camera-exact)), so its low bits at
a capture count the passes retail spent getting there - its frame-step
history and its CD waits, neither of which a replay shares. While the drive
holds the capture's own state, a counter within `0x3F` of retail's reads
retail's (`BattleDrive::steer`, on the headless seed and the image child
alike). The rungs stand `0x80` apart at the nearest (`0x200` / `0x280`), so
a wrong rung still reads as one. The capture band is left out - its drive
gates on the counter instead. `delilas_gi_spirit_artifact` held its Spirit
clip five passes later than retail's (`27` over the seed's `0x800` against
`22`), which left its yaw endpoint five units off, outside the origin
alignment's tolerance, and the channel read the start of the ease instead
of the framing.

A capture whose whole frame-time ring sat at one step drifted the counter at
that step's rate, `inc(s) / s` a vsync, where the engine's step `2` drifts it
one a vsync. The drive carries that step (`r<step>`, `ActionSteer::drift_step`,
from `RetailBattle::step_run` over all sixteen entries), rescales the drift the
engine's counter has run since its last outright store
(`BattleCamera::action_yaw_drift`, `rescaled_yaw_counter`) and pins retail's word
when the rescaled counter is within the same `0x3F`; the rung stays the engine's.
`koru_pre_*` is the case: Gala's Lightning Storm ran its `362` units from the
`0x200` rung at step `2`, retail's ring reads step `3` throughout (`447..584`
hblanks, over `0x1FF`), and `512 + 362 * 4/3` lands `994` beside retail's `997`
where the engine's own `874` stood `123` off. A Done-band capture (`0x51`) is
pinned from the Done arm `0x50`, since `0x51`'s first pass arms case 8 off the
counter and the gate tick is that pass.

The slack guards the rung, so where the rung is known on both sides the pin
does not need it. An Attack's counter climbs from the Attack arm's `0x200`
(`0x801E2F20`), and the only later store is the swing re-seed, which fires
on a party seat's commit of an entry whose `+0x87` byte is `2`
(`FUN_8004E13C`, `0x8004E254..0x8004E2B4`; a monster seat never re-seeds).
When none of the acting seat's entries `0x801C9360[seat][0..0x12]` carries
that byte (`RetailBattle::swing_reseed_entry`), the drive hands the rung
(`n<rung>`, `ActionSteer::rung`), and an engine counter standing on the same
rung (`action_yaw_base - action_yaw_drift`) takes retail's word however far
it has run. `cort_evolved_card_pre_doomsday` is the case: Gala's ten-hit
combo (`0d 0c 0f 19 25 0e 0d 19 20`, no entry with `+0x87 = 2` in RAM) left
retail's counter at `1114`, the engine's at `912` on the same `0x200` rung.
Retail's ring mixes steps `3` and `4` (no `r<step>`), and even a steady
step `3` puts the engine's drift at `1045`, outside the slack: retail's
action ran longer than the replay's as well as at a coarser step. The longer
part is the walk, not the combo. Replayed on PCSX-Redux from
`cort_evolved_card_first_menu` with the capture's own monster-pick run and
`LEGAIA_PRE_TRACE=1` ([cast-sequence oracle](../cast-sequence-oracle.md#what-each-side-records)),
the run lands on the capture's words (counter `1114`, Gala at `(-125, -254)`,
Cort at `(170, 375)`), and summed in frame steps every clip of the combo
lasts what the replay's does to within a pass (`0x0C` 69 vsyncs against 66,
the art `0x25` 80 against 78, the closing `0x20` 96 against 96). Retail's
Gala, though, starts at `(-985, -2047)` after state `0x0C`'s recentre and
walks 60 vsyncs (counter `512` to `596`) to her first swing. The replay
stands her near her end-of-combo pair, and she arrives in under ten. That
is the gap: about 400 vsyncs from `0x14` to `0x50` in the replay against
465 in retail. Pinned,
case 8's yaw lands on retail's, and `gaza2_card_pre_neo_star_slash` with it.

So a party Attack captured in its Done band also places the walk's start
(`RetailBattle::party_approach`, through the same `CaptureApproach` a
monster strike uses), once a first run has measured the string: the ticks
from the acting seat's first strike-loop pass `0x1E` to the capture's phase
(`EngineBattle::party_combo_ticks`, a vsync a tick). The counter's span from
the `0x200` rung, turned into vsyncs at the frame-time ring's rate (`inc(s)`
units per `s`-vsync pass over the ring's sixteen passes), less that string,
is the walk; the same stream runs again from its start and is kept when it
still reaches. The walk's ray is the captured end pairs' (the string's
pushes run along it), anchored on the target's re-seated pair, since the
string has pushed the target on from where the walk met it
(`World::capture_approach_anchor`). `cort_evolved_card_pre_doomsday`'s
string measures 394 ticks and the ring's mixed `3` / `4` steps put the walk
at 81 vsyncs against retail's 63 - the ring holds the string's tail, not
the walk's step. A walk under eight vsyncs is left to the replay
(`koru_pre_*`: Lightning Storm's span is its string).

The same capture is the Done arm's own pass: its countdown `ctx[+0x6D8]`
still holds the `0x3C` the arm seeds in the pass that stores `0x51`, with
every HP bar settled, so nothing has stepped it (`done_arm_pass`). That pass
was the first to walk the Done table, so the first pass back is a step of
that table. The pass before it was the return state `0x20`'s exit, and that
pass arms no framing: it stores `0x50` (`0x801E5590`) and jumps to the state
tail at `0x801E5F64` past the case `7` / `8` fork, so the walker task steps the
increments the last held `0x20` pass armed and nothing re-arms them. The
frame on screen is that held pass, one exit-pass step further back along
case 7's table (`done_arm_strike_walk_back`). Case 7's endpoints are not in
the RAM, but every input is: the yaw is case 8's (both bases reduce to
`ctx[+0x6DA] - actor[+0x46] - 0x700`), the depth `prescale(ctx[+0x6D0])`, the
focus the midpoint of the two body pairs. The exit pass moved each component
by the increment `ceil(G / 0xC)` the held pass armed off its gap `G`, and two
walks of it narrowed `G` to the gap the Done arm saw, which pins `G`.

## The displayed pose

The image child takes the displayed pose when the replay's endpoints agree on
the components the walk back moved
(`BattleCamera::glide_endpoint_matches_walked`). Case 7's pitch is `0` (the
prologue zeroes the pose, `sh zero,0x10(sp)` at `0x801D58B4`, and the case-7
base never writes it) and its `TR.y` is `0x500`, so the walk takes both back
too. Case 8 on an idle monster then holds the live pitch and `TR.y`
(`0x801D6BFC`), and the replay's strike leaves them a few units off retail's
(pitch `-23` retail, `-26` replay): an endpoint that is the live value the arm
found is history, not framing. So a component both tables hold
(`BattleCamera::framing_held_components`: retail's endpoint on its live value,
the engine's on its own pose) passes the test and is seated on the displayed
value whatever the two holds read. `koru_pre_*` (yaw `3445` to `3496` on case
8, then `3595` on case 7; depth `6730` to `5998`; pitch `4073` to `4061`) read
`image` `.735` one pass back, `.906` two with the pitch held, and `.976` with it
walked; `cort_evolved_card_pre_doomsday` (depth `6270` to `5922`) `.820` to
`.996`, and its patched twin `cort_evolved_pre_doomsday` `.743` to `.937`. A
target on its knockdown or get-up (case 8 on the held passes too), a framing
style `2` / `3` and a monster's pull-in keep the one-pass pose.

A retail film of the tail (`koru_strip_forced`, `--monster-pick`, the probe's
pre-trace camera columns, [cast-sequence oracle](../cast-sequence-oracle.md#what-each-side-records))
confirms the walk: the held pass reads pitch `4058`, yaw `3598`, TR
`(-113, 1280, 5995)`, focus z `-402`, on a case-7 table `{5, 0}`, `{34, 3292}`,
`{245, 8192}`, and the exit pass `0x50` steps it by three vsyncs of those
increments to the Done arm's origin (`4073`, `3496`, `6730`). Each increment is
`ceil(G / 0xC)` of the gap from the pose a pass before the arm, and
`G - 6 * ceil(G / 12)` takes most values twice, six units of gap apart, so the
walk recovers the increment up to that pair: it takes the smaller (pitch `4061`
for the film's `4058`, depth `5998` for `5995`; TR x on the film's own `-113`).
Seated on the film's pose the frame reads `.988`; the ice crystals and mist band
that stood a few rows high in the engine were the held pitch.

## Casts, and the pins and stamps on a roll

Replayed
casts are left out but for the summon invoke `0x32`: their close-ups and
module shots measured worse aligned (`shiny_refactor_gimard_precast` `.904`
to `.861`, with the camera channel level), so the step table there is not the
whole of what retail framed. The invoke is the exception, below, and so is
a module shot still walking on an arm that polls the creature stream
(`cast_module_camera::creature_poll_arm`, `RetailBattle::module_cam_aligned`):
the shot walks on through retail's read, which the replay's resident stream
never waits on, so the headless seed takes the RAM's pose and the image child
the pose walked back along the shot's own table, built once on the arm
(`vera_summon_mid_cast`, PROT 0905's arm 3: `camera` `.994` to `1.0`,
`image` `.985` to `.996`). Aligned on PROT 0930's side-band wait instead,
`horn_summon_mid_cast` fell `.988` to `.976`. A
correct camera can also cost a frame whose content differs: aligned,
`battle_melee_hit_spark` films the engine's mid-somersault Vahn closer up
(`camera` `.948` to `.990`, `image` `.566` to `.536`). The `super_queue_replace_*`
trio, captured two passes into `0x14`, read pitch `128` at rest in retail's
table - tilted by an earlier action's style - against the engine's `3`; with the variant pinned and the origin aligned the trio's frames read `.547` (`.331` without), the remaining gap the per-art yaw and the approach focus.

The variant needs a pin, not a stamp, to reach a capture that early: the
seed pass `0x0C` rolls `ctx[+0xD]` and hands the action to the state that
arms the framing on the same tick, so a stamp made before the tick is rolled
over and one made after it lands a pass late. The drive sets
`BattleActionCtx::camera_variant_pin` for its seat across the pre-seed states
and the seed itself; the seed stores the pin over its roll after the draws
(the `rand()` stream is unchanged).

Only a capture that stands past its seed holds a roll to pin. One captured
ahead of it (`0x00`, `0x0A`, `0x0B`, or the seed pass `0x0C`) holds the byte
the previous action left, and its seed has not rolled yet, so the drive pins
nothing and the replay keeps its own roll. A frame taken at such a gate is
drawn before the seed either way; what the pin reached is a child that plays
on past its gate, the audio comparison's cast rows. `evil_medallion_rage_battle`
reads `0` at `0x0A`, and a Mednafen RAM film of the state shows retail's seed
rolling `1` (the second of its two draws, `rand() % 4`, the per-pass discard
`0x80046D2C` the first), which the replay draws too once its stream is seated
on the gate's `rand()` word. Pinned to `0`, its Rage string framed half a
turn from retail's camera: the case-6 / case-7 yaw read about `2700` in
`0x1E` against retail's `640`, a monster stood behind the lens where retail
has Noa, and the dispatcher's near reject (`FUN_8001ADA4`, view depth under
`0xA1`) dropped other bodies than retail's. With the roll the replay's view
depths follow each node's `+0x34` within a few hundred units and the near
reject agrees on `36` of `37` sampled `0x1E..0x20` passes; `0x1F`'s frame
steps read `17` frames, `66` vsyncs, `15` at step 4 against retail's `17`,
`65`, `14`.

## Monster strikes

A monster's strike takes the pin and the stamp on the same terms as a party
member's action; a monster cast does not (its Magic arm stores `0` over the
roll, and stamped across the cast states `battle_map01_lippian_kiss_of_death_mid_cast`
framed `.916` to `.843`). The strike keeps the seed's roll too - Attack makes no store of its
own - and the in-fight arm reads bit 1 as the shot's tilt: across the
26 strike captures retail's pitch is `128` exactly where `ctx[+0xD]` has bit
1 (`battle_korb2_medusa_strike` `3`, `battle_chitei2_kemaro_lv2_strike` `1`).
Pinned for party seats alone, every monster strike framed on the replay's
roll, and half of them stood on the other tilt.

A monster strike captured on the strike loop's first pass (`0x1E` at
accumulator `0`) is also gated on the strike clip. That pass commits the clip
and zeroes the accumulator, so the age alone is met one pass ahead of the
commit, with the engine's attacker still on its idle and the strike framing
not yet armed: `battle_chitei2_kemaro_lv2_strike` reads Kemaro on clip `0x06`
at cursor `-24`. The idle and walk clips (`0` / `1`) are left ungated, since
the engine may hold them under another id.

The clip that gate names is the first byte of the strike stream the picker
drew (`+0x1DF..`, its swing picks as archive entry indices), and a replay on
another stream draws other picks, so the gate held only on a stream whose
picks happened to start on retail's. When no stream reaches the phase, the
search runs the streams again with the attacker's stream stood on the
capture's own from the seed to the approach's end
(`RetailBattle::strike_stream_steer`, `ActionSteer::queue` on a monster
seat); the picks are drawn by then, so no draw moves. It is a fallback, not
the rule: stood on the capture's stream from the start, every strike of that
seat matched the gate and the fight reached the phase rounds earlier, which
moved the strikes a stream already reached both ways
(`battle_korb2_medusa_strike` `.874` to `.953`,
`battle_doman_killer_wolf_strike` `.973` to `.954`).
`battle_tower_guardian_strike` reached its phase on one stream of the list,
which the Guardian's corrected cast clip
([monster casts the drive relies on](battle-drive-capture.md#monster-casts-the-drive-relies-on)) took away; it reaches on the
fallback.

## A delegated seat's stream

A party seat the auto-fill leg of `FUN_801F0450` takes (record
`+0xF8 & 0x2000`, status in the `0x380` delegation group: the Evil Medallion's Rage) has its
`+0x1DF..` stream rebuilt at the round's state `0x00` from `rand()` draws the replay does not
share. `evil_medallion_rage_battle` resolved `22 26 25 22 21`, five arts, and the replay's fill
drew `1F 23`, so its strike loop left `0x1E` after two swings and reached the Done band at `+361`
vsyncs where retail's takes `+640`. Frame-stepped, retail's loop paces each byte as the port's
does: stage, commit on clip `0x11`, stage the next. So the action machine was right and the stream
was the replay's. The drive stands the delegated seat on the capture's stream from the round's
fill to the strike loop (`RetailBattle::delegated_stream`, `ActionSteer::queue` on a party seat
whose bit is in `BattleActionCtx::delegated_seats`). Harness-only. With it the engine's band follows
retail's state for state, `6..11` vsyncs early: the seed's `0x0A` lasts `3` vsyncs where retail's
lasts `9`, waiting on the previous action's clips.

## A swing staged behind the capture

A capture whose first swing is staged but not committed (`RetailBattle::strike_swing_pending`: `+0x1D9 <= 1`, the queue running on past the cursor) takes the same fallback. The strike loop tests the terminator at the new cursor on the pass that stages (`0x801E3998..0x801E39AC`), so a replay that rolled one byte leaves `0x1E` on its first pass where retail's two bytes hold it. The search treats that exit as a miss rather than re-running the state on its last tick, which stood ahead of the first case-7 arm.

Whichever stream reaches it, a first-pass gate keeps the RAM's frame, and
there the attacker stands on the strike entry at the commit's cursor `0` - a
clip the frame on screen never showed. The history rings say what it did show: slot
two of the clip-record ring `+0x234` (the committed entry pointer, a word a
battle frame) and of the cursor ring `+0x17A`. On every first-pass monster
strike in the library they read the arrival's idle, committed one pass before
the strike: entry `0` at cursor `0` on the displayed slot, `24` on the next,
the strike entry at `0` on the live one (`battle_noaru_gilium_lv2_strike`'s
Gilium `0`, `0` / `0`, `24` / `8`, `0`). The cursor walk back
([the keyframe each body stands on](battle-history.md#the-keyframe-each-body-stands-on)) cannot see across a commit, so
the image child poses the attacker on the ring's entry and cursor, resolved
through the record's entry array `*(0x801C9348 + (slot - 3) * 4) + 0x4C`, and
stands it on the position ring's displayed pair
(`RetailBattle::engine_image_displayed_clips`, `LEGAIA_SEAT_DISPLAYED_CLIPS`,
`World::seat_displayed_battle_clip`), after the camera is aligned. Posed on
the idle's `24` instead, the Gilium frame reads `.840` against `.902` on its
`0`, which places the screen on slot two. The same seat lands a capture still
on its walk whose replay reached the clock already on the strike
(`battle_map02_mad_ogre_strike`: the engine's Mad Ogre on entry `7` at cursor
`16`, retail's on the walk at `24`), where the cursor seat refuses a clip the
body does not play. And it lands a walked-in charge cast whose image child
keeps the gate's frame (`RetailBattle::walk_in_shot_aligned`): the three Koru
mid-casts hold the wind-up entry (`5` / `6` / `7`) at cursor `0` on the live
slot and the run entry `1` at `136` on the displayed one, the run clip the
walk-in played (`image` `.943` to `.976` each; the walk's floor rings
[seated](battle-effects.md#a-turning-effect-parts-banks-are-a-clock) take them to `.997`). Thunder Needle's arm 2 raises the caster's node `+0x42` on the pass it stages the wind-up (`0x801F7760`), so that frame draws Koru without the floor clip too (`RetailBattle::engine_image_displayed_floor_clips`, `LEGAIA_SEAT_DISPLAYED_FLOOR_CLIP`): the RAM holds `+0x42 = 1`, but its finished ordering table draws Koru through the dispatcher's bank 2, flat quads the table renderer never emits. `koru_thunder_needle_mid_cast` reads `.987` on that seat, `.975` without. The walk itself is the fourth case
(`RetailBattle::walk_arm_follow_aligned`): arm 0 of a walking body queues the
walk clip with the `+0x1DC` bump (PROT 0952 at `0x801F72C4..0x801F72D0`), which
commits it mid-clip on the next anim tick, so a capture one pass into the walk
arm holds the walk on the live slot and the idle on the displayed one, at the
ring's pair. `battle_tunnelc_xain_bloody_horns_mid_cast`'s rings read the idle
at `0` and `(590, 202)` there and the walk `1` at `16` and `(502, 192)` live;
posed on them Xain reads `.845` against `.796` on the replay's idle at `176`.

## Capture-band arms seat without a commit

Past the walk, a monster's capture-band module arm takes the seat with no
commit in the window, as the magic band's accumulator gate does. The retake
runs `2 * frame_step` vsyncs back (`display_lag_vsyncs`), and
on passes the history stores as the clamp `0x2BC` the frame step reads `3`
where the passes ran `4`, so the replay's frame stands short of the screen
while the rings name the keyframe it showed. `cort_evolved_card_doomsday_mid_cast`
holds Cort's clip `7` on a cursor ring of `128, 96, 64`, `32` a pass, which is
`8` a vsync over four-vsync passes; the retake drew `80`, and the ring's `64`
reads `image` `.894` to `.997`. Across the corpus's cast states the seat also
lifts `battle_teien_berserker_stone_circle_mid_cast`,
`battle_nilboa_neo_grude_power_up_mid_cast` and
`battle_taiku_thermo_void_accessories_mid_cast`, and moves no state down by
more than `.002`. Grade `capture`.

A monster cast's accumulator gate takes the same seat, commit or no commit. The
gate stops where the replay's accumulator reads the RAM's, so its frame carries
the RAM's keyframe, two passes past the screen, and the cursor seat refuses a
one-shot. The pair at the gate is right: `battle_gimard_tail_fire_a` holds
accumulator `432` beside cursor `224` on both sides once the `0x2A` exit pass
adds nothing to the accumulator ([the camera's prologue](../../subsystems/battle-action.md)).
Before that fix the replay stood a pass behind retail at that accumulator,
cursor `216`, and so a pass closer to the displayed `208`, which is the whole of
what the `.982` it scored rested on. On the ring's slot the two Tail Fire frames
read `.985` and `.979`, and Gimard's tail lands on retail's.

A monster's Spirit / Item band is the same clock. A class-`0` Heal or Hyper
Heal commits its cast clip at `0x3D` and plays it through `0x3E` on the
gate's accumulator, so the frame carries the RAM's keyframe there too:
`battle_ropeway_orb_heal_mid_cast`'s cursor ring reads `40, 24, 12`, and the
screen shows the Orb on `12`, still facing the camera, where the RAM's `40`
has turned it and raised its arms. Seated on the ring's slot, the band's
captures read `battle_ropeway_orb_heal_mid_cast` `.922` to `.970`,
`battle_balden_orb_v2_hyper_heal_mid_cast` `.935` to `.992` and
`battle_jou_vera_v3_heal_mid_cast` `.939` to `.977`.
