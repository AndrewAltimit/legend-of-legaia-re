# Battle states: ease-out camera cases

Part of the [retail comparison corpus](../retail-compare.md): the worked captures behind the ease-out camera rules, each a start no word records.

The cases behind the [ease-out camera rules](battle-camera-ease.md), each a
start no word records, and what still separates them where an endpoint is off the engine's
(`battle_noa_miracle_art_combo`'s yaw endpoint stays unaligned: it carries
Noa's heading, and the strike band turns that onto the target's body pair
every pass, so it moves with the phase of both clips):

## No clock under the Far option

`battle_noa_miracle_art_combo` is
captured in a component strike `0x1E` with Battle Camera Far
(`0x800846C0 = 2`). Its endpoint is the engine's case-7 target to within the two
combatants' pose phase (TR z `4915` exact; the focus midpoint `33` units
and the yaw `31` apart, both read off body pairs - at the capture's
accumulator the engine's swing clip stands about two frames further into
its lunge than retail's body pair shows), but the yaw counter
`ctx[+0x6DA]` is frozen at the Attack branch's `0x200` under Far, and the
accumulator `ctx[+0x87C]` counts only from the component clip's commit. The
queue itself is no obstacle - the player entered it through the arts input,
and the drive replays the same entry from the saved command string - but no
word says how long retail's camera had been easing off the input close-up,
so the engine's strike still carries part of that close-up's pitch. The
two eases are as far along - `587` and `589` units short of the endpoint -
but close on it from opposite sides: retail's step table climbs
(`+66` a pass, live `1191`), while the engine's starts at `3240`, where the
commit's case-9 framing left it, and descends (`2360`). The start is the
seeding limit; the frame reads it as the stage turned some 100 degrees.
## The frame step

The walker adds `increment * frame_step` a pass, with
the step rebuilt each frame from the duration history at `0x80084098`
(`frame_step`). The summon close-up's `a3 = 3` lands every pass at step `3`
and trails its target by `14` units at step `2`, and the captures split
that way: `theeder`, `gizam` and `nighto_summon_mid_cast` were saved on a
step-`3` frame and read landed, `freed` and `swordie` on step `2` and read
the lag. The capture's step is recoverable - the frame driver keeps the
last sixteen frame times in RAM
([battle](../../subsystems/battle.md#the-battle-frame-step-is-the-frames-own-cost)),
and the step is their maximum - but only that window of it. A capture in
`0x33` / `0x34` whose step is not the engine's `2` has the drive install
it while the engine sits in that state (`RetailBattle::frame_step_seed`,
`LEGAIA_BATTLE_FRAME_STEP` for the image child): `theeder` and `nighto` read `image`
`1.000`. The seed stays off pad drives, which
play every earlier round through the same states - seeded there,
`battle_vahn_tri_somersault_super`'s drive reached its round 380 ticks
later (camera down `.201`). With the camera's tweens kept in display
frames under any step, a replayed cast in the module states `0x35` /
`0x36` measured mixed (`gimard_burning_attack` `image` `+.022`, `camera`
`-.026`), so those stay at the default step too.
<a id="the-close-ups-focus-is-three-passes-behind-the-cursor"></a>

## Close-up focus and cursor lag

Case `0x12`
focuses on the caster's body pair `+0x3C` / `+0x40`, and the action SM
ticks before the draw, so a pass frames the pair the previous pass's
decode (`FUN_8004998C`) left. The displayed frame is two passes behind the
RAM's cursor, so its framing stood on the pose three passes back: slot `3`
of the caster's cursor ring `+0x17A`, not the live pair. That holds at
either save instant. A state saved after the draw holds the live pose's
pair (`gimard_summon_start`: body pair `(117, -446)` is the decode of
ring slot `0`, the live focus `(115, -449)` slot `1`'s); one saved
between the ticks and the draw holds the previous pose's
(`gizam_summon_mid_cast`: Noa's `(597, -795)` is slot `1`'s while the
cursor reads `124`). The harness decodes the slot-`3` pose straight from
the caster's RAM stream (`framing_body`) and the image child stands the
close-up's focus on it (`LEGAIA_BATTLE_SUMMON_FOCUS`,
`BattleCamera::align_summon_focus`) wherever the tween lands inside a
pass: `gizam_summon_mid_cast` `image` `1.000`, two or three
units of focus that drew Noa two pixels right.
<a id="a-re-armed-table-whose-endpoint-the-pass-moved"></a>

## Re-armed step tables

The magic-capture fade
`0x6F` re-arms case 6 on every pass, as the `0x6E` branch does
(`jal 0x801d5854` with `a1 = 6` at `0x801E501C`), so its displayed frame
walks back on the re-arm's widening share. The pass first ramps the
framing depth `ctx[+0x6D0]` down by `16 * step`
(`0x801E4FFC..0x801E5014`), so the pass before the RAM's chased a TR z
endpoint `prescale(16 * step)` further out, and the walk-back widens that
component's gap by it (`capture_fade_end_shift`). Walked back on the
re-arm's share with a fixed endpoint, `zora_glare_petrify_pre` stood TR z
at `4910` (`.971`); on the table's own increment, `4883` (`.996`), which
read as "`0x6F` arms no framing". That walk lands one increment short on
a capture still closing on its yaw: `battle_map01_gomboo_steal_mid_cast`'s
yaw (`21` a unit, `183` to go at step `3`) drew `147` units back, where
the table's walk put it at `126`, the backdrop eight pixels across
(`image` `1.000`, as `battle_bubu2_wailing_bird_power_up_mid_cast` and
`zora_glare_petrify_pre`).
The yaw endpoint walks with the counter's drift as well
([a case-6 framing's yaw walks with the counter](displayed-frame-shots.md#a-case-6-framings-yaw-walks-with-the-counter)). And a capture
that reads `0x70` may be this pass still: once the load is done `0x6F`
stores `0x70` and module arm `0` in the pass that ramped and re-armed
(`0x801E5024..0x801E5048`), and every `0x70` pass pins the style
`ctx[+0xD] = 1` ahead of the module tick (`0x801E50CC`), so arm `0` under
another style, with the yaw increment the RAM's own pass re-armed, walks
back as the fade (`capture_fade_exit_pass`).
`battle_stone_gizam_v2_water_column_mid_cast` is one (style `0`, yaw `15` with
`130` to go at step `3`): on the fade's walk its ghost pose stands on yaw
`3912` and TR z `4485` (`3903` / `4572` on a fixed endpoint), and the
near-camera test leaves the second monster (seat `3`, `1152` from the test
point against a radius of `1143`) solid as retail draws it, where it had
ghosted on the edge (`1143`) and drawn too faint to show. Grade `disassembly`.
<a id="a-park-lasts-as-long-as-retail-sat-in-it"></a>

## Parked approach (`0x19`)

`battle_gaza2_park_0x19_summon_melee` is a live-caught park: Gaza's
fallback Move clip dies short of its target and the action holds in `0x19`
indefinitely. By the save the case-6 tween had long landed (step-table
increments `1`, the live yaw eight units behind its endpoint) and the yaw
counter had drifted to `0x9AC`. The engine walks the approach out instead,
and the drive takes the first `0x19` tick whose accumulator reads retail's
`72` - nine frames in, while the ease is still closing on the monster's
seat (pitch `34`, TR z `5017` against `5324`). A linear glide lands by frame
twelve and so scores better against a pose retail reached only by parking. Reproducing the park would mean
reproducing the defect that froze it. The framing itself is exact: case 6
on the state's own inputs (Gaza at `(-785, 39)` facing `1056`, yaw base
`2476`, depth `3328`) gives the step table's yaw `1420`, TR `(0, 0x500,
5324)` and focus to the unit
(`gaza2_park_action_framing_matches_the_retail_step_targets`). What the
`camera` channel reads is the engine's Gaza still walking - its focus at
`z = 830` against the parked `39` - and the yaw base's drift.
<a id="a-glide-starts-where-the-last-one-left-it"></a>

## Glide start pose

`nivora_duel_mid_blazing_slash` (Gi's cast, state `0x6E`) is part-way
through case 6's ease onto its target, and the target is the engine's to
the unit (yaw `0x6DA - facing = 2058 - 2103`, step-table yaw `4051`, TR z
`4915`). The two eases also stand at the same point - the live TR z reads
`4368` on both sides. The yaw differs because the ease starts elsewhere: the
step table's increments put retail's start near `1720`, a shortest arc
*down* through the wrap to `4051`, while the drive hands `0x6E` the engine's
`0x0C` framing at `2620`, a shortest arc up. No word in the state records
the camera before the cast, so the start is a seeding limit. The frame is
another matter: the display shows the pose two passes short of the RAM's,
which the image child is aligned to
([a drive's frame is the one the display showed](displayed-frame.md)).
<a id="a-yaw-base-the-settle-arm-zeroes"></a>

## Yaw base in the settle arm

`shiny_refactor_gimard_levelup` is
held in the Done band's `0x51` after Gimard's breath killed its victim; the
step table's endpoints are case 6 on the caster (yaw `ctx[+0x6DA] + 0x800 -
facing`, `TR (0, 0x500, prescale(0x800))`). The walk's swing does not reach
that word. PROT 0903's arm 12 calls case 8 on the caster every pass
(`jal 0x801D5854` with `a1 = 8` at `0x801F761C`), and over a dead victim
whose render word `+0x04` is still fading that is case 8's dead-target arm,
which stores `0` over `ctx[+0x6DA]` (`sh zero,0x4(t0)` at `0x801D6B1C`). A
write watch from `shiny_refactor_gimard_plus35` (the same run, arm 9) shows
the two writers alternating each frame - the prologue's drift, then the
zero - for the whole settle, so the Done band reads only the drift since
arm 12 ended (`56` at the capture, 54 vsyncs at step 2). Arm 12 lasts as
long as that fade: it also halves the victim's animation rate on every pass
(`+0x21D = scalar >> 1`, past the countdown's `bgtz`), which slows the dead
victim's knock-back clip, and it waits for the render word to reach zero
after the clip lands. What the engine still reads differently is the
caster's facing: the cast re-faces the caster onto the victim's seeded
position, and the state holds the victim where its knock-back left it, not
where it stood when the cast began (`4038` retail against `3983`) - a
seeding limit.
<a id="a-counter-is-the-rounds-last-turn"></a>

## Counterattacks

`battle_vahn_tri_somersault_super` is Vahn's Super Art played as a
counterattack on a monster's swing. The drive reaches the counterer's
strike loop through Vahn's own turn, with every spent key sat out, and the
case-7 two-shot reads retail's yaw `799` and its focus to nine units.
Played with every key live, the drive waited many rounds for a counter on
the capture's seat and cursor and took one off another monster on the far
side of the party. The third monster's key is not spent (`+0x16C` `235`),
but the turn the round has reached is the second monster's: inside a
party seat's attack band `ctx[+0x274]` still names the monster whose
swing the counter answers (`4` here, where a member's own turn reads its
own seat). Every combatant still holding a live key ranks behind that
turn and had not acted by the capture, so a counter capture sits out
every living combatant but the counterer (`RetailBattle::counter_capture`).
Left with its key, the third monster walked some `600` units off retail's
ground before Vahn's turn came up.
## A ray burst a pass short

The melee ray burst (table codes `0` /
`9`, records `0x801F5484` / `0x801F54B4`) grows its morph lane `+0xA0`
`0x155` a vsync and ramps its depth-cue level `+0x78` `0x100` a vsync, and
the replay seats it on its own pass: `rim_elm_gimard_victory`'s lane reads
`0xFFC` in the RAM (`2728` on screen) where the replay's had grown `2387`.
The image child seats both words taken back over the two-pass lag (the
part tick writes them, not the draw); a lane on its `0x1000` clamp names
no age and is left alone, and other morphing parts are left to the replay.
  The burst also stands where its program put
it, with no velocity, and its level ramp fades it without moving it, so
its position `+0x14..+0x18` is the RAM's on every frame it drew: the
replay seats it on its own strike point, and the image child seats the
RAM's. `battle_melee_hit_spark`'s burst, level `0x900`
against a six-vsync lag, stands at `(-5, -330, 368)` where the replay's
stood at `(-4, -330, 378)`. A ramp younger than the
lag is seated too: `battle_garmel_party_gala_flying_knee_mid`'s began
three vsyncs before the RAM's pass on a six-vsync lag, and the state's own
ordering tables (`ot-raster.py`) put its rays where the RAM's position
does, three pixels left of the replay's point (`.996`;
`battle_garmel_party_noa_lizard_tail_mid` `.999`,
`rim_elm_gimard_victory` unchanged).
<a id="a-combo-cluster-that-landed-early"></a>

## Landed combo cluster

The cluster's glide record
retires on the pass that snaps it and keeps its last `elapsed`, so a
capture saved a pass or more later reads a landed table while its frame
still shows the slide (`battle_gimard_tail_fire_b`: both packet pools draw
the `DAMAGE` label at rest on `x = 208`, the frame on `228`). The cluster
opens the pass after the damage write that pushes the numeral
(`FUN_801E805C`), so the newest numeral's ring timer `ctx[+0x85C]` clocks
it: its age less two passes, less the display lag
(`combo_cluster_timer_seat`; `image` `.999`).
<a id="a-numeral-that-sank-instead-of-rising"></a>

## Damage numeral direction

Retail's floating value rises `3/2` of its ring timer above the struck actor's
display trio (`FUN_801DF6B8`, `0x801DF780..0x801DF7B4`), toward `-Y`. The hosts
project it through their draw matrix, which ends in the Y flip that cancels the
models' own, and the anchor went in unflipped: the run fell through the floor
and left by the bottom of the stage, so no engine frame of a landed hit carried
the figure retail's shows at row `32` (`battle_numerals::popup_square`). Its
size was off the same way round: the square's half-extent is half the ring timer
in view units, added after the camera matrix has scaled the centre, and it went
through the 4x stage scale with the anchor - at the 24-px cap from its fourth
frame, where `battle_melee_hit_spark`'s two packet arenas draw one `15` at `18`
and then `22` px.
<a id="a-numeral-aged-on-the-replays-clock"></a>

## Damage numeral age

`battle_melee_hit_spark`'s `15`
stood about `18` px above retail's. The readout `FUN_801DF6B8` runs once
a pass in the first body's draw tick, ahead of every pose decode: it
lifts the numeral by `3/2` of the ring timer before the pass's step
(`0x801DF784..0x801DF7B4`), steps the timer by `0x10 * step`
(`0x801DF7B8..0x801DF7C8`) and reads the trio the previous pass's decode
stored. A PCSX-Redux film of `rim_elm_gimard_victory`
(`autorun_drawn_pose_film.lua`) shows that order on every pass: flip,
anim ticks, readout, decodes, with each readout's trio the one the decode
before it wrote. So a capture saved after its pass's readout drew, on the
frame on screen, the timer less the display lag and the pass's own step:
`288 - 16 * (6 + 3) = 144`, age `9`. The replay had landed the hit two
vsyncs early and aged its popup to `11`, over a trio one of its passes
newer (Y `-371`); its own age-`9` frame rose over Y `-335` onto retail's
row. The image child seats the newest popup's age off the ring
(`popup_age_seat`, `LEGAIA_SEAT_POPUP_AGE`) and nothing else: the
renderer reads the struck body's trio on every draw, so the anchor is the
frame's own readout trio. Once the step seed stands the struck reaction
on retail's displayed cursor (`36`, readout trio Y `-335` off the pass at
`24`), that trio is retail's: the engine's Gimard at the RAM's cursor
`60` reads `(-3, -461, 498)` against the RAM's `(-2, -461, 492)`. An
anchor taken back to the frame the replay's popup was age `9` stood on
the cursor-`12` trio (Y `-284`) and drew the `15` about nine pixels
below retail's.
<a id="a-numeral-read-off-retails-own-packets"></a>

## Damage numeral from the packet arenas

Both packet arenas hold the
readout's digit quads (`POLY_FT4`, colour `0x2C808080`, a 24-texel cell
of glyph row `v = 64`), so the two newest passes' numerals need no model
at all. The arena linked into the newest ordering table
(`DisplayPhase::newest`, walked back from the quad's tag links to a
bucket) is the newer one; cell width does not tell them apart, since the
24-px cap can shrink a growing square (`battle_gimard_tail_fire_a`: `24`
px in the older arena, `23` in the newer). A frame one pass back draws
the older arena's cells; one two passes back steps each corner and the
extent back by the older pass's own move (`displayed_popup_cells`,
`LEGAIA_SEAT_POPUP_CELLS`). A newer run on the rest row `32` hides how
far it rose, so `battle_melee_hit_spark` (`32` against the older `49`)
keeps the age seat. `battle_gimard_tail_fire_a` `1.000`,
`battle_gimard_tail_fire_b` `.999`, `rim_elm_gimard_victory`
level.
## Every live numeral, cell by cell

The arenas carry each numeral the
ring still draws, so a chain's earlier hit resting on the row sits beside
the newest one still rising. The rest-row test reads each cell against its
own older cell, not the run against the run:
`battle_jou_party_vahn_chain_late` draws `346` on row `32` beside `464` at
`y = 60` / `83`, and a run-wide test read the resting `346` as the rising
numeral's unknown, dropped both and drew `464` alone off the age seat.
<a id="two-passes-back-the-renderers-own-law"></a>

## Damage numeral two passes back

A cell at the cap moves with
the anchor's projection alone and its width with the cut's parity
(`0x801DF930..0x801DF9C8` trims to `23` or `24` px), so stepping corners
back cannot say how it moved: the resting `346` stepped to `x = 97`,
where retail's frame draws it at the older pass's `93`. So a frame two
passes behind the RAM takes `FUN_801DF6B8`'s layout instead
(`displayed_popup_law`, `LEGAIA_SEAT_POPUP_LAW`). Each numeral the newest
arena drew is matched to its ring slot (a live slot by its value, a slot
the newest draw retired by the leftover run), its timer stood the two
newest passes' steps back, and its anchor taken as the struck body's
display trio off the actor's ring slot behind the displayed pass (the
framing's slot, [a shot armed after the displayed frame](displayed-frame-shots.md#a-shot-armed-after-the-displayed-frame)); the
image child projects it under its own camera, which stands on the
displayed pass's walked-back pose. `battle_jou_party_vahn_chain_late` reads `1.000`,
`battle_garmel_party_vahn_hyper_elbow_mid` `.999`, `rim_elm_gimard_victory` `.996`;
`battle_gimard_tail_fire_a` and `_b` lose `.003` and `.002`,
their single numeral two to three pixels left of retail's on a knockdown
whose ring trio the projection reads off the engine's camera.
<a id="a-frame-step-the-replay-does-not-run"></a>

## Frame step of an action in flight

`battle_melee_hit_spark`'s
passes ran step `3` and an action plan runs the default `2`, so the
step seed (`RetailBattle::frame_step_seed`) also covers an action in
flight whose newest passes left the default inside the history. The
capture's own history says where the run began: Vahn's cursor history
advances `12` a pass for the newest eight passes and `8` before them
(rate `4`, the art's halving), and the frame history's entries pass
`0x1FF` for nine. The seed holds the step back until the acting body's
clip reaches the cursor the run's opening pass read
(`RetailBattle::step_run_start`, art clip `0x11` at cursor `24`,
`BattleState::frame_step_seed_from`), which lands Vahn's cursor (`104`)
and Gimard's reaction cursor (`36`) on retail's displayed frame. A
history that never left its step is not seeded, nor a run on the base
clip `0`, which names no swing (`cort_evil_seru_magic_mid_cast`'s
state-`0x6F` run lost `.033`); over the whole state a
never-left history measured both ways (`battle_noa_miracle_art_combo` step `3`, up `.010`;
`battle_vahn_tri_somersault_super` step `4`, down `.094`).
The step seed alone cost `.003`: the struck reaction's ray
burst (record `0x801F54B4`) drew shorter, because its lane weight is the
replay's own clock and the table-form parts ticked once a vsync. On the
battle pass's part tick ([effect-vm](../../subsystems/effect-vm.md)) the
burst seated on the reaction's commit pass reads wait `0x60` and lane
`0xFFC` on the displayed frame, the clock that leaves the capture's RAM
at wait `0x30`, level `0x900` and a clamped lane two passes later, and
the state reads `.908`.
<a id="a-capture-band-hold-on-a-step-the-replay-does-not-run"></a>

## Frame step of a capture-band hold

The `0x6E`
branch re-arms case 6 every pass and the walker steps once a pass, so how
far its glide has closed counts passes, while the hold is placed on vsync
clocks (the yaw counter, the depth ramp). A `0x6E` / `0x6F` capture whose
newest passes left the default step has the seed install that step on
`0x6E` (`RetailBattle::frame_step_seed`).
`battle_map01_gomboo_steal_mid_cast`'s newest seven passes ran step `3`
(ring entries `575..585` hsyncs against the lone member's `~490`), and at
the default `2` the replay's eye stood TR z `4806` against retail's `4717`.
  The seed applies to the replay's own frames; the
image child stands on the displayed pose either way.
<a id="a-pass-to-come-is-no-pass-of-the-run"></a>

## Entries for a pass not yet run

A replay stands on the party's
step only when the capture's sixteen-entry history never left it
(`RetailBattle::replay_keeps_default_step`). A capture saved inside the
frame's `VSync` wait already holds the newest entry for the pass to come:
the driver stores the duration (a long frame as the clamp `0x2BC`,
`0x800170A8`), reads its step into `0x1F800393` and copies it to
`0x1F800392` only after the wait (`0x80017170..0x800171D8`). Step bytes
that disagree, the newer naming the newest entry's step, mark that entry
as no pass the walk ran, and the run is counted from the one before it
(`ran_step_run`). `battle_ropeway_party_gala_flying_knee_late` holds a
clamp under bytes `3` / `4` over fifteen step-`3` entries; its cursor
rings advance `24` a pass, and on the default `2` the replay crossed
Gala's hit keyframe a pass early, so the struck monster drew its reaction
at cursor `16` where retail's frame is the commit pass. Only this test reads it: applied to every reader of the run, it
cost `battle_map01_lippian_kiss_of_death_mid_cast` `.019`.
<a id="a-spells-damage-is-a-draw"></a>

## Random spell damage

`battle_gimard_tail_fire_a` / `_b` show
Tail Fire's `16` on retail's Vahn and the engine's `7`: the
summon-magic roll and the finisher's no-damage floor are `rand()` draws,
and Vahn holds the Spirit stance in both (the doubled defence and the
guard halve), so the figure is one realisation of the stream rather than
a check of the kernel.
## An effect's life against the flash

In `meta_summon_mid_cast`
(`0x34`, the flash-in nine vsyncs into its ramp) retail still draws the
invoke clip's ray fan (21 `POLY_GT3` on the battle effect page `0x27`,
CLUT `0x770E`) over the flash. The engine's fan is one table-form action
scene that spawns on the cue tick, a tick before the flash, and its last
ray draws at scene frame `29`: the gated frame is frame `30`, one past it.
Both clocks run in vsyncs (the fade one per tick, the scene's waits drained
`8` a tick), so the fan's program ends earlier than retail's for a reason
the capture cannot show; the gate lands one frame after it.
<a id="the-close-ups-accumulator-is-a-second-clock"></a>

## Close-up accumulator

A summon capture in
`0x33` before the flash is placed by the close-up's accumulator
`ctx[+0x87C]`; once the flash-in is up the gate is the fade actor's age,
and the flash is spawned by the invoke clip's first effect record, not at
an accumulator value. Two things part the engine's accumulator from
retail's at the gated instant, and neither is the framing law - every such
capture reads case `0x12`'s target for its own accumulator:

- *The accumulator at the spawn.* Retail's stands on `248`, `256` or `264`
  when Vahn's flash spawns (`accumulator - 8 * flash age` across the
  step-`2` captures); the engine's vsync-paced clip spawns on `264` every
  time. Retail's passes are two or three vsyncs long frame by frame and
  both clocks move a whole pass at a time, so which of the three a capture
  holds is its frame-step history. Left alone the engine stood `0`, `8` or
  `16` ahead (TR y `+0` / `+16` / `+32`, TR z and yaw in proportion).
- *The pass boundary.* A capture is the state after a whole pass - the
  accumulator and the camera walker have both just stepped. The engine
  adds `8` every display frame and steps its camera every frame step of
  them, so a gate that holds between two camera steps reads a pose up to
  two frames of accumulator old. On a step-`3` capture, where the
  three-frame tween lands every pass, that is the whole difference
  (`gizam` one frame, `theeder` two).

Both are aligned once the gate holds (`PhaseGate::accum_align`, the `k`
suffix of `LEGAIA_CAPTURE_GATE`; `BattleCamera::align_close_up_accum`): the
close-up is linear in the accumulator and re-armed every pass, so its eased
pose trails the target by a constant and is carried from the accumulator of
the last camera step to retail's. The pitch ramp `ctx[+0x26E]` runs beside
the accumulator until its cap and is carried with it, which is what pitches
an early `0x33` capture (`theeder`, two frames of ramp short without it).
The close-up's yaw keeps a constant off its law, a unit more or less by where
the idle orbit stood at the dispatch, and takes the state's the same way
(`orb_summon_mid_cast` `exact` `.898` without it, `1.000` with it).
A gap wider than one three-vsync pass (`24`) is left for the channel to
read. The image gate takes the display
lag off the value, as it does off the flash's age. With it the summon
close-ups read their framing (`freed`, `iota`, `meta`, `orb`, `swordie`
and `gizam` exact); what the rest still show is the caster's body pair,
which the focus and the heading are read off.
<a id="a-spell-caster-close-up-walks-its-accumulator-back"></a>

## Close-up accumulator of a spell caster

`FUN_801DC0A0`
cases `7` (`0x801DC6F0`) and `0x13` (`0x801DCDA0`) re-arm the magic band's
shot on every pass with `TR.z = ctx[+0x87C] + ctx[+0x6D0] * 2 / 3` and a
one-frame tween, so the walker lands within the pass and the table holds no
gap for the walk back to undo. The accumulator is the clock: the prologue
adds `8 * step` a pass, so the displayed frame stood the lag passes' worth
nearer (`camera_align::spell_close_up_tr_z_back`, only where the RAM's
TR.z is that law over its own words). The Theeder Thunderbolt film shows the
dolly at `25` or `26` a step-`2` pass. `battle_cave01_theeder_thunderbolt_mid_cast`
holds accumulator `64` over depth `3072` (`3379`) and its screen stood on
`3328`, which is where the near-camera Vahn draws: `image` `1.000`
(`nighto_v3_eye_beam` `.996`, `pump_bat_windcutter`).
<a id="on-the-battle-frame-cadence-the-flash-is-aligned-too"></a>

## Flash age on the battle-frame cadence

With
`LEGAIA_BATTLE_FRAME_CADENCE=1` the replay steps its flash with the pass, a
frame step of vsyncs at a time, so the ages it can stop on are the spawn
pass's plus whole frames, while retail's own frames vary in length with
their cost. `mule_summon_mid_cast` shows age `29` where the replay's
step-`2` passes hold `28` and `30`, and the flash ramps `0xFF / 20` a
vsync, enough to lift the whole frame out of the image tolerance (`.017`).
Once the gate holds the flash is re-run from its spawn to the capture's age
(`PhaseGate::align_fade`, beside the accumulator alignment), and a flash
more than one step off is left alone. The age reading itself depends on
the clock: the block's delay keeps its landing overshoot, and the landing
tick's step is not in RAM. The battle-frame replay takes the capture's
step (`nighto_summon_mid_cast`, delay `-1`, duration `14`: `24` vsyncs);
the per-vsync replay keeps the smallest step the overshoot allows (`25`),
the reading its gates are matched on (`summon_fade_on`).
The reading counts the spawn pass's step, which the engine's fade now
takes too (the actor ticks on its spawn pass), so the gate holds one pass
sooner than it did while the engine's fade ran a pass late. One state
reads that pass against it: `zenoir_summon_mid_cast`'s camera (the
module's dolly `178` short, one step-`2` pass). `mule_summon_mid_cast`
showed the invoke's ray fan still up for a reason of its own: its fan
was halted a pass before the RAM's ([a turning effect part's banks are a clock](battle-effects.md#a-turning-effect-parts-banks-are-a-clock)). On the `battle_kor_spoon_strike`
Zenoir film the dolly against the flash-out's age matches retail exactly
(TR z `11238` at age `24`, `10704` at `30`, `8034` at `60` on both sides),
so the dolly keeps the fade's clock; what one instant cannot say is how
long its own CD seek held the module, which sets where the dolly stands
at a given age.
<a id="a-wait-lasts-as-long-as-the-stream-took"></a>

## Wait for the summon archive

`flute_lippian_midcast` and
`flute_spikefish_midcast` are captured in `0x32`, which runs case 6 on the
caster every pass (`0x801E4984`) and holds until the summon archive read
`0x29`'s route arm queued (`jal 0x8003EC70` at `0x801E463C`) is done
(`FUN_8003DE7C(1)`, `0x801E498C`). That route arm stores the summon
close-up's depth `ctx[+0x6D0] = 0x600` (`0x801E4604`) and falls through to
`0x29`'s own case-6 call (`0x801E4748`), so the step table a `0x32`
capture holds already targets it: TR z `2457` = `prescale(0x600)`, the
live word `4279` one pass into that ease. The engine's poll is ready at
once, so its `0x32` lasted the entry tick, a tick its camera did not step
on - its frame was still the `0x29` chase toward `prescale(0xC00)`. The
gate (`PhaseGate::camera_pass`) holds the engine's poll busy until its
camera has run one pass in the state (`PhaseGate::steer`), which lands
both step-table endpoints on retail's. Neither the accumulator nor the
yaw counter places the capture further: the accumulator (`96`, the
engine `184` on entering the state) counts from the caster's last idle
wrap, and the yaw counter (`0x818`, 24 frames since the seed) is the value
the engine's reads on entering the state. What the channel still reads
is the ease's start - retail's pitch `10` and TR y `1250` climb onto the
target from below, where the engine's come down to it - the camera
history before the item command, which the capture does not record. The
image gate takes the displayed frame two game frames older, the pass
that entered the state, so it leaves the hold off.

Both sides then start the ease from retail's pose
(`RetailBattle::cast_glide_aligned`), the in-action alignment applied to the one
cast state whose camera is an ease rather than a close-up: the headless seed
from the live pose, which the channel scores, and the image child from the
displayed one, the live pose walked back two game frames along the step table
(`displayed_cam_live`). Retail's RAM is one pass into the ease and the frame on
screen older than it, so the RAM's pose lands the frame past retail's
(`flute_spikefish_midcast` loses `.100`) and the displayed one on it.

One pass into the ease is also one pass since its table was armed: the
route arm re-arms case 6 on the close-up depth on the pass it stores
`0x32`, and the pass before it was still the `0x29` chase toward the
seed's depth (`FUN_801F0348`, `prescale(0xC00) = 4915` here). Walked back
two passes along the close-up table the eye stood at `5083`, beyond that
endpoint and further out than the camera ever was: the near-camera Gobu
Gobu drew smaller than retail's, and the frame read `.937`. The walk-back
steps onto the earlier table at the pass that would cross its endpoint
(`summon_route_prior_end`), which puts the eye one pass back and one
`0x29` step short of `4915` (`4591`) while the yaw, whose endpoint the arm
left alone, walks both passes: `flute_spikefish_midcast` `1.000`,
`flute_lippian_midcast` `1.000`.
## An opening sampled after the sweep

`v0_1_battle_start_tetsu` (flow
`0x14`, past the intro timer) is taken once the engine's entry sweep and
then its intro-name hold are over - the order retail runs them in, since
the battle tick that owns the names starts only after the sweep. The
camera reads exact on both sides; what moves the frame is Tetsu's idle
clip, sampled at whatever phase of its loop that elapsed time lands on.
The capture holds no word that pins the idle phase.
<a id="an-approach-that-ends-a-step-later"></a>

## Approach end position

`player_steal_skeleton_pre` is captured in `0x1E` with Vahn on `(-195, -214)`,
where his approach ended, and the seed stands him there. The range law
([battle-action](../../subsystems/battle-action.md)) measures his live pair
against the skeleton's body pair and, for a size class of `3` or more, against
`size << 4` - `352` for the skeleton's `22` (both sides read the same class). On
the capture's own pose the metric reads `361` (Vahn's `+43` reach offset over
the `318` to body `(20, 20)`): out of range, in a state only an in-range check
enters. Retail's check passed with the two at least nine units nearer - on
another pose of the skeleton, or before the separation pass moved them - and the
capture does not say which. The anim tick does re-test it: `FUN_80047430`'s
in-range back-off (`0x80047C3C..0x80047D1C`,
[battle-action](../../subsystems/battle-action/port.md#where-an-action-leaves-its-combatants))
steps the acting attacker of an Attack back along its facing for as long as the
range law reads in range, which leaves a strike loop's attacker just outside its
reach. The replay's Vahn stops `8` units off his captured pair with it, `42`
without it, and the phase seat ([the ground at the
phase](battle-walks.md#the-ground-at-the-phase)) stands him on it ([an ease-out
camera carries its history](battle-camera-ease.md)). The second skeleton, which
stands off the action at `(56, -622)`, is ghosted in retail's frame: the
near-camera ghost pass measures it `1172` units from its point on the view axis,
on the radius `dist / 4` itself. The pass reads the camera the frame draws, and
the image child aligns the glide onto retail's live pose after the tick has run
the pass on the engine's own, so it re-runs the pass on the aligned pose when
every component took retail's value (`World::refresh_battle_camera_ghost`); run
on the unaligned glide the skeleton stood solid.
## A push a bystander's sway deals

`theeder_summon_mid_cast` (`0x33`, before the flash) seats Vahn and the third
Gilium on their captured pairs at the dispatch. The separation pass runs on
every battle frame straight after the action SM
(`jal 0x801E295C; jal 0x80051078` in `FUN_80046A20`, gated only on the
command-flow byte `0xFF` and the running battle-end signal), and pushes a pair
whose body pairs come within `(640 + 704) / 6 = 224` along their bearing
(`FUN_80050BB8`). At the capture retail's pair reads `230`, no push. The replay
pushed both `16` units apart during the invoke clip because the Gilium's idle
sway ran on the replay's clock: its body stood some `45` units nearer Vahn than
retail's sway puts it, under the threshold for two frames. The cast replay is
therefore run twice: the first run measures how far each bystander's idle loop
advances between the dispatch and the phase (`EngineBattle::idle_advance`), and
the second winds each loop back by that much from the capture's cursor at the
dispatch (`RetailBattle::with_inflight_idle`, `InflightCastSeed::idle`, the
third `;` field of `LEGAIA_BATTLE_INFLIGHT`). Nobody is pushed, every live pair
is the captured one at the phase, and the bodies land within `6` units of
retail's. The frame score falls by `.007`: what is left is a whole-frame shift
of about seven pixels - the summon close-up's focus on the displayed frame - and
aligned for that shift the frame's error falls (mean `11.7` to `11.3`).
<a id="a-pose-two-frames-on"></a>

## Pose offset of two frames

`battle_noa_miracle_art_combo`'s case-7 focus
is the midpoint of two body pairs, and at the capture's accumulator
(`72`, nine vsyncs after the swing clip's commit) retail's Noa reads body
`(318, -63)`, the pose the engine's clip shows between its sixth and
seventh tick; the engine's ninth has lunged on to `(252, -67)`. Retail's
pair is the one its draw stored the pass before
([battle-action](../../subsystems/battle-action/port.md#where-an-action-leaves-its-combatants)),
so the SM reads a pose one pass old, where the port refreshes the pair
from the newest pose at the head of each tick. One capture does not fix
the lag to a frame, so the port's refresh stands.
## An idle loop restarts the accumulator

`player_steal_skeleton_banner` is saved in `0x20` with Vahn back on his idle
clip, the skeleton dead and the steal caption up. A looping clip's natural end
re-commits it, and the commit zeroes `ctx[+0x87C]` for the acting actor
([battle-action](../../subsystems/battle-actor-rendering.md#the-animation-rate-byte-actor0x21d)),
so the capture's `176` counts from the idle's last wrap, not from its first
commit: the history ring (`actor[+0x17A]` cursors, one a frame) holds Vahn's
idle wrapping 22 vsyncs before the save and the idle's first commit 58 back, and
the skeleton's knockdown ending between them. The age alone matches the first
cycle, before the knockdown has ended, so the drive also waits for the victim's
defeat-fade lane (`+0x04`, `0xF0` here - 34 vsyncs of fade) and, since the
caption is the steal roll's outcome, for the caption on a stream whose kill
rolled it. The death commit itself lands where retail's does. With a Seru staged
the lane dates nothing: the death arm raises the fade and the get-up then plays
on the undimmed body, so the lane holds at `0x200` the whole clip.
`rim_elm_gimard_seru_capture_before` is saved sixteen frames into Gimard's
get-up (clip `4`) with the lane at `0x200` and Vahn's idle on its third cycle,
and the lane gate met the first cycle after the knockdown ended, a whole idle
loop early. Where the capture's lane is still `0x200` and the victim plays a
clip other than its idle, the drive also waits for the engine's victim to reach
that clip's displayed cursor (`ActionSteer::fading_clip`,
`RetailBattle::target_fade_clip`). An action drive's age is the camera's
close-up accumulator itself (`BattleCamera::close_up_accum`, `ctx[+0x87C]`),
which every commit of the acting seat zeroes, a same-id re-commit included
(`0x8004BF74`): the Spirit band stages its clip at `0x46`, and on the Delilas
Spirit captures that clip is the id already committed, so a clock that skipped
re-commits ran on from before the action and met the gate 22 to 42 ticks early.
The capture band's hold keeps the clip age (`BattleCamera::clip_age`, the
accumulator with the loop re-commits left out), below.
<a id="a-drives-stream-is-a-search-result-not-a-measurement"></a>

## Seed search of a drive

The phase of
`battle_gaza2_park_0x19_target_vahn` is Gaza's swing on Vahn, and the
monster's pick of Vahn is a draw: the seed search keeps the first
`BATTLE_RNG_SEEDS` stream whose drive reaches it inside the
`4000`-tick budget (`LEGAIA_RC_SEED_TRACE` lists them). Its `camera` once
read `0.967` because six streams ran out of budget and the seventh
(`0x6A09E667`) reached the swing in round one, at `+660`, with Gaza
`436` units out of its seat at retail's clip age. Since the change that
gave the round prompt its open-glide pad hold, which the drive releases
under it, the drive's presses land on other ticks and the first stream
reaches the swing at `+3803`, after rounds of party swings that pushed Gaza back;
its approach lands at clip age `352`, short of retail's (the age-short
re-run), framing a Gaza `800` units along a walk retail's never took -
retail's is parked on its seat at `(0, 1490)` by the dead Move clip.
Neither stream frames retail's pose, so the drop to `0.899` (image down `0.105`) is which stream won, not a camera defect. A seed that
re-aimed the monster's first swing (the strike twin of the replayed
cast's target) brought it to `0.924` but cost `battle_gaza2_park_0x19`
its image, and was not kept.
