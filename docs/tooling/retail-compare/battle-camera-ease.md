# Battle states: aligning an ease-out camera

Part of the [retail comparison corpus](../retail-compare.md): how the corpus places the battle
camera of a capture that was taken while the camera was still easing. The
[cases](battle-camera-ease-cases.md) list the states behind these rules.

Retail rebuilds its camera tween every frame
([battle](../../subsystems/battle.md#battle-camera-exact)). A capture's camera words are therefore
a framing plus the distance still to close, and that distance depends on where the camera stood
before and how long it has been easing. The capture's *step table* (`ctx[+0x118C]`) records the
endpoint and the increment of each component, so the endpoint can be checked even where the pose
cannot. The start of the ease is the previous framing's leftover (an earlier action's
side-and-tilt roll, the orbit's clock at the commit) and is recorded nowhere in the state.

The rule that follows: a component whose endpoint agrees with retail's takes retail's live value,
and a component whose endpoint disagrees keeps the engine's, so a wrong framing still scores as
one.

| What is aligned | When | Knob |
|---|---|---|
| [Origin of the glide](#glide-origin-and-endpoint) | the endpoints agree | `BattleCamera::align_glide_origin`, `LEGAIA_BATTLE_CAM_ALIGN` |
| [Yaw counter](#the-yaw-counter) | the engine's counter is on the same rung | `BattleDrive::steer` |
| [Displayed pose](#the-displayed-pose) | the endpoints agree on the components walked back | `BattleCamera::glide_endpoint_matches_walked` |
| [Framing variant](#casts-pins-and-roll-stamps) | the capture stands past its seed state | `BattleActionCtx::camera_variant_pin` |
| [Strike stream and clip](#monster-strikes) | a monster's or delegated seat's strike | `ActionSteer::queue`, `LEGAIA_SEAT_DISPLAYED_CLIPS` |

All of these writes belong to the harness.

<a id="the-glides-origin-is-aligned-the-endpoint-is-not"></a>

## Glide origin and endpoint

On a capture that the pad drive reached, both sides start the in-flight glide from retail's live
camera for every component whose engine endpoint agrees with the step table's. The headless seed
aligns before it samples `camera`, and the image child on the captured phase. This is the
in-action form of [the orbit alignment](battle-seeding.md).

Endpoints agree within these tolerances:

| Component | Tolerance |
|---|---|
| Angles | `2` units |
| Eye trio | `2` |
| Focus | `8` world units |
| Yaw, second tier | `64` units, with the two focus endpoints within `256` world units, X and Z summed |

### Yaw within the second tier

The second tier is for a framing of the same bodies on ground a few units off. Its yaw endpoint
has a heading, and a replay reaches that heading only approximately. When the two eases then
close on their endpoints from opposite sides, the live yaws differ by where each glide started.
The engine's yaw is put as far short of its own endpoint as retail's live yaw stood from its, so
the channel reads the difference of the endpoints. Eases on the same side, and an engine glide
that has landed, keep the engine's yaw. Example: in `rim_elm_gimard_victory` the endpoints stand
`24` apart, with retail `27` under its own and the engine `97` over.

That placement is for the `camera` channel. The image child then stands such a yaw on the
displayed one (`BattleCamera::seat_eased_yaw`), because a frame drawn at the engine's endpoint
less retail's distance is turned by the difference of the endpoints. A party strike's recover
glide re-arms its yaw endpoint on the striker's walk back every pass
(`battle_rikuroa_party_vahn_chain_open`: `592`, `566`, `537`, `510` on the passes after the state,
a PCSX-Redux read of the step table). A replay one pass apart is then `28` off, which moves the
bodies that the [near-camera
ghost](../../subsystems/battle-actor-rendering.md#the-near-camera-ghost-pass-fun_8004dc68) draws
beside the eye by a third of the screen.

### Focus

When the yaw's endpoint agrees to the unit, the yaw takes retail's live value, which is a point in
retail's ease. A focus endpoint a few units off (a midpoint of body pairs that a replay reaches
within a step) would otherwise be drawn at another point of the ease. Each such focus component
within the second tier's band is therefore put as far short of the engine's endpoint as retail's
live focus stood from its, while the engine glides.

Example: `player_steal_skeleton_pre` has yaw `3239` four passes into its ease onto `2358`, and the
case-7 focus `110` / `122` short of its endpoint. The engine's endpoint is `16` off, and its own
glide had closed to `20` short. `camera` and `image` read `1.000`;
`battle_noa_miracle_art_combo`'s displayed frame `.996`.

Under a yaw that is itself only within the second tier, the focus keeps the engine's value.
Carried there, `rim_elm_gimard_victory` (focus endpoints `102` apart),
`rim_elm_gimard_seru_capture_before` and `battle_melee_hit_spark` all scored lower.

## The yaw counter

The action state machine's prologue adds `max(1, 4 * frame_step / 3)` to the yaw counter
`ctx[+0x6DA]` every pass (`0x801E29E4..0x801E2A24`), starting from whichever *rung* of the
per-action ladder the seed state or the swing-clip commit stored
([battle](../../subsystems/battle.md#battle-camera-exact)). Its low bits at a capture therefore
count the passes that retail spent getting there, which depends on its frame steps and CD waits. A
replay shares neither.

There are three ways to take retail's word, each wider than the one before:

| Condition | Rule |
|---|---|
| The counter is within `0x3F` of retail's, in the capture's own state | Takes retail's word (`BattleDrive::steer`, on the headless seed and the image child). The rungs stand `0x80` apart at the nearest (`0x200` / `0x280`), so a wrong rung still shows. |
| The whole frame-time ring sat at one step | The drive carries that step (`r<step>`, `ActionSteer::drift_step`, from `RetailBattle::step_run` over all sixteen entries), rescales the drift since the counter's last outright store (`BattleCamera::action_yaw_drift`, `rescaled_yaw_counter`), and applies the same `0x3F`. The ring's step drifts the counter at `inc(s) / s` a vsync, the engine's step `2` at one. |
| The rung is known on both sides | The counter takes retail's word however far it has run (`n<rung>`, `ActionSteer::rung`), when the engine's stands on the same rung (`action_yaw_base - action_yaw_drift`). |

For the last rule: an Attack's counter climbs from the Attack arm's `0x200` (`0x801E2F20`), and
the only later store is the swing re-seed. That fires on a party seat's commit of an entry whose
`+0x87` byte is `2` (`FUN_8004E13C`, `0x8004E254..0x8004E2B4`); a monster seat never re-seeds. The
rung is known when none of the acting seat's entries `0x801C9360[seat][0..0x12]` carries that byte
(`RetailBattle::swing_reseed_entry`).

The capture band is left out, because its drive gates on the counter. A Done-band capture (`0x51`)
is pinned from the Done arm `0x50`, since `0x51`'s first pass arms case 8 off the counter and the
gate tick is that pass.

| State | Retail | Replay |
|---|---|---|
| `delilas_gi_spirit_artifact` | `22` over the seed's `0x800` | `27`: the Spirit clip was held five passes later, which left the yaw endpoint five units off, outside the origin's tolerance, and the channel read the start of the ease |
| `koru_pre_*` | `997`; the ring reads step `3` throughout (`447..584` hblanks, over `0x1FF`) | `874`: Gala's Lightning Storm ran `362` units from the `0x200` rung at step `2`. `512 + 362 * 4/3` gives `994` |
| `cort_evolved_card_pre_doomsday` | `1114` after Gala's ten-hit combo (`0d 0c 0f 19 25 0e 0d 19 20`, no entry with `+0x87 = 2`) | `912` on the same `0x200` rung. The ring mixes steps `3` and `4`, and even a steady step `3` gives `1045`, outside the slack |

### Length of a party member's approach

In `cort_evolved_card_pre_doomsday` retail's action also ran longer than the replay's, and the
longer part is the walk. Replayed on PCSX-Redux from `cort_evolved_card_first_menu` with the
capture's own monster-pick run and `LEGAIA_PRE_TRACE=1` ([cast-sequence
oracle](../cast-sequence-oracle.md#what-each-side-records)), the run reaches the capture's words
(counter `1114`, Gala at `(-125, -254)`, Cort at `(170, 375)`). Summed in frame steps, every clip
of the combo lasts what the replay's does to within a pass (`0x0C` 69 vsyncs against 66, the art
`0x25` 80 against 78, the closing `0x20` 96 against 96).

Retail's Gala, however, starts at `(-985, -2047)` after state `0x0C`'s recentre and walks 60
vsyncs (counter `512` to `596`) to her first swing. The replay places her near her
position at the end of the combo, and she arrives in under ten. From `0x14` to `0x50` the replay takes about 400 vsyncs,
and retail 465. With the counter pinned, case 8's yaw is retail's, and
`gaza2_card_pre_neo_star_slash`'s with it.

A party Attack captured in its Done band therefore also places the start of the walk
(`RetailBattle::party_approach`, through the same `CaptureApproach` that a monster strike uses),
in two runs:

1. Measure the string: the ticks from the acting seat's first strike-loop pass `0x1E` to the
   capture's phase (`EngineBattle::party_combo_ticks`, a vsync a tick).
2. Turn the counter's span from the `0x200` rung into vsyncs at the frame-time ring's rate
   (`inc(s)` units per `s`-vsync pass over the ring's sixteen passes), and subtract the string.
   The rest is the walk.
3. Run the same stream again from the start of the walk, and keep it when it still reaches the
   phase.

The walk's ray is the one between the captured end pairs, along which the string's pushes run. It
is anchored on the target's re-seated pair, since the string has pushed the target on from where
the walk met it (`World::capture_approach_anchor`). On this state the string measures 394 ticks,
and the ring's mixed `3` / `4` steps give the walk 81 vsyncs against retail's 63, because the ring
holds the string's tail and not the walk's step. A walk under eight vsyncs is left to the replay
(`koru_pre_*`, whose span is its string).

### The Done arm's own pass

The same capture is the first pass of the Done arm. Its countdown `ctx[+0x6D8]` still has the
`0x3C` that the arm seeds in the pass that stores `0x51`, with every HP bar settled, so nothing
has stepped it (`done_arm_pass`). The frame on screen is two passes back, and the two passes step
different tables:

1. The first pass back is a step of the Done table, which that pass was the first to walk.
2. The pass before it was the return state `0x20`'s exit, which arms no framing. It stores `0x50`
   (`0x801E5590`) and jumps to the state tail at `0x801E5F64`, past the case `7` / `8` fork, so
   the walker task steps the increments that the last held `0x20` pass armed. The frame on screen
   is that held pass, one exit-pass step further back along case 7's table
   (`done_arm_strike_walk_back`).

Case 7's endpoints are not in the RAM, but every input is: the yaw is case 8's (both bases reduce
to `ctx[+0x6DA] - actor[+0x46] - 0x700`), the depth is `prescale(ctx[+0x6D0])`, and the focus is
the midpoint of the two body pairs. The exit pass moved each component by the increment
`ceil(G / 0xC)` that the held pass armed off its gap `G`. Two walks of it narrowed `G` to the gap
that the Done arm saw, which gives `G`.

## The displayed pose

The image child takes the displayed pose when the replay's endpoints agree on the components that
the walk back moved.

Case 7's pitch is `0` (the prologue zeroes the pose, `sh zero,0x10(sp)` at `0x801D58B4`, and the
case-7 base never writes it) and its `TR.y` is `0x500`, so the walk takes both back too. Case 8 on
an idle monster then holds the live pitch and `TR.y` (`0x801D6BFC`), and the replay's strike
leaves them a few units off retail's (pitch `-23` in retail, `-26` in the replay). An endpoint
that is only the live value the arm found says nothing about the framing. A component that both
tables hold in this way (`BattleCamera::framing_held_components`: retail's endpoint on its live
value, the engine's on its own pose) therefore passes the test and is seated on the displayed
value.

| State | Walk back | `image` |
|---|---|---|
| `koru_pre_*` | yaw `3445` to `3496` on case 8, then `3595` on case 7; depth `6730` to `5998`; pitch `4073` to `4061` | `.735` one pass back, `.906` two with the pitch held, `.976` with it walked |
| `cort_evolved_card_pre_doomsday`, and its patched twin `cort_evolved_pre_doomsday` | depth `6270` to `5922` | `1.000` |

A target on its knockdown or get-up (case 8 on the held passes too), a framing style `2` / `3` and
a monster's pull-in keep the one-pass pose.

A retail film of the end of the action (`koru_strip_forced`, `--monster-pick`, the probe's
pre-trace camera columns) confirms the walk. The held pass reads pitch `4058`, yaw `3598`, TR
`(-113, 1280, 5995)`, focus z `-402`, on a case-7 table `{5, 0}`, `{34, 3292}`, `{245, 8192}`. The
exit pass `0x50` steps it by three vsyncs of those increments to the Done arm's origin (`4073`,
`3496`, `6730`).

Each increment is `ceil(G / 0xC)` of the gap from the pose a pass before the arm, and
`G - 6 * ceil(G / 12)` takes most values twice, six units of gap apart. The walk recovers the
increment up to that pair and takes the smaller (pitch `4061` for the film's `4058`, depth `5998`
for `5995`; TR x on the film's own `-113`). With the film's pose the frame scores `.988`. The ice crystals and the mist band were a
few rows too high in the engine because of the held pitch.

<a id="casts-and-the-pins-and-stamps-on-a-roll"></a>

## Casts, pins and roll stamps

### Which casts are aligned

The origin alignment is not used for replayed casts, except for the summon invoke `0x32`.
Their close-ups and module shots scored lower with it (`shiny_refactor_gimard_precast`
down `.043`, with the camera channel unchanged), so the step table does not fully describe
retail's framing there. Two kinds are:

- The summon invoke `0x32`, whose camera is an ease ([wait for the summon
  archive](battle-camera-ease-cases.md#a-wait-lasts-as-long-as-the-stream-took)).
- A module shot still walking on an arm that polls the creature stream
  (`cast_module_camera::creature_poll_arm`, `RetailBattle::module_cam_aligned`). The shot walks on
  through retail's read, on which the replay's resident stream never waits. The headless seed
  takes the RAM's pose, and the image child the pose walked back along the shot's own table, built
  once on the arm (`vera_summon_mid_cast`, PROT 0905's arm 3: `camera` and `image` `1.000`).
  Aligned on PROT 0930's side-band wait instead, `horn_summon_mid_cast` fell by `.012`.

A correct camera can also lower a frame's score when its content differs: aligned,
`battle_melee_hit_spark` shows the engine's Vahn in mid-somersault from closer up (`camera` up
`.042`, `image` down `.030`).

### Pinning the framing variant

The seed state `0x0C` rolls the framing variant `ctx[+0xD]` and hands the action to the state that
arms the framing on the same tick. A value written before the tick is rolled over, and one written
after it arrives a pass late. The drive therefore sets `BattleActionCtx::camera_variant_pin` for
its seat across the pre-seed states and the seed, and after its draws the seed stores this
pinned value over the drawn one, so the `rand()` stream is unchanged.

The `super_queue_replace_*` states, captured two passes into `0x14`, show it: retail's table reads
pitch `128` at rest, tilted by an earlier action's style, against the engine's `3`. With the
variant pinned and the origin aligned their frames read `.547` (`.331` without). The remaining gap
is the per-art yaw and the approach focus.

Only a capture that stands past its seed state has a roll to pin. One captured before it
(`0x00`, `0x0A`, `0x0B`, or the seed pass `0x0C`) holds the byte that the previous action left, so
the drive pins nothing and the replay keeps its own roll. A frame taken at such a gate is drawn
before the seed either way. The pin matters to a child that plays on past its gate, as the cast
rows of the audio comparison do.

Example: `evil_medallion_rage_battle` reads `0` at `0x0A`. A Mednafen RAM film of the state shows
retail's seed rolling `1` (the second of its two draws, `rand() % 4`; the first is the per-pass
discard `0x80046D2C`), which the replay draws too once its stream is seated on the gate's `rand()`
word.

- Pinned to `0`, its Rage string was framed half a turn from retail's camera. The case-6 / case-7
  yaw read about `2700` in `0x1E` against retail's `640`, a monster stood behind the lens where
  retail has Noa, and the dispatcher's near reject (`FUN_8001ADA4`, view depth under `0xA1`)
  dropped other bodies than retail's.
- With the roll, the replay's view depths follow each node's `+0x34` within a few hundred units,
  and the near reject agrees on `36` of `37` sampled `0x1E..0x20` passes. `0x1F`'s frame steps
  read `17` frames, `66` vsyncs, `15` at step 4 against retail's `17`, `65`, `14`.

## Monster strikes

### Variant

A monster's strike takes the pin and the stamp on the same terms as a party member's action. 
The strike also keeps the seed's value, because Attack does not store its own, and the
camera code uses bit 1 as the shot's tilt. Across the 26 strike captures retail's pitch is `128` exactly where `ctx[+0xD]`
has bit 1 (`battle_korb2_medusa_strike` `3`, `battle_chitei2_kemaro_lv2_strike` `1`). When
it was pinned only for party seats, every monster strike was framed with the replay's
value, and half of them had the other tilt.

A monster cast takes neither, because its Magic arm stores `0` over the roll. Stamped across the
cast states, `battle_map01_lippian_kiss_of_death_mid_cast` lost `.073` of its camera.

### Gate on the strike clip

A monster strike captured on the strike loop's first pass (`0x1E` at accumulator `0`) is also
gated on the strike clip. That pass commits the clip and zeroes the accumulator, so a gate on the
age alone is met one pass before the commit, with the engine's attacker still on its idle and the
strike framing not yet armed. Example: `battle_chitei2_kemaro_lv2_strike` reads Kemaro on clip
`0x06` at cursor `-24`. The idle and walk clips (`0` / `1`) are not gated, because the
engine may use another id for them.

The clip that the gate names is the first byte of the strike stream that the picker drew
(`+0x1DF..`, its swing picks as archive entry indices). A replay on another `rand()`
stream draws other picks, so the gate was met only on a stream whose first pick happened
to be retail's. When no
stream reaches the phase, the search runs the streams again with the attacker's strike
stream set to the capture's from the seed to the end of the approach
(`RetailBattle::strike_stream_steer`,
`ActionSteer::queue` on a monster seat). The picks have been drawn by then, so the random
numbers do not change.

This is a fallback and not the general rule. Stood on the capture's stream from the start, every
strike of that seat matched the gate and the fight reached the phase rounds earlier, which moved
the strikes that a stream already reached both ways (`battle_korb2_medusa_strike` `1.000`,
`battle_doman_killer_wolf_strike` down `.019`). `battle_tower_guardian_strike` reaches its phase
on the fallback; the one stream that had reached it was lost with the Guardian's corrected cast
clip ([monster casts the drive relies
on](battle-drive-capture.md#monster-casts-the-drive-relies-on)).

## A delegated seat's stream

The auto-fill leg of `FUN_801F0450` takes a party seat with record `+0xF8 & 0x2000` and a status
in the `0x380` delegation group, such as the Evil Medallion's Rage. The seat's `+0x1DF..` stream
is then rebuilt at the round's state `0x00` from `rand()` draws that the replay does not share.
The drive puts the seat on the capture's stream from the round's fill to the strike loop
(`RetailBattle::delegated_stream`, `ActionSteer::queue` on a party seat whose bit is in
`BattleActionCtx::delegated_seats`).

Example: `evil_medallion_rage_battle` resolved `22 26 25 22 21`, five arts, and the replay's fill
drew `1F 23`. Its strike loop left `0x1E` after two swings and reached the Done band at `+361`
vsyncs, where retail's takes `+640`. Stepped frame by frame, retail's loop paces each byte as the
port's does (stage, commit on clip `0x11`, stage the next), so only the stream differed. With the
seat, the engine's band follows retail's state for state, `6..11` vsyncs early: the seed's `0x0A`
lasts `3` vsyncs where retail's lasts `9`, waiting on the previous action's clips.

## A swing staged behind the capture

### Streams that leave too early

A capture whose first swing is staged but not committed (`RetailBattle::strike_swing_pending`:
`+0x1D9 <= 1`, the queue running on past the cursor) takes the same fallback as a monster strike.
The strike loop tests the terminator at the new cursor on the pass that stages
(`0x801E3998..0x801E39AC`), so a replay that rolled one byte leaves `0x1E` on its first pass,
where retail's two bytes hold it. The search treats that exit as a miss. Re-running the state on
its last tick would stand it ahead of the first case-7 arm.

### The clip on screen

A first-pass gate keeps the RAM's frame. There the attacker stands on the strike entry at the
commit's cursor `0`, a clip that the frame on screen never showed. The history rings hold what it
did show: slot two of the clip-record ring `+0x234` (the committed entry pointer, a word a battle
frame) and of the cursor ring `+0x17A`.

On every first-pass monster strike in the library these read the arrival's idle, committed one
pass before the strike: entry `0` at cursor `0` on the displayed slot, `24` on the next, and the
strike entry at `0` on the live one (`battle_noaru_gilium_lv2_strike`'s Gilium: `0`, `0` / `0`,
`24` / `8`, `0`). The cursor walk back ([the keyframe of each
body](battle-history.md#the-keyframe-each-body-stands-on)) cannot see across a commit.

The image child therefore poses the attacker on the ring's entry and cursor, resolved through the
record's entry array `*(0x801C9348 + (slot - 3) * 4) + 0x4C`, and stands it on the position ring's
displayed pair (`RetailBattle::engine_image_displayed_clips`, `LEGAIA_SEAT_DISPLAYED_CLIPS`,
`World::seat_displayed_battle_clip`), after the camera is aligned. With the idle's `24`
the Gilium frame scores `.840`, and with its `0` it scores `.902`, which shows that the
screen has slot two.

A party member's strike loop takes the same seat. Its ring words are elements of the member's
clip table, the array `FUN_80052FA0` builds at `*(0x801C9360 + seat * 4)`, whose index is the
clip the engine plays (`ram_read::party_ring_clip`); the ring id `+0x1FB` is not, since a commit
off a reused slot keeps the old id. `battle_jou_party_vahn_chain_late` has the chain's next
arrow (table entry `16`) committed one pass back at cursor `32`, while the displayed slot still
shows the arrow before it, entry `13` at `144`, under id `0`. Posed there, the frame scores `.9897`
for `.9717`. `LEGAIA_DIAG_NO_PARTY_DISPLAYED_CLIP` turns it off.

The same seat covers other captures whose live clip is newer than the screen:

| Capture | What the rings show | `image` |
|---|---|---|
| Still on its walk, with the replay already on the strike: `battle_map02_mad_ogre_strike` | the engine's Mad Ogre on entry `7` at cursor `16`, retail's on the walk at `24`; the cursor seat refuses a clip that the body does not play | |
| A walked-in charge cast whose child keeps the gate's frame (`RetailBattle::walk_in_shot_aligned`): the three Koru mid-casts | the wind-up entry (`5` / `6` / `7`) at cursor `0` live, the run entry `1` at `136` displayed | `1.000`, with the walk's floor rings [seated](battle-effects.md#a-turning-effect-parts-banks-are-a-clock) |
| One pass into a walking body's walk arm (`RetailBattle::walk_arm_follow_aligned`): `battle_tunnelc_xain_bloody_horns_mid_cast` | the idle at `0` and `(590, 202)` displayed, the walk `1` at `16` and `(502, 192)` live | `.845`, against `.796` on the replay's idle at `176` |

In the last case, arm 0 of a walking body queues the walk clip with the `+0x1DC` bump (PROT 0952
at `0x801F72C4..0x801F72D0`), which commits it in mid-clip on the next anim tick.

Thunder Needle's arm 2 also raises the caster's node `+0x42` on the pass where it stages the
wind-up (`0x801F7760`), so the displayed frame draws Koru without the floor clip
(`RetailBattle::engine_image_displayed_floor_clips`, `LEGAIA_SEAT_DISPLAYED_FLOOR_CLIP`). The RAM
has `+0x42 = 1`, but its finished ordering table draws Koru through the dispatcher's bank 2, as
flat quads that the table renderer never emits. `koru_thunder_needle_mid_cast` scores `.987` with
that seat and `.975` without.

## Capture-band arms seat without a commit

Past the walk, a monster's capture-band module arm takes the same seat with no commit in the
window. The retake runs `2 * frame_step` vsyncs back (`display_lag_vsyncs`). On passes that the
history stores as the clamp `0x2BC`, the frame step reads `3` where the passes ran `4`, so the
replay's frame stands short of the screen, while the rings give the keyframe that it showed.
Evidence grade: `capture`.

Example: `cort_evolved_card_doomsday_mid_cast` holds Cort's clip `7` on a cursor ring of
`128, 96, 64`: `32` a pass, which is `8` a vsync over four-vsync passes. The retake drew `80`, and
the ring's `64` is worth `.103` of `image`. The seat also raises
`battle_teien_berserker_stone_circle_mid_cast`, `battle_nilboa_neo_grude_power_up_mid_cast` and
`battle_taiku_thermo_void_accessories_mid_cast`, and lowers no state by more than `.002`.

Two other gates stop where the replay's accumulator reads the RAM's, so their frames carry the
RAM's keyframe, two passes past the screen, and take the same seat:

- **A monster cast's accumulator gate**, commit or no commit, because the cursor seat refuses a
  one-shot clip. `battle_gimard_tail_fire_a` has accumulator `432` beside cursor `224` on both
  sides, since the `0x2A` exit pass adds nothing to the accumulator ([the camera's
  prologue](../../subsystems/battle-action.md)). With that pass counted, the replay stood at
  cursor `216`, closer to the displayed `208`, and scored `.982` for that reason. On the ring's
  slot the two Tail Fire frames read `.985` and `.979`, and Gimard's tail matches.
- **A monster's Spirit / Item band.** A class-`0` Heal or Hyper Heal commits its cast clip at
  `0x3D` and plays it through `0x3E` on the gate's accumulator.
  `battle_ropeway_orb_heal_mid_cast`'s cursor ring reads `40, 24, 12`. The screen shows the Orb on
  `12`, still facing the camera, where the RAM's `40` has turned it and raised its arms. On the
  ring's slot it scores `1.000`, and so do `battle_balden_orb_v2_hyper_heal_mid_cast` and
  `battle_jou_vera_v3_heal_mid_cast`.
