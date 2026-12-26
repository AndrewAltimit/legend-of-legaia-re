# Battle states: ease-out camera cases

Part of the [retail comparison corpus](../retail-compare.md): the captures behind the [ease-out
camera rules](battle-camera-ease.md). Each section names a clock or a value that places the
capture, how the harness seats it, and what still differs.

| Group | Sections |
|---|---|
| Start of the ease | [Far option](#no-clock-under-the-far-option), [glide start pose](#glide-start-pose), [settle arm](#yaw-base-in-the-settle-arm), [parked approach](#parked-approach-0x19), [summon archive](#wait-for-the-summon-archive), [opening](#battle-opening) |
| Clocks | [Frame step](#the-frame-step), [action in flight](#frame-step-of-an-action-in-flight), [capture-band hold](#frame-step-of-a-capture-band-hold), [pass not yet run](#entries-for-a-pass-not-yet-run), [close-up accumulator](#close-up-accumulator), [flash age](#flash-age-on-the-battle-frame-cadence), [idle loops](#idle-loops-and-the-accumulator) |
| Tables and focus | [Close-up focus](#close-up-focus-and-cursor-lag), [re-armed tables](#re-armed-step-tables), [pose offset](#pose-offset-of-two-frames) |
| Effects and numerals | [Ray bursts](#ray-bursts), [combo cluster](#landed-combo-cluster), [damage numerals](#damage-numerals), [ray fan](#ray-fan-of-the-invoke-clip) |
| Bodies and the random stream | [Counterattacks](#counterattacks), [approach end](#approach-end-position), [bystander's sway](#push-from-a-bystanders-sway), [spell damage](#random-spell-damage), [seed search](#seed-search-of-a-drive) |

## No clock under the Far option

`battle_noa_miracle_art_combo` is captured in a component strike `0x1E` with Battle Camera Far
(`0x800846C0 = 2`). Under Far the yaw counter `ctx[+0x6DA]` is frozen at the Attack branch's
`0x200`, and the accumulator `ctx[+0x87C]` counts only from the component clip's commit, so no
word says how long retail's camera had been easing off the input close-up.

Its endpoint is the engine's case-7 target to within the pose phase of the two combatants: TR z
`4915` matches, the focus midpoint is `33` units off and the yaw `31`. At the capture's
accumulator the engine's swing clip is about two frames further into its lunge than
retail's body pair shows. The yaw endpoint stays unaligned, because it carries
Noa's heading, which the strike band turns onto the target's body pair every pass.

The two eases have progressed equally far (`587` and `589` units short of the endpoint)
but approach it from opposite sides. Retail's step table climbs (`+66` a pass, live `1191`). The engine's starts at
`3240`, where the commit's case-9 framing left it, and descends (`2360`), still carrying part of
the close-up's pitch. In the frame this shows as the stage turned some 100 degrees. The queue is
not the obstacle: the drive replays the player's entry from the saved command string.

## The frame step

The walker adds `increment * frame_step` a pass, with the step rebuilt each frame from the
duration history at `0x80084098` (`frame_step`). The summon close-up's `a3 = 3` lands every pass
at step `3` and trails its target by `14` units at step `2`, and the captures divide that way:
`theeder`, `gizam` and `nighto_summon_mid_cast` were saved on a step-`3` frame and read landed,
and `freed` and `swordie` on step `2` and read the lag.

The capture's step can be recovered, because the frame driver keeps the last sixteen frame times
in RAM ([battle](../../subsystems/battle.md#the-battle-frame-step-is-the-frames-own-cost)) and the
step is their maximum. A capture in `0x33` / `0x34` whose step is not the engine's `2` has the
drive install it while the engine sits in that state (`RetailBattle::frame_step_seed`,
`LEGAIA_BATTLE_FRAME_STEP` for the image child). `theeder` and `nighto` then read `image` `1.000`.

Two kinds of replay keep the default step:

- Pad drives, which play every earlier round through the same states. Seeded there,
  `battle_vahn_tri_somersault_super`'s drive reached its round 380 ticks later (camera down
  `.201`).
- A replayed cast in the module states `0x35` / `0x36`. With the camera's tweens kept in display
  frames under any step it measured mixed (`gimard_burning_attack` `image` `+.022`, `camera`
  `-.026`).

<a id="the-close-ups-focus-is-three-passes-behind-the-cursor"></a>

## Close-up focus and cursor lag

Case `0x12` focuses on the caster's body pair `+0x3C` / `+0x40`. The action state machine ticks
before the draw, so a pass frames the pair that the previous pass's decode (`FUN_8004998C`) left.
The displayed frame is two passes behind the RAM's cursor, so its framing used the pose
three passes back: slot `3` of the caster's cursor ring `+0x17A`, and not the live pair.

This holds whenever the state was saved. A state saved after the draw holds the live pose's pair
(`gimard_summon_start`: body pair `(117, -446)` is the decode of ring slot `0`, the live focus
`(115, -449)` slot `1`'s). One saved between the ticks and the draw holds the previous pose's
(`gizam_summon_mid_cast`: Noa's `(597, -795)` is slot `1`'s while the cursor reads `124`).

The harness decodes the slot-`3` pose from the caster's RAM stream (`framing_body`), and
the image child sets the close-up's focus to it (`LEGAIA_BATTLE_SUMMON_FOCUS`,
`BattleCamera::align_summon_focus`) wherever the tween lands inside a pass.
`gizam_summon_mid_cast` reads `image` `1.000`; the two or three units of focus had drawn Noa two
pixels right.

The eye has its own history the same way. Case `0x12` re-arms the close-up from the live eye
every pass, and on step `2` the walker adds `2 * ceil(gap / 3)` a pass, an even amount, so a unit
of parity never leaves the chain: a replay that set out one unit off retail stays one unit off
however far it walks. `gimard_summon_start`'s walker tasks hold retail's eye `z` at `2161`, `2085`,
`2009`, `1931` on four passes (the endpoints `2048`, `1971`, `1894`, `prescale(0x680 - 3 * acc)`,
agree with the replay's); the replay walks `2162`, `2086`, `2008`, `1932`. Every endpoint, every
increment and every step matches, and only the start differs. The harness reads the displayed
pass's eye off the tasks (`walker_tasks::displayed_raw_pose_on`, `RetailBattle::summon_eye`) and
the image child stands the close-up's eye on it (`LEGAIA_BATTLE_SUMMON_EYE`,
`BattleCamera::align_summon_eye`). `iota_summon_mid_cast` `.9885` to `1.0000`,
`mule_summon_mid_cast` `.9745` to `1.0000` (its creature's apparent pose gap was this unit),
`gimard_summon_start` `.9885` to `.9997`, `juggernaut_summon_mid_cast` `.9927` to `.9999`.
`LEGAIA_DIAG_NO_SUMMON_EYE` turns it off.

<a id="a-re-armed-table-whose-endpoint-the-pass-moved"></a>

## Re-armed step tables

The magic-capture fade `0x6F` re-arms case 6 on every pass, as the `0x6E` branch does
(`jal 0x801d5854` with `a1 = 6` at `0x801E501C`), so its displayed frame is walked back
with the re-arm's step, which grows with each pass back. The pass first ramps the framing
depth `ctx[+0x6D0]` down by `16 * step`
(`0x801E4FFC..0x801E5014`). The pass before the RAM's therefore chased a TR z endpoint
`prescale(16 * step)` further out, and the walk-back widens that component's gap by as much
(`capture_fade_end_shift`). The yaw endpoint moves with the counter's drift as well ([yaw of a
case-6 framing](displayed-frame-shots.md#a-case-6-framings-yaw-walks-with-the-counter)).

| Walk-back | State | Result |
|---|---|---|
| Re-arm's share, fixed endpoint | `zora_glare_petrify_pre` | TR z `4910` (`.971`) |
| The table's own increment | `zora_glare_petrify_pre` | TR z `4883` (`.996`) |
| The table's own increment | `battle_map01_gomboo_steal_mid_cast` (yaw `21` a unit, `183` to go at step `3`) | yaw at `126`, where it drew `147` units back; the backdrop eight pixels across |
| Re-arm's share, endpoint widened | both, and `battle_bubu2_wailing_bird_power_up_mid_cast` | `image` `1.000` |

A capture that reads `0x70` may still be this pass. Once the load is done, `0x6F` stores `0x70`
and module arm `0` in the pass that ramped and re-armed (`0x801E5024..0x801E5048`), and every
`0x70` pass pins the style `ctx[+0xD] = 1` ahead of the module tick (`0x801E50CC`). Arm `0` under
another style, with the yaw increment that the RAM's own pass re-armed, therefore walks back as
the fade (`capture_fade_exit_pass`). Evidence grade: `disassembly`.

Example: `battle_stone_gizam_v2_water_column_mid_cast` (style `0`, yaw `15` with `130` to go at
step `3`). On the fade's walk its ghost pose is at yaw `3912` and TR z `4485` (`3903` / `4572`
on a fixed endpoint). The near-camera test then leaves the second monster solid, as retail draws
it (seat `3`, `1152` from the test point against a radius of `1143`). It had ghosted on the edge
(`1143`) and was drawn too faint to show.

<a id="a-park-lasts-as-long-as-retail-sat-in-it"></a>

## Parked approach (`0x19`)

In `battle_gaza2_park_0x19_summon_melee`, captured live, Gaza's fallback Move clip ends short of
its target and the action stays in `0x19` indefinitely. By the save the case-6 tween had long
landed (step-table increments `1`, the live yaw eight units behind its endpoint) and the yaw
counter had drifted to `0x9AC`.

The engine completes the approach instead. The drive takes the first `0x19` tick whose accumulator
reads retail's `72`, nine frames in, while the ease is still closing on the monster's seat (pitch
`34`, TR z `5017` against `5324`). A linear glide lands by frame twelve, and so scores better
against a pose that retail reached only by parking. Reproducing the park would mean reproducing
the defect that froze it.

The framing matches. Case 6 on the state's own inputs (Gaza at `(-785, 39)` facing `1056`, yaw
base `2476`, depth `3328`) gives the step table's yaw `1420`, TR `(0, 0x500, 5324)` and focus to
the unit (`gaza2_park_action_framing_matches_the_retail_step_targets`). The `camera`
channel is lower because the engine's Gaza is still walking (its focus is at `z = 830`
against the stalled `39`) and because the yaw base has drifted.

<a id="a-glide-starts-where-the-last-one-left-it"></a>

## Glide start pose

`nivora_duel_mid_blazing_slash` (Gi's cast, state `0x6E`) is part-way through case 6's ease onto
its target. The engine's target matches to the unit (yaw `0x6DA - facing = 2058 - 2103`,
step-table yaw `4051`, TR z `4915`), and the two eases stand at the same point (live TR z `4368`
on both sides).

The yaw differs because the ease starts elsewhere. The step table's increments put retail's start
near `1720`, a shortest arc down through the wrap to `4051`. The drive gives `0x6E` the engine's
`0x0C` framing at `2620`, a shortest arc up. No word in the state records the camera
before the cast, so the start cannot be seeded. The image child is aligned to the displayed pose,
two passes short of the RAM's ([the displayed frame](displayed-frame.md)).

<a id="a-yaw-base-the-settle-arm-zeroes"></a>

## Yaw base in the settle arm

`shiny_refactor_gimard_levelup` is held in the Done band's `0x51` after Gimard's breath killed its
victim. The step table's endpoints are case 6 on the caster (yaw `ctx[+0x6DA] + 0x800 - facing`,
`TR (0, 0x500, prescale(0x800))`).

The counter `ctx[+0x6DA]` is zeroed during the settle. PROT 0903's arm 12 calls case 8 on the
caster every pass (`jal 0x801D5854` with `a1 = 8` at `0x801F761C`). Over a dead victim whose
render word `+0x04` is still fading, that is case 8's dead-target arm, which stores `0` over
`ctx[+0x6DA]` (`sh zero,0x4(t0)` at `0x801D6B1C`). A write watch from
`shiny_refactor_gimard_plus35` (the same run, arm 9) shows the prologue's drift and the zero
alternating each frame through the settle. The Done band therefore reads only the drift since arm
12 ended (`56` at the capture, 54 vsyncs at step 2).

Arm 12 lasts as long as that fade. It also halves the victim's animation rate on every pass
(`+0x21D = scalar >> 1`, past the countdown's `bgtz`), which slows the dead victim's knock-back
clip, and it waits for the render word to reach zero after the clip lands.

The remaining
difference is the caster's facing. The cast turns the caster toward the victim's seeded
position, and the state has the victim's position after its knock-back and not at the
start of the cast (`4038` retail against `3983`). This cannot be seeded.

<a id="a-counter-is-the-rounds-last-turn"></a>

## Counterattacks

Inside a party seat's attack band, `ctx[+0x274]` names the monster whose swing a counter answers;
on a member's own turn it reads the member's own seat. Every combatant that still has a live
initiative key ranks behind that monster's turn and had not acted by the capture. For a
counter capture the seed therefore treats every living combatant except the counterer
as not yet having acted
(`RetailBattle::counter_capture`).

`battle_vahn_tri_somersault_super` is Vahn's Super Art played as a counterattack. The third
monster's key is not spent (`+0x16C` `235`), but `ctx[+0x274]` reads `4`, the second monster's
turn. With every spent key sat out, the drive reaches the counterer's strike loop through Vahn's
own turn, and the case-7 two-shot reads retail's yaw `799` and its focus to nine units. Played
with every key live, the drive waited many rounds for a counter on the capture's seat and cursor
and took one off another monster on the far side of the party. With only its own key left, the
third monster walked some `600` units off retail's ground before Vahn's turn.

<a id="a-ray-burst-a-pass-short"></a>

## Ray bursts

The melee ray burst (table codes `0` / `9`, records `0x801F5484` / `0x801F54B4`) grows its morph
lane `+0xA0` by `0x155` a vsync and ramps its depth-cue level `+0x78` by `0x100` a vsync, starting
on the pass that seats it. The replay seats it on a pass of its own. The image child seats both
words taken back over the two-pass lag, since the part tick writes them and not the draw. A lane
on its `0x1000` clamp gives no age and is left alone, and other morphing parts are left to the
replay. Example: `rim_elm_gimard_victory`'s lane reads `0xFFC` in the RAM (`2728` on screen),
where the replay's had grown to `2387`.

The burst has no velocity, so its position `+0x14..+0x18` is the RAM's on every frame that drew
it, and the image child seats that too. This is also done for a ramp younger than the lag.

| State | Burst |
|---|---|
| `battle_melee_hit_spark` | level `0x900` against a six-vsync lag; `(-5, -330, 368)` where the replay's stood at `(-4, -330, 378)` |
| `battle_garmel_party_gala_flying_knee_mid` | began three vsyncs before the RAM's pass on a six-vsync lag. The state's own ordering tables (`ot-raster.py`) put its rays at the RAM's position, three pixels left of the replay's point (`.996`) |
| `battle_garmel_party_noa_lizard_tail_mid` | `.999` |
| `rim_elm_gimard_victory` | unchanged by the position |

<a id="a-combo-cluster-that-landed-early"></a>

## Landed combo cluster

The cluster's glide record retires on the pass that snaps it, and keeps its last `elapsed`. A
capture saved a pass or more later therefore reads a landed table while its frame still shows the
slide. In `battle_gimard_tail_fire_b` both packet pools draw the `DAMAGE` label at rest on
`x = 208`, and the frame shows it on `228`.

The cluster opens the pass after the damage write that pushes the numeral (`FUN_801E805C`), so the
newest numeral's ring timer `ctx[+0x85C]` gives its age, less two passes and less the display lag
(`combo_cluster_timer_seat`; `image` `.999`).

<a id="a-numeral-that-sank-instead-of-rising"></a>

## Damage numerals

### Anchor and size

Retail's floating value rises `3/2` of its ring timer above the struck actor's display trio,
toward `-Y` (`FUN_801DF6B8`, `0x801DF780..0x801DF7B4`). The square's half-extent is half the ring
timer in view units, added after the camera matrix has scaled the centre.

The hosts project it through their draw matrix, which ends in the Y flip that cancels the models'
own (`battle_numerals::popup_square`). With the anchor unflipped, the numeral moved down through
the floor and off the bottom of the stage, so no engine frame of a landed hit showed the figure
that retail's shows at row `32`. With the half-extent passed through the 4x stage scale too, it
stood at the 24-px cap from its fourth frame, where `battle_melee_hit_spark`'s two packet arenas
draw one `15` at `18` and then `22` px.

<a id="a-numeral-aged-on-the-replays-clock"></a>

### Age

The readout `FUN_801DF6B8` runs once a pass in the first body's draw tick, ahead of every pose
decode. It lifts the numeral by `3/2` of the ring timer before the pass's step
(`0x801DF784..0x801DF7B4`), steps the timer by `0x10 * step` (`0x801DF7B8..0x801DF7C8`), and reads
the trio that the previous pass's decode stored. A PCSX-Redux film of `rim_elm_gimard_victory`
(`autorun_drawn_pose_film.lua`) shows that order on every pass: flip, anim ticks, readout,
decodes.

A capture saved after its pass's readout therefore drew, on the frame on screen, the timer less
the display lag and the pass's own step. The image child seats the newest popup's age
off the ring (`popup_age_seat`, `LEGAIA_SEAT_POPUP_AGE`), and no other value. The
renderer reads the struck body's
trio on every draw, so the anchor is the frame's own.

Example: `battle_melee_hit_spark`'s `15` has timer `288 - 16 * (6 + 3) = 144`, age `9`. In
the replay the hit came two vsyncs early and its popup had age `11`, over a trio one of its
passes
newer (Y `-371`), so the numeral stood about `18` px above retail's. Once the step seed
gives the struck reaction retail's displayed cursor (`36`, readout trio Y `-335` off the
pass at `24`),
the trio is retail's: the engine's Gimard at the RAM's cursor `60` reads `(-3, -461, 498)` against
the RAM's `(-2, -461, 492)`. An anchor taken back to the frame on which the replay's popup
had age `9` used the cursor-`12` trio (Y `-284`) and drew the `15` about nine pixels below
retail's.

<a id="a-numeral-read-off-retails-own-packets"></a>

### Cells from the packet arenas

**A numeral taken from retail's own packets.** Both packet arenas contain the readout's
digit quads (`POLY_FT4`, colour `0x2C808080`, a 24-texel cell of glyph row `v = 64`), so
the numerals of the two newest passes can be read directly. The
arena linked into the newest ordering table (`DisplayPhase::newest`, walked back from the quad's
tag links to a bucket) is the newer one. Cell width does not distinguish them, since the
24-px cap
can shrink a growing square (`battle_gimard_tail_fire_a`: `24` px in the older arena, `23` in the
newer).

A frame one pass back draws the older arena's cells. A frame two passes back steps each corner and
the extent back by the older pass's own move (`displayed_popup_cells`, `LEGAIA_SEAT_POPUP_CELLS`).
If the newer numeral is already on the rest row `32`, its rise cannot be computed, so
`battle_melee_hit_spark` (`32` against the older `49`) uses the age rule. `battle_gimard_tail_fire_a` scores `1.000`,
`battle_gimard_tail_fire_b` `.999`, and `rim_elm_gimard_victory` is level.

The arenas carry every numeral that the ring still draws, so a chain's earlier hit resting on the
row sits beside the newest one still rising. The rest-row test reads each cell against its own
older cell. Example: `battle_jou_party_vahn_chain_late` draws `346` on row `32` beside `464` at
`y = 60` / `83`. A test on the whole run took the resting `346` for the rising numeral, dropped
both, and drew `464` alone off the age seat.

<a id="every-live-numeral-cell-by-cell"></a>
<a id="two-passes-back-the-renderers-own-law"></a>

### Two passes back

A cell at the cap moves with the anchor's projection alone and its width with the cut's parity
(`0x801DF930..0x801DF9C8` trims to `23` or `24` px), so stepping its corners back cannot say how
it moved: the resting `346` stepped to `x = 97`, where retail's frame draws it at the older pass's
`93`. A frame two passes behind the RAM therefore takes `FUN_801DF6B8`'s layout
(`displayed_popup_law`, `LEGAIA_SEAT_POPUP_LAW`):

1. Match each numeral that the newest arena drew to its ring slot: a live slot by its value, and a
   slot that the newest draw retired by the leftover run.
2. Stand its timer back by the steps of the two newest passes.
3. Take its anchor as the struck body's display trio off the actor's ring slot behind the
   displayed pass (the framing's slot, [shots armed after the displayed
   frame](displayed-frame-shots.md#a-shot-armed-after-the-displayed-frame)).
4. Project it under the image child's own camera, which stands on the displayed pass's walked-back
   pose.

`battle_jou_party_vahn_chain_late` scores `1.000`, `battle_garmel_party_vahn_hyper_elbow_mid`
`.999` and `rim_elm_gimard_victory` `.996`. `battle_gimard_tail_fire_a` and `_b` lose `.003` and
`.002`: their single numeral stands two to three pixels left of retail's on a knockdown whose ring
trio the projection reads off the engine's camera.

<a id="a-frame-step-the-replay-does-not-run"></a>

## Frame step of an action in flight

The step seed (`RetailBattle::frame_step_seed`) also covers an action in flight whose newest
passes left the default step inside the history. `battle_melee_hit_spark`'s passes ran step `3`,
where an action plan runs the default `2`.

The capture's own history says where the run began. Vahn's cursor history advances `12` a pass for
the newest eight passes and `8` before them (rate `4`, the art's halving), and the frame history's
entries pass `0x1FF` for nine. The seed holds the step back until the acting body's clip reaches
the cursor that the run's opening pass read (`RetailBattle::step_run_start`, art clip `0x11` at
cursor `24`, `BattleState::frame_step_seed_from`). That puts Vahn's cursor (`104`) and Gimard's
reaction cursor (`36`) on retail's displayed frame.

Two histories are not seeded:

- One that never left its step. Over the whole state it measured both ways
  (`battle_noa_miracle_art_combo` step `3`, up `.010`; `battle_vahn_tri_somersault_super` step
  `4`, down `.094`).
- A run on the base clip `0`, which belongs to no swing (`cort_evil_seru_magic_mid_cast`'s
  state-`0x6F`
  run lost `.033`).

The step seed alone cost `.003`. The struck reaction's ray burst (record `0x801F54B4`) was drawn
shorter, because its lane weight is the replay's own clock and the table-form parts ticked once a
vsync. On the battle pass's part tick ([effect-vm](../../subsystems/effect-vm.md)) the burst
seated on the reaction's commit pass reads wait `0x60` and lane `0xFFC` on the displayed frame.
Two passes later that clock gives the capture's RAM, wait `0x30`, level `0x900` and a clamped
lane, and the state scores `.908`.

<a id="a-capture-band-hold-on-a-step-the-replay-does-not-run"></a>

## Frame step of a capture-band hold

**A capture-band wait with another frame step.** The `0x6E` branch arms case 6 again every
pass and the walker steps once a pass, so the progress of its glide depends on the number
of passes. The end of the wait, however, depends on values that count vsyncs (the yaw
counter, the depth ramp). A `0x6E` / `0x6F` capture whose newest passes left the default step has the seed install
that step on `0x6E` (`RetailBattle::frame_step_seed`). The seed applies to the replay's own
frames; the image child uses the displayed pose in any case.

Example: `battle_map01_gomboo_steal_mid_cast`'s newest seven passes ran step `3` (ring entries
`575..585` hsyncs against the lone member's `~490`). At the default `2` the replay's eye was at
TR z `4806` against retail's `4717`.

<a id="a-pass-to-come-is-no-pass-of-the-run"></a>

## Entries for a pass not yet run

A replay runs on the party's step only when the capture's sixteen-entry history never left it
(`RetailBattle::replay_keeps_default_step`). A capture saved inside the frame's `VSync` wait
already holds the newest entry, for a pass that has not run. The driver stores the duration (a
long frame as the clamp `0x2BC`, `0x800170A8`), reads its step into `0x1F800393`, and copies it to
`0x1F800392` only after the wait (`0x80017170..0x800171D8`).

If the step bytes disagree and the newer one is the newest entry's step, that entry
belongs to a pass that has not run yet, and the run is counted from the one before it
(`ran_step_run`). Only this test reads it: applied to every reader of the run, it cost
`battle_map01_lippian_kiss_of_death_mid_cast` `.019`.

Example: `battle_ropeway_party_gala_flying_knee_late` has a clamp under bytes `3` / `4` over
fifteen step-`3` entries, and its cursor rings advance `24` a pass. On the default `2` the replay
crossed Gala's hit keyframe a pass early, so the struck monster drew its reaction at cursor `16`,
where retail's frame is the commit pass.

<a id="a-spells-damage-is-a-draw"></a>

## Random spell damage

`battle_gimard_tail_fire_a` / `_b` show Tail Fire's `16` on retail's Vahn and the engine's `7`.
The summon-magic roll and the finisher's no-damage floor are `rand()` draws, and Vahn holds the
Spirit stance in both (the doubled defence and the guard halve). The figure is one result of the
random stream and does not test the kernel.

<a id="an-effects-life-against-the-flash"></a>

## Ray fan of the invoke clip

In `meta_summon_mid_cast` (`0x34`, the flash-in nine vsyncs into its ramp) retail still draws the
invoke clip's ray fan (21 `POLY_GT3` on the battle effect page `0x27`, CLUT `0x770E`) over the
flash. The engine's fan is one table-form action scene that spawns on the cue tick, a tick before
the flash, and its last ray draws at scene frame `29`. The gated frame is frame `30`, one past it.
Both clocks run in vsyncs (the fade one per tick, the scene's waits drained `8` a tick), so the
fan's program ends earlier than retail's for a reason that the capture cannot show.

<a id="the-close-ups-accumulator-is-a-second-clock"></a>

## Close-up accumulator

A summon capture in `0x33` before the flash is placed by the close-up's accumulator `ctx[+0x87C]`.
Once the flash-in is up the gate is the fade actor's age, and the invoke clip's first effect
record spawns the flash, not an accumulator value. Every such capture reads case `0x12`'s target
for its own accumulator, so the framing law holds. The engine's accumulator differs from retail's
at the gated instant for two reasons:

- **Value at the spawn.** Retail's is `248`, `256` or `264` when Vahn's flash spawns
  (`accumulator - 8 * flash age` across the step-`2` captures). The engine's vsync-paced clip
  spawns on `264` every time. Retail's passes are two or three vsyncs long and both clocks move a
  whole pass at a time, so the value depends on the frame steps. Left alone the engine stood `0`,
  `8` or `16` ahead (TR y `+0` / `+16` / `+32`, TR z and yaw in proportion).
- **Pass boundary.** A capture is the state after a whole pass, in
which the accumulator and the camera walker have both just stepped. The engine adds `8`
every display frame but moves its camera only once per frame step, so a gate met between
two camera steps has a pose up to two frames of accumulator old. On a step-`3` capture, where the three-frame tween lands every
  pass, that is the whole difference (`gizam` one frame, `theeder` two).

Both are aligned once the gate holds (`PhaseGate::accum_align`, the `k` suffix of
`LEGAIA_CAPTURE_GATE`; `BattleCamera::align_close_up_accum`). The close-up is linear in the
accumulator and re-armed every pass, so its eased pose is behind the target by a constant
and can be shifted from the accumulator of the last camera step to retail's. Two more
values are carried with
it:

- The pitch ramp `ctx[+0x26E]` runs beside the accumulator until its cap, which pitches an early
  `0x33` capture (`theeder` stood two frames of ramp short without it).
- The yaw keeps a constant off its law, a unit more or less by where the idle orbit stood at the
  dispatch, and takes the state's in the same way (`orb_summon_mid_cast` `exact` `.898` without
  it, `1.000` with it).

A gap wider than one three-vsync pass (`24`) is left for the channel to read. The image gate takes
the display lag off the value, as it does off the flash's age. The summon close-ups then read
their framing (`freed`, `iota`, `meta`, `orb`, `swordie` and `gizam` exact). The rest still differ
in the caster's body pair, from which the focus and the heading are read.

<a id="a-spell-caster-close-up-walks-its-accumulator-back"></a>

### Spell caster

`FUN_801DC0A0` cases `7` (`0x801DC6F0`) and `0x13` (`0x801DCDA0`) re-arm the magic band's shot on
every pass with `TR.z = ctx[+0x87C] + ctx[+0x6D0] * 2 / 3` and a one-frame tween. The walker lands
within the pass, and the table has no gap for the walk back to undo. The accumulator is the
clock: the prologue adds `8 * step` a pass, so the displayed frame stood nearer by the passes of
the lag (`camera_align::spell_close_up_tr_z_back`, applied only where the RAM's TR.z is that law
over its own words). The Theeder Thunderbolt film shows the dolly at `25` or `26` a step-`2` pass.

`battle_cave01_theeder_thunderbolt_mid_cast` has accumulator `64` over depth `3072` (`3379`),
and its screen stood on `3328`, where the near-camera Vahn is drawn: `image` `1.000`
(`nighto_v3_eye_beam` `.996`, `pump_bat_windcutter`).

<a id="on-the-battle-frame-cadence-the-flash-is-aligned-too"></a>

## Flash age on the battle-frame cadence

With `LEGAIA_BATTLE_FRAME_CADENCE=1` the replay steps its flash with the pass, a frame step of
vsyncs at a time. The ages on which it can stop are therefore the spawn pass's plus whole frames,
while retail's frames vary in length. `mule_summon_mid_cast` shows age `29`, where the replay's
step-`2` passes hold `28` and `30`. The flash ramps `0xFF / 20` a vsync, enough to lift the whole
frame out of the image tolerance (`.017`). Once the gate is met, the flash is run again
from its spawn to the capture's age (`PhaseGate::align_fade`, together with the
accumulator alignment). A flash more than one step off is not changed.

The age reading depends on the clock, because the block's delay keeps its landing overshoot and
the landing tick's step is not in RAM. The battle-frame replay takes the capture's step
(`nighto_summon_mid_cast`, delay `-1`, duration `14`: `24` vsyncs). The per-vsync replay keeps the
smallest step that the overshoot allows (`25`), on which its gates are matched (`summon_fade_on`).
The reading counts the spawn pass's step, as the engine's fade does, since the actor ticks on its
spawn pass.

Two states read that pass differently:

- `zenoir_summon_mid_cast`'s camera has the module's dolly `178` short, one step-`2` pass. On the
  `battle_kor_spoon_strike` Zenoir film the dolly against the flash-out's age matches retail (TR z
  `11238` at age `24`, `10704` at `30`, `8034` at `60` on both sides), so the dolly keeps the
  fade's clock. A single state does not show how long its own CD seek delayed the module,
which decides the position of the dolly at a given age.
- `mule_summon_mid_cast` showed the invoke's ray fan still up because its fan was halted a pass
  before the RAM's ([rotation of turning effect
  parts](battle-effects.md#a-turning-effect-parts-banks-are-a-clock)).

<a id="a-wait-lasts-as-long-as-the-stream-took"></a>

## Wait for the summon archive

### Holding the poll

`flute_lippian_midcast` and `flute_spikefish_midcast` are captured in `0x32`. The state runs case
6 on the caster every pass (`0x801E4984`) and holds until the summon archive read that `0x29`'s
route arm queued (`jal 0x8003EC70` at `0x801E463C`) is done (`FUN_8003DE7C(1)`, `0x801E498C`). The
route arm stores the summon close-up's depth `ctx[+0x6D0] = 0x600` (`0x801E4604`) and falls
through to `0x29`'s own case-6 call (`0x801E4748`), so the step table of a `0x32` capture already
targets it: TR z `2457` = `prescale(0x600)`, the live word `4279` one pass into that ease.

The engine's poll is ready at once, so its `0x32` lasted only the entry tick, on which its
camera did not step. Its frame was still on the way to `0x29`'s target `prescale(0xC00)`. The gate
(`PhaseGate::camera_pass`) holds the engine's poll busy until its camera has run one pass in the
state (`PhaseGate::steer`), which puts both step-table endpoints on retail's.

Neither clock places the capture further. The accumulator (`96`; the engine's is `184` on entering
the state) counts from the caster's last idle wrap, and the yaw counter (`0x818`, 24 frames since
the seed) is the value that the engine's reads on entering the state. The channel still reads the
start of the ease: retail's pitch `10` and TR y `1250` climb onto the target from below, and the
engine's come down to it. That is camera history from before the item command, which the capture
does not record. The image gate takes the displayed frame two game frames older, the pass that
entered the state, so it leaves the hold off.

### Start of the ease

Both sides start the ease from retail's pose (`RetailBattle::cast_glide_aligned`), the in-action
alignment applied to the one cast state whose camera is an ease. The headless seed starts from the
live pose, which the channel scores, and the image child from the displayed one, the live pose
walked back two game frames along the step table (`displayed_cam_live`). With the RAM's pose,
`flute_spikefish_midcast`'s frame loses `.100`.

The table was also armed only one pass earlier. The route arm re-arms case 6 on the close-up depth
on the pass that stores `0x32`, and the pass before it was still moving to the seed's depth
in `0x29` (`FUN_801F0348`, `prescale(0xC00) = 4915` here). Walked back two passes along the
close-up table, the eye was at `5083`, beyond that endpoint and further out than the camera ever
was. The near-camera Gobu Gobu was drawn smaller than retail's, and the frame read `.937`.

The walk-back therefore steps onto the earlier table at the pass that would cross its endpoint
(`summon_route_prior_end`). That puts the eye one pass back and one `0x29` step short of `4915`
(`4591`), while the yaw, whose endpoint the arm left alone, walks both passes. Both states read
`1.000`.

<a id="an-opening-sampled-after-the-sweep"></a>

## Battle opening

`v0_1_battle_start_tetsu` (flow `0x14`, past the intro timer) is taken once the engine's entry
sweep and then its intro-name hold are over. Retail runs them in that order, since the battle tick
that draws the names starts only after the sweep. The camera matches on both sides. The frame
differs in Tetsu's idle clip, sampled at whatever phase of its loop that time gives; the capture
has no word for the idle phase.

<a id="an-approach-that-ends-a-step-later"></a>

## Approach end position

`player_steal_skeleton_pre` is captured in `0x1E` with Vahn at `(-195, -214)`, where his
approach ended, and the seed places him there. The range law
([battle-action](../../subsystems/battle-action.md)) measures his live pair against the skeleton's
body pair and, for a size class of `3` or more, against `size << 4`, which is `352` for the
skeleton's `22` (both sides read the same class).

On the capture's own pose the metric reads `361` (Vahn's `+43` reach offset over the `318` to body
`(20, 20)`): out of range, in a state that only an in-range check enters. Retail's check passed
with the two at least nine units nearer, on another pose of the skeleton or before the separation
pass moved them, and the capture does not say which.

The anim tick tests the range again. `FUN_80047430`'s in-range back-off (`0x80047C3C..0x80047D1C`,
[battle-action](../../subsystems/battle-action/port.md#where-an-action-leaves-its-combatants))
steps the acting attacker of an Attack back along its facing for as long as the range law reads in
range, which leaves a strike loop's attacker just outside its reach. The replay's Vahn stops `8`
units off his captured pair with it and `42` without it, and the phase seat ([the ground at the
phase](battle-walks.md#the-ground-at-the-phase)) stands him on it ([ease-out
cameras](battle-camera-ease.md)).

The second skeleton, away from the action at `(56, -622)`, is ghosted in retail's frame. The
near-camera ghost pass measures it `1172` units from its point on the view axis, on the radius
`dist / 4` itself. The pass reads the camera that the frame draws, and the image child aligns the
glide onto retail's live pose after the tick has run the pass on the engine's own. It
therefore runs the pass again on the aligned pose if every component took retail's value
(`World::refresh_battle_camera_ghost`). With the unaligned glide the skeleton was solid.

<a id="a-push-a-bystanders-sway-deals"></a>

## Push from a bystander's sway

The separation pass runs on every battle frame straight after the action state machine
(`jal 0x801E295C; jal 0x80051078` in `FUN_80046A20`, gated only on the command-flow byte `0xFF`
and the running battle-end signal). It pushes a pair whose body pairs come within
`(640 + 704) / 6 = 224` along their bearing (`FUN_80050BB8`). A bystander's idle loop moves its
body, so a replay whose idle runs on another clock can push a pair that retail did not.

In `theeder_summon_mid_cast` (`0x33`, before the flash) Vahn and the third Gilium are seated on
their captured pairs at the dispatch. At the capture retail's pair reads `230`, no push. The
replay pushed both `16` units apart during the invoke clip, because the Gilium's sway put its body
some `45` units nearer Vahn than retail's does, under the threshold for two frames.

The cast replay is therefore run twice. The first run measures how far each bystander's idle loop
advances between the dispatch and the phase (`EngineBattle::idle_advance`). The second winds each
loop back by that much from the capture's cursor at the dispatch
(`RetailBattle::with_inflight_idle`, `InflightCastSeed::idle`, the third `;` field of
`LEGAIA_BATTLE_INFLIGHT`). Nobody is pushed, every live pair is the captured one at the phase, and
the bodies are within `6` units of retail's.

The frame score falls by `.007`. What is left is a shift of the whole frame by about seven pixels,
the summon close-up's focus on the displayed frame. Aligned for that shift, the frame's error
falls (mean `11.7` to `11.3`).

<a id="a-pose-two-frames-on"></a>

## Pose offset of two frames

`battle_noa_miracle_art_combo`'s case-7 focus is the midpoint of two body pairs. At the capture's
accumulator (`72`, nine vsyncs after the swing clip's commit) retail's Noa reads body
`(318, -63)`, the pose that the engine's clip shows between its sixth and seventh tick. The
engine's ninth has lunged on to `(252, -67)`. Retail's pair is the one that its draw stored the
pass before
([battle-action](../../subsystems/battle-action/port.md#where-an-action-leaves-its-combatants)),
so the state machine reads a pose one pass old, where the port refreshes the pair from the newest
pose at the head of each tick. One capture is not enough to determine the lag to a frame,
so the port's refresh is unchanged.

<a id="an-idle-loop-restarts-the-accumulator"></a>

## Idle loops and the accumulator

A looping clip's natural end commits it again, and the commit zeroes `ctx[+0x87C]` for the acting
actor
([battle-action](../../subsystems/battle-actor-rendering.md#the-animation-rate-byte-actor0x21d)).
On an idle clip the accumulator therefore counts from the last wrap and not from the first commit,
and a gate on the age alone can be met a whole idle loop early. The drive waits for more of the
state:

| Wait | Why | State |
|---|---|---|
| The victim's defeat-fade lane `+0x04` | The knockdown has to have ended | `player_steal_skeleton_banner`: `0xF0`, 34 vsyncs of fade |
| The steal caption, on a stream whose kill rolled it | The caption is the roll's outcome | `player_steal_skeleton_banner` |
| The displayed cursor of the victim's clip, where the lane is still `0x200` and the victim plays a clip other than its idle (`ActionSteer::fading_clip`, `RetailBattle::target_fade_clip`) | With a Seru staged the death arm raises the fade and the get-up plays on the undimmed body, so the lane holds at `0x200` the whole clip | `rim_elm_gimard_seru_capture_before` |

`player_steal_skeleton_banner` is saved in `0x20` with Vahn back on his idle clip, the skeleton
dead and the steal caption up. The capture's `176` counts from the idle's last wrap: the history
ring (`actor[+0x17A]` cursors, one a frame) holds Vahn's idle wrapping 22 vsyncs before the save
and the idle's first commit 58 back, with the skeleton's knockdown ending between them. The death
commit itself falls where retail's does.

`rim_elm_gimard_seru_capture_before` is saved sixteen frames into Gimard's get-up (clip `4`) with
the lane at `0x200` and Vahn's idle on its third cycle. The lane gate met the first cycle after
the knockdown ended.

An action drive's age is the camera's close-up accumulator itself (`BattleCamera::close_up_accum`,
`ctx[+0x87C]`), which every commit of the acting seat zeroes, a commit of the same id included
(`0x8004BF74`). The Spirit band stages its clip at `0x46`, and on the Delilas Spirit captures that
clip is the id already committed. A clock that skipped such commits ran on from before the action
and met the gate 22 to 42 ticks early. The capture band's hold keeps the clip age
(`BattleCamera::clip_age`, the accumulator with the loop's own commits left out).

<a id="a-drives-stream-is-a-search-result-not-a-measurement"></a>

## Seed search of a drive

The random stream of a drive is found by search and not measured. The search keeps the first
`BATTLE_RNG_SEEDS` stream whose drive reaches the phase inside the `4000`-tick budget
(`LEGAIA_RC_SEED_TRACE` lists them). A change to the drive's press timing can select another
stream and move the score with no change in the camera.

Example: the phase of `battle_gaza2_park_0x19_target_vahn` is Gaza's swing on Vahn, and the
monster's pick of Vahn is a draw. Neither stream below frames retail's pose, since retail's Gaza
is parked on its seat at `(0, 1490)` by the dead Move clip.

| Drive | Stream | Gaza | `camera` |
|---|---|---|---|
| Before the round prompt's open-glide pad hold | the seventh (`0x6A09E667`), in round one, at `+660`; six ran out of budget | `436` units out of its seat at retail's clip age | `0.967` |
| With the hold, under which the drive's presses fall on other ticks | the first, at `+3803`, after rounds of party swings that pushed Gaza back | approach lands at clip age `352`, short of retail's (the age-short re-run), `800` units along a walk that retail's never took | `0.899` (image down `0.105`) |

A seed that re-aimed the monster's first swing (the strike form of the replayed cast's target)
brought it to `0.924` but cost `battle_gaza2_park_0x19` its image, and was not kept.
