# Battle states: pushes, recentres and walks

Part of the [retail comparison corpus](../retail-compare.md): how a replayed fight is brought to
the ground, walk and turn order of the capture, plus the open arts list and the Mystic Shield.

## Open arts list

An arts-entry capture with the Triangle list open (menu flow `0x50`, list bits
`0x801F4E09 & 0x81 == 0x81`) sets the engine's entry to retail's page (`_DAT_8007B458 / 5`) and
slide counter (`0x801F4E0A`): `LEGAIA_SEAT_ARTS_LIST=<page>,<slide>`,
`BattleState::seat_arts_list`. The drive reaches the entry but does not press Triangle, so
without this setting the list is closed. The `arts_list_*` states were played forward from
the `arts_bar_*` ones
on the retail disc by `scripts/pcsx-redux/autorun_arts_list_capture.lua`, pad only.

<a id="a-push-the-capture-already-holds"></a>

## Pushes already applied

In a capture inside an action, the combatants are where that action has already moved them: a
target pushed back by its hits, a member knocked down by a spell. The drive replays the action
from that ground, so every push would be applied twice. `battle_gimard_tail_fire_a`'s Vahn ends
`129` units behind his captured pair, and the framing that follows him loses Gimard off the
frame's edge.

The capture does not contain the ground on which the action started, but the push can be
measured in the engine's own replay:

1. A driven action that reaches its phase is run once more on the same stream
   from `captured - drift` (`RetailBattle::undrift`, any axis moved by at least
   `UNDRIFT_MIN`).
2. The second run is kept when it puts the placed combatants at least `UNDRIFT_MIN` nearer their
   captured pairs than the first (`ground_residual`). A difference of only a few units
   often comes from a separation push, which gives about the same result in both runs:
   `FUN_80050BB8` pushes a pair until it
   is outside `(r_a + r_b) / 6` wherever it started, so moving the pair back only moves it further
   off. `battle_bylon_theeder_v2_thunderbolt_mid_cast`'s Theeder and Gala read `60`, `58`, `62`
   and `50` over the rounds, and the last moved Gala `35` units, which shifted the box of the
   prompt framing from which the displayed walk starts (`image` `1.000`).
3. The acting seat's own drift is its approach, whose direction is the heading that every framing
   case subtracts, so two rules are tried (`UndriftActing`). Under the first, a seat that walked
   moves with its **target's** drift, so the pair keeps the first run's geometry, and a caster
   that stood stays. Under the second it moves back by its own drift, as the others do.
   `rim_elm_gimard_seru_capture_before` / `_after` need the second: Vahn ends his swing `108`
   units off the pair that his target's drift gives, and the yaw that his heading feeds was `82`
   off with it.
4. A replayed push depends on where it starts, so one step back can still leave a combatant short.
   The own-drift rule runs again on each run's own drift (`captured - drift` again) for four
   rounds and keeps its nearest run. A round that ends further off does not stop the iteration:
   with the attacker's in-range back-off, `noa_levelup_fight_pre`'s second round ends `396` units
   further off than its first, while a later one is nearest. The own-drift run, like the
   target's-drift one, is used only if it puts the fight at least `UNDRIFT_MIN` nearer.
5. A capture past the end signal is not run again, because the movement of the win pose is
   not a push that would be applied twice.

<a id="a-recentre-the-capture-already-holds"></a>

## Recentring and the attacker's walk

Every action's seed recentres the formation on the ground it had before the action moved anyone
([`FUN_801EFE44`](../../subsystems/battle-action-helpers.md#fun_801efe44---the-action-seeds-formation-recentre)).
A capture has only the ground after it, and the result depends on the formation's shape, not on
where it starts. If the recentre is replayed over the captured shape, it moves the fight to
a place where it never was in retail, and the undrift passes cannot correct that. In
`horn_summon_mid_cast` the stager had
walked the party to `z = 400`, and the replayed recentre moved the whole fight back about `600`
units.

A seed that places the combatants therefore turns the recentre off for the fight
(`BattleState::seed_recentre_held`, set by `apply_bar_seeds`, so the image child does it
too). The make-way step is a push like any other and is left to the undrift.

This also turns off the round start's squash and recentre (`FUN_801D388C`,
`World::normalize_battle_formation`), which came before the actions that left the captured ground.
In `cort_evolved_card_pre_doomsday` (Gala's strike on Cort, Cort `425` units up the field) it had
put every combatant about `(-100, +360)` off its captured pair.

### Placing the bystanders again

The drive for a captured strike may also run rounds that the original fight did not have,
and every walk and push in them moves the formation further off:
`battle_chitei2_gilium_strike`'s drive ran four
rounds and put the party up to `2000` units from its pairs. Retail's own action started on the
captured ground: state `0x0C` recentres the formation so that an Attack's target is on the origin,
and the capture's target reads `(0, 0)`. Each time the capture's acting seat seeds an action, the
engine therefore puts every other combatant back on its captured pair
(`BattleState::capture_reseat`, armed by `legaia_engine_capture::bar_seeds::arm_capture_reseat` on
both sides; `LEGAIA_BATTLE_RESEAT` for the image child).

- **Make-way step.** A melee capture's bystanders already include state `0x14`'s [make-way
  step](../../subsystems/battle-action-helpers.md#the-make-way-step-state-0x14-and-the-sm-tail),
  so the replayed step moves them that far again. `battle_map03_moldy_worm_strike`'s three
  bystanders end a whole step, `(-48, -192)`, past their pairs (the capture's headings
  `ctx[+0x6E6 + i*2]` all read `0x8A8`, the engine's own, and its countdown `ctx[+0x6D6]` reads
  `0`). The ground snap corrects this at the phase, so no frame shows it. Moving them back
  when they are placed again changed no image score but did change the drive:
  `battle_noaru_gilium_lv2_strike`,
  `battle_jou_kemaro_v3_strike` and `battle_korb2_ghost_knight_strike` no longer reached
  their gates until the child did the same, and then a moldy-worm child drew the Acid Slime
  twice.
- **Attacker.** It is not put on its captured pair, because that is where its walk ended, 
  and the action's yaw counter `ctx[+0x6DA]` advances during the walk
  (`battle_korb2_medusa_strike` has `664`,
  about `75` step-`2` passes past the Attack arm's `0x200`, `0x801E2F20`). Placed there it would
  arrive at once, with the counter short by the whole walk. Left on the replay's ground it
  walks from the place where earlier rounds left it: `battle_korb2_medusa_strike` came in
  from behind the party,
  and the case-7 yaw, `counter - heading`, framed the strike from the far side. The case-7 camera
  read `0.875` on nine monster-strike states for that reason.

### Start of the walk

A monster-melee capture therefore also places the walk's start
(`BattleState::capture_approach_yaw`, `RetailBattle::capture_approach_yaw`;
`LEGAIA_BATTLE_APPROACH_YAW` for the image child).

A monster's counter is set once, in the Attack arm, because the swing clip's reset applies to
party seats (`FUN_8004E13C`, gated on `ctx[+0x13] < 3`), and it climbs `max(1, 4 * step / 3)` an
SM pass. The walk is a straight line: every approach pass turns the attacker onto the target's
live pair (`0x801E32EC..0x801E3318`), and its root motion runs along that heading. Retail's start
is therefore on the ray from the target's captured pair through the attacker's, as far
behind the strike pair as the walk covers in the counter units from `0x202` to the arrival:

| Step | Where | What |
|---|---|---|
| arrival reading | harness | the capture's counter less the passes since the walk ended: the accumulator gives the age of the strike clip in the capture (`8 * step` a framing call), plus the arrival pass and the loop's first |
| seed `0x0C` | `World::stand_capture_attacker_off_reach` | puts the attacker on the ray, back by the tag-`1` walk entry's speed (`FUN_80050E2C`'s fallback at `0x801E32B0`; `speed * scale / 8` a vsync) times the counter units to arrival, so the bystanders' make-way at `0x14` reads its path and `0x14`'s in-reach shortcut (`0x801E320C`) cannot skip the walk |
| first walk step | `World::seat_capture_approach_start` | places it on the ray again from the current counter, now that the playing clip's speed is known |
| walk phase | `World::seat_capture_walk_phase` | for a capture that is still walking, sets the walk's cursor so that it reaches the RAM's value at the capture's counter ([the walk phase](#the-walk-phase)) |

Only a walk onto the capture's own target is placed, so the replay's earlier attacks by the same
seat walk from where they were.

<a id="the-walk-phase"></a>

### Walk phase

In a capture that is still walking in `0x1E`, the swing is queued to follow the walk
(`+0x1DC = 3`). The arrival queued the idle clip under bit 0 (`0x801E35BC..0x801E35C8`) and
the loop queued its swing under bit 1 (`0x801E3758`). A walk entry with the `+0x76` lock
cannot be cut short by either (`0x80047940..0x80047948`), so the queued clip starts at the
walk's natural end (`0x80047B54`).
The phase of the walk's cycle at the arrival therefore decides the swing's pass, and the counter
alone does not give it.

`battle_map02_mad_ogre_strike`'s replay arrived on its walk's last pass and committed idle with
the arrival and its swing a pass later, before the gate, where retail's Ogre walks ten more passes
with the swing staged. The first walk step therefore also sets the walk's cursor so that, a pass
at a time, it reaches the RAM's node cursor (`RetailBattle::caster_cursor`) on the pass on which
the counter reaches the capture's (`CaptureApproach::walk_phase`, the `:yaw:cursor` tail of
`LEGAIA_BATTLE_APPROACH_YAW`). A cycle is a whole number of passes, because each restart
sets the cursor to zero (`sh zero,0x68` at `0x8004B068`): Mad Ogre's walk, `320` sixteenths
long at `24` a pass, repeats every `336`.

### Frame steps of the walk

If the walk clip is still running at the capture, the start uses the steps in the
frame-time ring
(`CaptureApproach::ring_steps`, `World::seat_capture_approach_start`). The newest passes whose
increments add up to the units left are the walk's: the attacker's start is moved back by
their vsyncs, the cursor by their advances, and the passes run with those steps.

`battle_nilboa_gi_delilas_strike` showed the need for it. Its stage's nearest stalagmite at the
top right was about a quarter brighter in retail and a few pixels left, and the whole backdrop was
about a fifth darker in the engine (the far wall and the mist too, with floor and bodies equal).

- The pillar is stage geometry. The state's actor lists have no live move-VM part (tick
  `0x80021DF4`), its packets are opaque `GT4`s on tpage `0x0D`, CLUT `0x77C2`, and their vertex
  colours differ between the state's packet buffers (`0x3C3C3C` / `0x525252` in one, `0x444444` /
  `0x5D5D5D` in the next), so the shade comes from the depth cue of the pass.
- The backdrop pair's `+0x78` weight was `1472` on both records in RAM (latch `ctx[+0x243] = 1`,
  step `3`) and `1792` in the replay. The walk clip's commit raises the latch (`FUN_8004E13C`,
  `0x8004E2C0`) on the pass that zeroes the close-up accumulator, and both run `step` a pass from
  there ([the
  latch](../../subsystems/battle-stage-camera/background.md#near-colour-and-depth-cue)). Retail's
  `1472`, its accumulator `184` and its walk cursor `184` all give `23` vsyncs of walk. The replay
  walked `28`.
- The counter climbed `28` units on both sides. Retail's history reads four step-`2` passes and
  then five step-`3` passes (the walk toward the camera costs `541..563` hsyncs a frame against
  `360..460` before it), and a step-`3` pass climbs `4` units in three vsyncs. The replay ran
  every pass on the default step, which turned the units into `28` vsyncs and fourteen passes.

With the ring's steps, the replay reaches its gate with retail's weight, accumulator,
counter and cursor (`image` and `camera` `1.000`).

### Choosing the gate

Four kinds of capture need a gate on something other than the close-up accumulator, which
counts from the walk's last restart and does not show the arrival:

| Capture | Gate | Examples |
|---|---|---|
| still on the walk clip in `0x1E` | the yaw counter (`ActionSteer::walk_clock`) | `king_frog`, `twin_tomb`, `warhalf`, `warman` |
| on the arrival pass, walk clip still bound, cursor `ctx[+0x15]` still `0` | that pass, with the counter set to retail's word (`ActionSteer::arrival`) | `battle_nilboa_lucifer_strike` |
| on the arrival pass, staged idle already committed (cursor `0`, accumulator `0`, clip `0`) | the accumulator, with the counter taken as the walk's last reading (`RetailBattle::arrival_pass`) | `battle_geremi_spikefish_strike` |
| a monster's strike clip | also the strike cursor `ctx[+0x15]`, because a longer queue plays the captured clip as a later swing | `battle_noaru_gilium_lv2_strike`, retail's first swing `0x08` against the engine's `0x07` then `0x08` |

- **Arrival pass.** The poll `0x19` has just stored `0x1E` with idle staged, and a one-swing
  stream's first loop pass stages its byte and leaves for `0x1F` together (`0x801E3734`,
  `0x801E3998`), so the state lasts one pass. A replay whose walk was shorter arrives with its
  counter short of retail's and has left the state before the counter would match. Its walk start
  takes the RAM's counter as the arrival reading, because the table on that pass is the approach's
  case 6, which `0x19` armed, and not case 7's. Computed from case 7's table, the arrival
  of `battle_nilboa_lucifer_strike` came out as `530`, the replay walked four passes from
  `z = 600`, and the gate was reached mid-glide from the earlier actor's framing (`camera`
  `.845`). Retail's position ring `+0x4C` shows a 27-pass walk at `48` units a pass from
  `z = 1600` (the ring jumps `800` units back from its seat at the clip boundary before it, where
  the cursor ring falls from `112` to `0`). On the counter `568` the replay's walk and camera
  match retail's.
- **Dating by the tween table.** Case 7 aims `0x700` under the approach's case 6 and arms
  `ceil(gap / 0xC)` again every pass, so the increments fall in one sequence (`150`, then by the
  step), and the table's increment gives the number of passes run (`strike_passes_off_table`):
  `battle_nilboa_warfish_strike` is on the first at accumulator `288`,
  `battle_map02_poisonous_worm_strike` on the second at `384`. The arrival's idle stage uses the
  `+0x1DC` bit-0 cut, which a walk entry with the `+0x76` lock refuses, so the walk plays on to
  its natural end and restarts the accumulator at each loop (the
  [commit](../../subsystems/battle-action/port.md#the-locked-walk-at-arrival)). The engine's clip
  age leaves those restarts out.
- If the engine left the state after retail's age without meeting the gate, the state is
  not run again on its last tick, because the mismatch was in another gate (a different
  swing).

### Framing on the arrival pass

On the arrival pass the camera's table was armed before the body moved. The poll's case 6
runs before the pass's anim tick, which ends the walk clip and moves the attacker back from
the arrival point, and before the pass's turn. The endpoint therefore frames the attacker's
position-ring
slot `1`, not the RAM's live pair, with the heading that the pass before left, which can be
computed from the table (the poll's case 6 at `0x801E3560` runs before the
turn at `0x801E3588`; `counter - yaw`, plus the half turn on style bit 0). `battle_geremi_spikefish_strike`'s table
ends on `(-188, 321)`, its ring slot `1`, where the RAM has `(-219, 417)`.

The headless framing endpoint is read with the attacker there (`RetailBattle::arrival_arm_snaps`),
and the bodies are then put on the RAM's ground.

- **Yaw.** The framing was computed from the counter value in the RAM (the poll moves the
  counter in its prologue and sets the framing after), and the probe may be one increment
  further, so the endpoint takes the difference back
  (`battle_map01_hornet_strike`: `588` against `584`, `camera` `1.000`).
- **Focus.** It is computed by the framing rule at that position. Shifting the replay's own
  endpoint by the distance of the ground snap kept the error of the replay's walk end,
  which can be off retail's ring slot
  (`battle_nilboa_lu_delilas_strike` `-14` where retail's slot reads `0`, and some forty
  arrival-pass strikes `9` to `15` units off on one axis).
- **Result.** With the walk placed from the counter alone, scores fell for the states whose
  endpoint the step back moved furthest (`battle_tunnela_mad_bird_strike` `.015`,
  `battle_geremi_spikefish_strike`
  `.010`). With this rule every arrival-pass strike in the corpus scores `camera` `1.000`.
  Case 6 frames the live pair, so no body pair is moved. When the body pair was moved
  instead, the replay's pose centroid put Gimard's endpoint `43` units off retail's.

### Displayed camera of a walker

The displayed frame is two passes back on the walk. The image child puts the walker on the
displayed frame's ring pair and sets its walk cursor there, as it does a struck body: the walk
carries it `speed * scale / 8` a vsync. The camera has to be walked back against the endpoint that
each earlier pass followed, because those passes armed the framing on the walker's earlier
positions.

| Frame | Endpoint of the earlier passes | Function |
|---|---|---|
| arrival pass, case 6 | the pass `k` back read ring slot `k + 1` | `arrival_end_shift` |
| strike loop, case 7 | the midpoint of the two body pairs, with the walker's pair one slot further back (position and pose at slot `2` against slot `1`): half the walk's step from the RAM's | `walker_end_shift` |
| return state `0x20`, case 7 | the same on each held pass | `walker_end_shift` |
| return state `0x20`, case 8 (a knocked-down or dying target) | the target's pair alone, so the target's whole step back | `return_target_end_shift` |

**Arrival pass.** Walked back against the RAM's endpoint alone, the frame stops short of a camera
that was following the walk. `battle_map02_lip_kid_strike` draws focus `(255, 687)` that way (ring
slot `1` is its endpoint `(83, 224)`); against the walker's slots it draws `(243, 657)`, and the
near body is on retail's. `image` then scores `1.000` there and on `battle_retona_lip_king_strike`,
`battle_map02_death_wings_strike`, `battle_deene_lapis_strike` and `battle_garmel_zeto_strike`.
Only `battle_town01_queen_bee_strike` scores lower, by one block.

The arrival pass also occurs with the walk clip still running: the staged idle has not committed
(all three clip-record slots on the walk, `+0x1D9` the walk), the cursor ring still steps along
the walk, and the table is still case 6's on ring slot `1`. `battle_ropeway_curry_devil_strike`
frames `(51, 276)`, slot `1`, with slot `2` at `(64, 347)`. Against the RAM's endpoint alone its
whole floor and backdrop were two to five pixels off retail's, with the HUD correct and the
3D scene shifted (`image` `.933`); against the walker's slots it scores `.999`.

**Confirming the step.** The walk back uses the history's frame step, so it takes the shift only
where the older ordering table's floor confirms that step (`arrival_end_shift_confirmed`). The
floor scores each candidate step on its best yaw within `8` units of the walk back's own
(`OLDER_TABLE_YAW_SLACK`), because the yaw's endpoint also moves between passes (the counter's
drift, the turn), which the one-pass walk back does not model. `battle_cave01_theeder_strike`
(history `2`) has an older table that fits the step-`2` walk back (focus z `466`) at `0.73` px on
a yaw `4` units short of the RAM's, and `1.27` px on the RAM's yaw, where step `3` gave
`1.21`, so the shift was not applied. Once the step is confirmed, its two passes walk back
with a shift of `56` to focus z `520`. A sweep of the displayed focus z scores best at
the same place (`518..=522`). `battle_cave01_theeder_strike`,
`battle_nilboa_lucifer_strike` and `battle_noaru_songi_strike` read `image` `1.000`, and no state
falls.

**Return state.** In a film of Gala's Flying Knee the endpoint is on the target's pair at
every return pass. Case 8 copies the target's pair into the endpoint, so the endpoint is
the pair
that the RAM's arm read. Ring slot `1` gives that pair if it can be decoded. If the clip
was looping in that slot (its decode blends toward the clip's first frame) and the target
has been at rest since, the endpoint gives the pair. Both cases build the table on the
action shots' divisor (`li a3,0xc` at
`0x801D67CC` / `0x801D6EF0`), so the walk back in the return state uses `0xC` and not an
estimate from the largest increment. `minigame_muscle_dome_retail_tornado_flame` shows
both: Red Piura's slot `1`
decodes `781` against an endpoint of `957`, and the estimate read `7`; its displayed focus z is
`940`, not `931`.

The child has the walker on that slot and compares its framing with that endpoint and not
with the RAM's (`RetailBattle::displayed_cam_end`), and every focus component takes the
walked-back pose.

### Yaw of the strike loop's first arm

Case 7 subtracts the heading that the pass before wrote. The loop turns the attacker onto the
target's body pair, and the walk states onto its live pair (`0x801E3568..0x801E3588` against
`0x801E36F0..0x801E371C`). Where the displayed frame is one arm into the loop (`walk_heading`),
the walk back therefore runs against that endpoint, and the body is drawn on the walk's heading.
The walker's nearest ring slot shows which case applies:

| Nearest slot | Treatment | Examples |
|---|---|---|
| `2` | takes the shift | Warhalf's yaw `795`, where the RAM's endpoint gives `759`, on heading `1836` for the RAM's `1730`. `battle_korb2_warhalf_strike`, `battle_tunnelb_warman_strike` and `battle_map02_mad_ogre_strike` read `image` `1.000`. A yaw sweep of the Warhalf child scores `.729`, `.845`, `.938`, `.785` at `700`, `759`, `800`, `850` |
| `3` | a pass later, no shift | `12` units of it cost `battle_noaru_gilium_lv2_strike` `.319` |
| `3`, walker kept on the walk clip by the `+0x76` lock | takes the shift: its loop passes move it back from the target one ring step at a time, so the displayed frame is still the walk's last pass | `battle_geremi_ogre_strike`, `304`, `317`, `330` off on slots `3`, `2`, `1`; a yaw sweep peaks at `190` where the RAM's endpoint gives `168`, and the shift gives `189`. `battle_vozz_twin_tomb_strike`, `battle_map03_dark_ogre_strike` and `battle_tunnelb_gel_frog_strike` read `1.000` |
| RAM pass has just committed the swing, clip-record ring (`+0x234`) still on the walk's record on slots `1..=3` | takes the shift | `battle_map03_moldy_worm_strike`, swing clip `5` on the RAM's pass alone, yaw `1429` to `1438`, `image` `1.000` |
| arrival off the walk clip, its record changed by slot `2` | keeps the RAM's endpoint | Gilium's and `battle_korb2_medusa_strike`'s children peak on it |

### Endpoints one pass apart

Case 7 arms (`0x801E36E8`) before the pass turns the attacker (`sh v0,0x46(s3)` at `0x801E371C`),
so retail's endpoint subtracts the previous pass's heading while the capture has this
pass's. If the two are within `8` units, the probe's yaw endpoint is replaced by retail's
(`ground_snap::strike_heading_target`): `battle_map01_gobu_gobu_strike` probes `2944` against
retail's `2941` on the captured words.

In a magic band's shot the difference is in the other direction. `0x2B` arms it once, so
its table has that pass's counter, while the probe reads the RAM's, which has moved since.
The same `8`-unit rule
applies (`battle_garmel_songi_hyper_wave_mid_cast`, endpoint `3121`, probe `3124`, three passes
in).

The close-up accumulator shows with which steps those passes ran. Each `0x2B` pass adds `8
* step`
of its own step, so the passes since the clip commit sum to `ctx[+0x87C]`. If the sum
matches only without the newest history entry, that entry belongs to the pass to come, and
the displayed
frame is walked back on the older two (`frame_step::magic_band_older_steps`). Songi's capture
reads `48` over `3, 2, 2, 2`: walked back two step-`2` passes on the shot's own divisor it is at
yaw `3971`, TR z `5066`, while two step-`3` passes would go past that to the shot's origin.

### First pass of case 7

In a capture one pass younger, the screen does not show case 7's framing yet. The walk's
next pass commits
the arrival's idle stage at cursor `0`, its walker step still runs on case 6's table, and only
then does its SM pass arm case 7. A capture on the commit's next cursor (clip-record ring `+0x234`
slots `0` and `1` alike, slot `2` the walk) has therefore walked one pass on case 7's table, and
the frame two passes back came before it. Case 7's `0x700` unwrap makes that table's increment
large, so walking both passes back along it ends hundreds of units away:
`battle_map01_gomboo_strike` was on yaw `896` where the frame shows about `290`.

The walk back takes the case-7 pass and then steps away from case 6's aim on the walk's last pass
(`walk_arm_prior_end`: `counter - heading` with the style's half turn, on the heading stored the
pass before, and the focus on the walker's live pair, ring slot `2`). A walk kept running by the
`+0x76` lock makes no such commit. There the arrival is the walker's nearest ring slot, and it
counts only while one pass back along case 7's table is still within a table step of case 6's aim
(`battle_nilboa_warfish_strike` `2` units off, `1.000`; `battle_korb2_warhalf_strike`, a pass
older, about `566` off, keeps [the walk back above](#displayed-camera-of-a-walker)).

## The ground at the phase

The undrift search gets each combatant within some units of its captured pair, and the
framings use these positions: case 6 the acting seat's live pair, cases 7 and 8 the body
pairs, every case
the heading. Once the drive has reached the phase, both the headless channel and the image
child
therefore put each combatant on its captured live pair and heading before the camera is aligned
(`legaia_engine_capture::ground_snap`, `LEGAIA_BATTLE_GROUND_SNAP`). The ground drift that the
undrift search reads is measured first.

This also applies to menu drives. A menu capture's close-up (case 0) is yawed
`0x8F0 - actor[+0x46]`, and the member's heading is the one that an earlier round's turn left. Che
in `delilas_che_hammer_gaps_v3` is at heading `113`, so his ring framing reads yaw `2175`, against
the `2288` of an unturned member.

- **A gauge that sets a body's size** is seeded with its bars. Dohati's size class, scale
  and radius
  follow his Spirit gauge
  ([battle](../../subsystems/battle.md#per-frame-actor-maintenance-fun_8004ce2c)), so the
  bar seed and the later placement both include the capture's `+0x170` (`:g<gauge>`,
  `RetailBattle::dohati_gauge`). The later placement sets the gauges at the seed's entry
  (`BattleActionHost::seed_entry`,
  `World::seed_capture_gauges`), before the framing depth `FUN_801F0348` reads the size byte. The
  replay's round had raised the gauge to `16`, so `battle_dohaty_dohati_strike`'s seed framed on
  size `26` (TR z `5324`) where retail's gauge `8` gave `25` (`5120`; camera `1.000`).
- **A reacting monster** is moved until its body pair is the captured one, because a body on a
  reaction clip (`2`..`5`, `0x0B`) at another keyframe than retail's has its centroid elsewhere
  for the same live pair (`rim_elm_gimard_seru_capture_before`'s Gimard on its get-up: engine body
  `(244, 1110)` against retail's `(230, 1053)`). So is the acting seat in the strike band
  `0x1E..=0x20`, whose framing (case 7) reads body pairs. A party member's reaction is set on its
  displayed keyframe ([the keyframe of each
  body](battle-history.md#the-keyframe-each-body-stands-on)), which the RAM's body pair does not
  describe. An actor with no pose has no centroid to move.
- **The framing** is recomputed on that ground, because the glide in flight was armed on the
  replay's. A copy of the camera is stepped once as a probe
  (`World::battle_camera_framing_now`) before and after the move, which gives the rule's
  endpoint for each. If a component's glide already has the first probe's endpoint, that
  endpoint is moved by the difference between the probes (which cancels the counter advance
  of the probe step). Any other component takes the second probe's endpoint. The glide is
  then
  aligned to retail's live pose only on the components whose endpoint that framing agrees with
  (`BattleCamera::align_glide_origin_to`), so a framing that the rule gets wrong is still
  visible in the score.
- **Live pairs for drawing.** Once the image child's alignment has taken retail's live pose on
  every component, the camera no longer reads the engine's bodies, so the child puts every
  combatant back on its captured live pair before drawing. Retail's draw `FUN_80048A08` poses a
  body from its live pair, and a body moved by the gap between two centroids is drawn that far
  off: in `battle_vahn_tri_somersault_super` (a counter in the strike band) Vahn was `62` units
  and the reacting monster `76` units off. With a partly aligned camera the body-pair
  ground stays, because the camera's own framing still reads it.
- **Past the end signal** the same applies. The replay runs its one action from the capture's
  closing ground, so `battle_results_gimard_retail`'s Vahn walks `875` units past his captured
  `(-33, 126)`. The results framing is `0x800 - actor[+0x46]` on his body pair, so the
  heading and the ground explained the whole camera difference.

<a id="combatants-that-had-already-acted"></a>

## Combatants with a finished turn

A capture of a party member's action is somewhere inside a round, and the drive replays that round
from its prompt. The round's seeder `FUN_801DA780` gives every living combatant a non-zero
initiative key `+0x16C`, and the action SM's `0x0C` dispatch zeroes the one it takes
(`sh zero,0x16c(s3)` at `0x801E2CDC`), so a living combatant whose key reads `0` has already had
its turn. With a key it would act a second time before the capture's seat does:

- it walks away from the place where the seed put it, and the framing follows positions
  that never occurred in the capture;
- it swings at a party already hurt by its first swing. `player_steal_skeleton_banner`'s lone Vahn
  has `17` of `219` HP and both skeletons' keys are used up. Replayed, they kill him on
  every stream but one, and on that one the second skeleton walks `740` units before he moves.

On a pad-driven capture of a **party** seat, the engine key of every other living combatant
whose key is `0` in the capture is therefore set to zero on the first battle tick
(`RetailBattle::engine_init_keys` over `RetailBattle::engine_spent_keys`; the `:k` tail of a
`LEGAIA_BATTLE_BARS` entry carries it to the image child, and `apply_bar_seeds` sets `init_key`).
The capture's seat keeps the key it rolled.

The keys have to be rolled first. The seeder runs at the round start, after the opening's passes
([the opening's rand
order](../../subsystems/battle-stage-camera/camera-opening.md#the-openings-rand-order)), so on the
first battle tick no key exists yet. `apply_bar_seeds` rolls them there
(`World::seed_battle_initiative`) and then zeroes the used ones. The round start then finds
a non-zero key and rolls none. When the zeroes were written before any key was rolled,
every key was zero, so the round start rolled them all, and a member that had already acted
struck first:
`battle_garmel_party_gala_flying_knee_mid` reached its gate rounds later on another target on
every stream of the list (`camera` `.71`).

Six captures change, and none scores lower:

| State | `camera` | `image` |
|---|---|---|
| `player_steal_skeleton_banner` | `1.000` | `1.000` |
| `rim_elm_gimard_victory` | `.996` | `.996` |
| `super_queue_replace_*` (three) | `1.000` | `1.000` |
| `battle_vahn_tri_somersault_super` | `1.000` | `.994` |

### Exceptions

- **A monster's action replays the rest of the round.** The turn pick `FUN_801DABA4` takes the
  highest key, so the capture's keys are the rest of that round: `0` for each combatant that
  already acted, live for each still to act. The seed sets every combatant to its captured key (a
  downed one to `0`) and the actor to one above them all (`RetailBattle::engine_init_keys`;
  `:k<key>` in the child env). With the engine's own roll, seat `4` of
  `battle_retona_viguro_lv2_thunder_break_mid_cast`, whose swing is already in the captured
  HP, struck a second time before the caster, and
  `battle_map01_lippian_kiss_of_death_mid_cast`'s other two monsters acted first.
  - Under a monster's cast a spent party member is the exception: the drive gives it the
    Spirit command, which changes no bar, and it repeats its turn before the caster. When
    he skipped the turn, the lone Vahn of the
    three `koru_*_mid_cast` captures left the yaw counter some `1650` units off retail's (`camera`
    `1.0` to `.875` on each). Under a strike it would commit Attack, so it skips its turn
    like the monsters that have acted.
  - The HUD's HP readout gains (Viguro's Gala on `875` where the extra swing left `846`,
    `battle_korb2_aluru_strike`'s on `1287`, not `1129`). The frame scores change only a
    little, some up and some down: `image` down `.026` on Viguro, whose difference is the
    cast's particle placement,
    down `.024` on Aluru, whose stream and swing frame changed, up `.014` on
    `battle_rugi_slippery_poisonous_breath_mid_cast`.
- **A live key is kept.** The turn pick chose the acting seat before such a combatant, so
  it had not acted yet in retail. In `battle_melee_hit_spark` Gimard has the key `26` and
  Vahn's is `0`, yet on every stream Gimard swings first in the replay, and the knockback
  moves Vahn `159` units before his own turn. If Gimard is made to skip the turn, the round
  runs in retail's order and Vahn ends within `19` units of his pair (`50` otherwise), but
  the frame shows him on another heading (`image` loses
  `.092`) and `nivora_duel_pre_plasma_strike` falls by `.209`.
- **A revived victim keeps its key.** A victim seeded at `1` HP for the replayed kill also
  has the key `0`. If it skips the turn, the two `rim_elm_gimard_seru_capture_*` drives
  frame Vahn's last swing some fifty yaw units further off (`camera` loses `.030` and
  `.035`).

### Rounds in which the party used Spirit

A monster's Attack is replayed with the party on Spirit if the whole party used Spirit in
the capture's round (`+0x1DE == 4` on every seat, `RetailBattle::party_spirit_round`, the
drive's
`spare`). Every monster-strike capture in the library is from such a round, with each
monster on its full HP. If the party attacked in the drive, it could defeat a monster that
is still alive in the capture: `battle_tunnelb_warman_strike`'s Warman A and
`battle_retona_king_frog_strike`'s second
monster sank through the floor in the replay's fade, while in retail they are idle behind
the fight.

- **Seats that could not command** count as skipping the turn: a Numb or Stone member has
  category `0`
  (Numb zeroes `+0x1DE` at `0x801EC09C`), as does a fallen one. `battle_deroa_iota_v2_strike`'s
  Spirit pair beside a Numb Noa is such a round; read as a swing, it struck Iota A down and its
  additive defeat fade drew a white body over the cave's mist.
- **Ailments and bars.** The monsters still take their turns in the replay's rounds, and
  can cause an ailment that did not occur in the captured fight.
  `battle_korb2_medusa_strike`'s replayed Medusa
  petrified Vahn in an earlier round, so the frame drew him as an opaque grey Stone body where
  retail's status word reads `0` and its near-camera ghost is a faint trace. When the
  capture's seat seeds its action, the harness therefore removes every ailment that is not
  in the captured word (`BattleState::capture_reseat_bars`), from both the tracker and the
  raw bits that a
  cast module wrote, because the HUD gauge and status element read the whole word
  (`battle_korb2_ghost_knight_strike`'s replayed Curse tinted Vahn's readout where retail's reads
  `0`). It also restores the HP and MP of a combatant standing on both sides
  (`battle_tower_guardian_strike`'s Vahn read `258` where retail's reads `498`).
- **Focus of the framing.** The endpoint of a strike framing moves with a walker, so the child's
  framing on the displayed ground has to be tested against the displayed pass's own endpoint ([the
  walker's camera](#displayed-camera-of-a-walker)). Compared with the RAM's endpoint, it
  was off by the walker's half step and kept its own glide's focus
  (`battle_retona_king_frog_strike`, focus z `541`
  against retail's displayed `512`, `image` `.928`; `.984` with the rule).

<a id="the-mystic-shield-a-capture-already-holds"></a>

## Mystic Shield

Cort raises his Mystic Shield on an earlier turn (PROT 0940's arm 4), and its sphere stays on him
for the rest of the fight
([cast-module](../../subsystems/cast-module/camera.md#the-mystic-shield-effect)). In such a
capture the shield word `_DAT_8007BD84` is non-null, and the replayed fight casts no shield
before the captured phase. `RetailBattle::mystic_shield` reads the word, and the seed
raises the shield on the first battle tick, together with the bars: the headless seed
directly, the image child through
`LEGAIA_BATTLE_MYSTIC_SHIELD=1`. `cort_guilty_cross_mid_cast` and `cort_mystic_circle_mid_cast`
are the two states.

The sphere's texture is a page that its second part, the render-mode-4 scroller `0x80078720`,
rolls one row at a time, so its position depends on the time since the shield was raised. Raised
on the first battle tick, the engine's page was rotated by `212` rows against retail's on
`cort_guilty_cross_mid_cast`, with the CLUT at `(0, 485)` byte-identical. The image child
therefore takes every live battle scroller's rect as the displayed frame held it, through the
`LEGAIA_SEAT_VRAM_RECTS` file that the field child uses
([scrollers](seeding-timing.md#vram-scrollers-and-flipbooks)), written after the battle VRAM
pass's own rotations (`World::apply_battle_vram_moves`). The two shield frames read `.772` and
`.986` with it, `.387` and `.630` without. `gimard_burning_attack`'s fire tunnel, a scroller of
PROT 0903's, scores `.786` on the same seed, `.569` without.
