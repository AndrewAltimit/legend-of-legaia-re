# Battle states: pushes, recentres and walks

Part of the [retail comparison corpus](../retail-compare.md): the arts list, double pushes, recentres, the walk phase, spent turns and the Mystic Shield.

## An open arts list

An arts-entry capture with the Triangle list open (menu flow `0x50`, list bits
`0x801F4E09 & 0x81 == 0x81`) seats the engine's entry on retail's page
(`_DAT_8007B458 / 5`) and slide counter (`0x801F4E0A`):
`LEGAIA_SEAT_ARTS_LIST=<page>,<slide>`, `BattleState::seat_arts_list`. The drive
reaches the entry but presses no Triangle, so without the seat the frame shows
the list closed. The `arts_list_*` states were played forward from the
`arts_bar_*` ones on the retail disc by
`scripts/pcsx-redux/autorun_arts_list_capture.lua`, pad only.

## A push the capture already holds

A capture inside an action stands its combatants where that action had already
moved them - a target shoved back by its hits, a member knocked down by a
spell. The drive replays the action from that ground, so every push lands twice
(`battle_gimard_tail_fire_a`'s Vahn ends `129` units behind his captured pair,
and the framing that follows him loses Gimard off the frame's edge).

No word in the capture holds the ground the action started from, but the
engine's own replay measures the push:

1. A driven action that reaches its phase is run once more on the same stream
   from `captured - drift` (`RetailBattle::undrift`, any axis moved by at least
   `UNDRIFT_MIN`).
2. The second run is kept when it stands the placed combatants at least
   `UNDRIFT_MIN` nearer their captured pairs than the first
   (`ground_residual`). A few units either way is two replays of one push,
   and a separation push makes that common: `FUN_80050BB8` pushes a pair
   until it stands outside `(r_a + r_b) / 6` wherever it started, so seeding
   the pair back only walks it further off and the residual wanders round
   after round. `battle_bylon_theeder_v2_thunderbolt_mid_cast`'s Theeder and
   Gala read `60`, `58`, `62` and `50` over the rounds, and the last moved
   Gala `35` units, which shifted the prompt framing's box the displayed
   walk starts from (`image` `.948` to `.999`, harness-only).
3. The acting seat's own drift is its approach, whose direction is the heading
   every framing case subtracts, so it is tried under two rules
   (`UndriftActing`). Under the first a seat that walked moves with its
   **target's** drift (the pair keeps the first run's geometry) and a caster
   that stood stays put. Under the second it moves back by its **own** drift
   like everyone else.
4. A replayed push depends on where it starts, so one step back can still
   stand a combatant short. The own-drift rule is re-run on each run's own
   drift (`captured - drift` again) for four rounds and keeps its nearest
   run. A round that lands further off does not end the iteration: the push
   is not monotone in where it starts, and with the attacker's in-range
   back-off `noa_levelup_fight_pre`'s second round lands `396` units further
   off than its first while a later one lands nearest. The own-drift run, like
   the target's-drift one, replaces what stands only when it stands the fight
   at least `UNDRIFT_MIN` nearer.
5. A capture past the end signal is not re-run: the win pose's own travel is not
   a push the capture holds twice.

The second rule is what `rim_elm_gimard_seru_capture_before` / `_after` need:
Vahn ends his swing `108` units off the pair his target's drift names, and
the yaw his heading feeds read `82` off with it.

## A recentre the capture already holds

Every action's seed recentres the formation ([`FUN_801EFE44`](../../subsystems/battle-action-helpers.md#fun_801efe44---the-action-seeds-formation-recentre)) on the ground it stood on **before** the action moved anyone. A capture holds only the ground after, and the recentre's result depends on the formation's shape, not on where it starts - so replaying it over the captured shape places the fight where retail never stood, and the undrift passes cannot take it back (`horn_summon_mid_cast`: the stager had walked the party to `z = 400`, and the replayed recentre threw the whole fight back about `600` units).

A seed that places ground therefore holds the seed recentre for the fight (`BattleState::seed_recentre_held`, raised by `apply_bar_seeds`, so the image child holds it too). The make-way step is a push like any other and stays with the undrift.

The same holds for the round start's squash and recentre (`FUN_801D388C`, `World::normalize_battle_formation`): the capture's round began on it before the actions that left the captured ground, and replayed over that ground it boxes a formation the round's strikes have already pulled out of shape. `cort_evolved_card_pre_doomsday` (Gala's strike on Cort, Cort `425` units up the field) stood every combatant about `(-100, +360)` off its captured pair, which no undrift pass can take back since the shift depends on the shape alone. The held recentre covers both.

A driven capture of a strike also replays rounds its history did not, and every walk and push in them carries the formation further off (`battle_chitei2_gilium_strike`'s drive ran four rounds and stood the party up to `2000` units from its pairs).
Retail's own action seeded on the ground the capture holds: state `0x0C` recentres the formation so an Attack's target sits on the origin, and the capture's target reads `(0, 0)`.
So each time the capture's acting seat seeds an action, the engine stands every other combatant back on its captured pair (`BattleState::capture_reseat`, armed by `legaia_engine_capture::bar_seeds::arm_capture_reseat` on both sides; `LEGAIA_BATTLE_RESEAT` for the image child), and the action plays from there.
A melee capture's bystanders already hold state `0x14`'s [make-way step](../../subsystems/battle-action-helpers.md#the-make-way-step-state-0x14-and-the-sm-tail), so the replayed step moves them that far again: `battle_map03_moldy_worm_strike`'s three bystanders end a whole step, `(-48, -192)`, past their pairs (the capture's headings `ctx[+0x6E6 + i*2]` all read `0x8A8`, the engine's own, and its countdown `ctx[+0x6D6]` reads `0`).
The ground snap stands them back at the phase, so no frame shows it. Standing them back by the step at the re-seat instead moved no image score, and it changes the drive the image child replays: `battle_noaru_gilium_lv2_strike`, `battle_jou_kemaro_v3_strike` and `battle_korb2_ghost_knight_strike` lost their gates until the child stood them back too, and then a moldy-worm child drew the Acid Slime twice.
The attacker is not stood on its captured pair: that is where its walk ended, and the walk is what the action's yaw counter `ctx[+0x6DA]` clocks (`battle_korb2_medusa_strike` holds `664`, about `75` step-`2` passes past the Attack arm's `0x200` rung, `0x801E2F20`). Stood there it arrives at once, the counter short by the whole walk; left on the replay's ground it walks from wherever earlier rounds put it - `battle_korb2_medusa_strike` came in from behind the party, and the case-7 yaw, `counter - heading`, framed the strike from the far side. The case-7 camera read `0.875` on nine monster-strike states for that reason.

So a monster-melee capture also places the walk's start (`BattleState::capture_approach_yaw`, `RetailBattle::capture_approach_yaw`; `LEGAIA_BATTLE_APPROACH_YAW` for the image child). A monster's counter after the Attack arm has one rung, since the swing-clip re-seed is a party seat's (`FUN_8004E13C`, gated on `ctx[+0x13] < 3`), and it climbs `max(1, 4 * step / 3)` an SM pass. The walk is a straight line: every approach pass re-faces the attacker onto the target's live pair (`0x801E32EC..0x801E3318`), and its root motion runs along that heading. So retail's start lies on the ray from the target's captured pair through the attacker's, as far back of the strike pair as the walk covers in the counter units from `0x202` to the arrival:

| Step | Where | What |
|---|---|---|
| arrival reading | harness | the capture's counter less the passes since the walk ended: the accumulator dates the strike clip the capture sits in (`8 * step` a framing call), plus the arrival pass and the loop's first |
| seed `0x0C` | `World::stand_capture_attacker_off_reach` | stands the attacker on the ray, back by the tag-`1` walk entry's speed (`FUN_80050E2C`'s fallback at `0x801E32B0`; `speed * scale / 8` a vsync) times the counter units to arrival, so the bystanders' make-way at `0x14` reads its path and `0x14`'s in-reach shortcut (`0x801E320C`) cannot skip the walk |
| first walk step | `World::seat_capture_approach_start` | re-seats it on the ray from the counter it walks off, now that the playing clip's speed is known |
| walk phase | `World::seat_capture_walk_phase` | on a capture still on its walk, stands the walk's cursor where it reaches the RAM's on the capture's counter ([the walk phase](#the-walk-phase)) |

Only a walk onto the capture's own target is placed, so the replay's earlier attacks by the same seat walk from where they stood.

### The walk phase

A capture still on its walk in `0x1E` holds its swing staged behind the walk (`+0x1DC =
3`): the arrival staged idle under bit 0 (`0x801E35BC..0x801E35C8`), the loop its swing
under bit 1 (`0x801E3758`), and a walk entry carrying the `+0x76` lock refuses both cuts
(`0x80047940..0x80047948`), so the walk's natural end commits whatever is staged
(`0x80047B54`). Where the walk's cycle stands at the arrival therefore decides the
swing's pass, and the counter alone does not place it: the replay's walk runs from its
own commit. `battle_map02_mad_ogre_strike`'s replay arrived on its walk's last pass,
committed idle with the arrival and its swing a pass later, before the gate, where
retail's Ogre walks ten more passes with the swing staged. So the first walk step also
stands the walk's cursor where, a pass at a time, it reaches the RAM's node cursor
(`RetailBattle::caster_cursor`) on the pass the counter reaches the capture's
(`CaptureApproach::walk_phase`, the `:yaw:cursor` tail of `LEGAIA_BATTLE_APPROACH_YAW`).
A cycle is whole passes: the re-commit zeroes the cursor (`sh zero,0x68` at
`0x8004B068`), so Mad Ogre's `320`-sixteenth walk at `24` a pass cycles on `336`. A
harness seat.

Three gates keep the drive on the captured swing once the walk is right. A capture still on the walk clip in `0x1E` (`king_frog`, `twin_tomb`, `warhalf`, `warman`) is placed by the counter, not the accumulator (`ActionSteer::walk_clock`).
A walk-clip capture saved on the arrival itself, the cursor `ctx[+0x15]` still `0`, is the exception (`ActionSteer::arrival`): the poll `0x19` has just stored `0x1E` with idle staged, and a one-swing stream's first loop pass stages its byte and leaves for `0x1F` together (`0x801E3734`, `0x801E3998`), so the state lasts one pass. A replay whose walk was shorter arrives with its counter short of retail's and is past the state before the clock is due, so the gate is that pass and the counter is pinned to retail's word there.
Its walk start takes the RAM's counter as the arrival reading: the table on that pass is the approach's case 6, which `0x19` armed on its way out, not case 7's ladder, so `strike_passes_off_table` reads no pass count off it. Read off the ladder, `battle_nilboa_lucifer_strike`'s arrival came out `530`, the replay walked four passes from `z = 600` and reached the gate mid-glide from the earlier actor's framing (`camera` `.845`); retail's position ring `+0x4C` shows a 27-pass walk at `48` units a pass from `z = 1600`, the ring jumping `800` units back from its seat at the clip boundary before it (the cursor ring falls from `112` to `0` on that slot). Seated on the counter `568`, the replay's walk runs to retail's arrival reading and its camera lands on retail's (`camera` `.845` to `1.000`).
A capture on the same arrival pass whose staged idle has already committed (cursor `0`, accumulator `0`, clip `0`) is not a walk-clock capture, but its counter is the walk's last reading too, where the accumulator rule adds the arrival pass and the loop's first (`RetailBattle::arrival_pass`).
On that pass the table was armed before the body moved: the poll's case 6 runs ahead of the pass's anim tick, which cuts the walk clip and steps the attacker back off the arrival, and ahead of the pass's re-face. So the endpoint frames the attacker's position-ring slot `1`, not the RAM's live pair, on the heading the pass before left, which the table names (`counter - yaw`, plus the half turn on style bit 0): `battle_geremi_spikefish_strike`'s table ends on `(-188, 321)`, its ring slot `1`, where the RAM holds `(-219, 417)`.
The headless framing endpoint is read with the attacker seated there (`RetailBattle::arrival_arm_snaps`), then the bodies stand on the RAM's ground.
The arm read the counter the RAM holds (the poll drifts it in its prologue and arms after), and the probe may stand a rung on, so the endpoint takes the difference back (`battle_map01_hornet_strike`: `588` against `584`, `camera` `.993` to `1.000`).
Its focus is the law's arm on that seat outright: carrying the replay's own
endpoint by the snap's move kept wherever the replay's walk ended, which can
stand off retail's ring slot across the walk (`battle_nilboa_lu_delilas_strike`
`-14` where retail's slot reads `0`, and some forty arrival-pass strikes `9` to
`15` units off on one axis); on the law's own arm the live focus is retail's. Placing the walk on the counter alone cost the states whose endpoint the step-back moved furthest (`battle_tunnela_mad_bird_strike` `.996` to `.981`, `battle_geremi_spikefish_strike` `.999` to `.989`); with the arm seat every arrival-pass strike in the corpus reads `camera` `1.000` (`battle_garmel_zeto_strike` `.988` to `1.000`). Case 6 frames the live pair itself, so the seat moves no body pair: seated through the body pair the replay's pose centroid put Gimard's endpoint `43` units off retail's.
The displayed frame of such a capture stands two passes back on the walk, and each of those passes re-armed case 6 on the walker's live pair a ring stride further back: the arm of pass `k` back read ring slot `k + 1` (`arrival_end_shift`).
Walked back against the RAM's endpoint alone, the frame stands short of a camera that was chasing the walk (`battle_map02_lip_kid_strike` draws focus `(255, 687)`, ring slot `1` its endpoint `(83, 224)`); walked back against the walker's slots it draws `(243, 657)`, and the near body that seemed a few pixels off sits on retail's. `image` rises `.890` to `.980` there, `battle_retona_lip_king_strike` `.904` to `1.000`, `battle_map02_death_wings_strike` `.888` to `.993`, `battle_deene_lapis_strike` `.897` to `.961`, `battle_garmel_zeto_strike` `.932` to `.990`; of the arrival-pass strikes only `battle_town01_queen_bee_strike` moves the other way, one block (`.998` to `.997`).
The walk back steps those passes on the frame history's step, so it takes the shift only where the older ordering table's floor confirms that step (`arrival_end_shift_confirmed`). The floor scores each candidate step on its best yaw within `8` units of the walk back's own (`OLDER_TABLE_YAW_SLACK`): the step is how far the walker moved the table, and the yaw's endpoint moves between passes on its own clock (the counter's drift, the re-face), which the one-pass walk back does not model.
Held to the candidate's yaw, those few units outweighed the focus: `battle_cave01_theeder_strike` (history `2`) has an older table that fits the step-`2` walk back (focus z `466`) at `0.73` px on a yaw `4` units short of the RAM's, and `1.27` px on the RAM's yaw, where step `3` read `1.21` and refused the shift.
Confirmed, its two passes walk back against a shift of `56` to focus z `520`, where a sweep of the displayed focus z reads best (`518..=522`); `image` `.974` to `1.000`, `battle_nilboa_lucifer_strike` `.990` to `.999`, `battle_noaru_songi_strike` `.957` to `.962`, and no state falls.
The arrival pass also comes with the walk clip still running: the staged idle has not committed (all three clip-record slots on the walk, `+0x1D9` the walk), the cursor ring still steps along the walk, and the table is still case 6's on ring slot `1`, so the passes back chased the walker the same way. `battle_ropeway_curry_devil_strike` frames `(51, 276)`, slot `1`, with slot `2` at `(64, 347)`; walked back against the RAM's endpoint alone its whole floor and backdrop stand two to five pixels off retail's, the 3D scene shifted against an exact HUD (`image` `.933`), and against the walker's slots it reads `.999`. `battle_balden_verial_strike` rises `.930` to `1.000` and `battle_nilboa_gi_delilas_strike` `.829` to `.885`; no other state moves.
What `battle_nilboa_gi_delilas_strike` parted on next was the stage's nearest stalagmite at the top right, which retail draws about a quarter brighter than the replay did and a few pixels left. It is stage geometry, not an effect part: the state's actor lists hold no live move-VM part (tick `0x80021DF4`), and the pillar's packets in RAM are opaque `GT4`s on tpage `0x0D`, CLUT `0x77C2`. Their vertex colours differ between the state's packet buffers (`0x3C3C3C` / `0x525252` in one, `0x444444` / `0x5D5D5D` in the next), so the shade is the depth cue of the pass the camera sweep stands on.
The whole backdrop, not the pillar alone, read about a fifth darker in the engine (the far wall and the mist too, the floor and bodies equal), and the backdrop pair's `+0x78` weight said why: the state's RAM holds `1472` on both records (latch `ctx[+0x243] = 1`, step `3`), the replay held `1792` at its gate.
The latch is not raised early. The walk clip's commit raises it (`FUN_8004E13C`, `0x8004E2C0`) on the pass that zeroes the close-up accumulator, and both clocks run `step` a pass from there ([the latch](../../subsystems/battle-stage-camera.md#near-colour-and-depth-cue)), so retail's `1472` and its accumulator `184` both say `23` vsyncs of walk, and its walk cursor `184` agrees.
The replay walked `28`. The counter climbed `28` units over the walk on both sides, but retail's frame history reads four step-`2` passes and then five step-`3` passes (the walk toward the camera costs `541..563` hsyncs a frame against `360..460` before it), and a step-`3` pass climbs `4` units in three vsyncs.
The replay ran every pass on the default step, so the walk-start seat turned the units into `28` vsyncs of distance and the walk took fourteen passes.
The walk-start seat (`World::seat_capture_approach_start`) now takes the ring's own steps for a walk still on its clip at the capture (`CaptureApproach::ring_steps`): the newest passes whose increments add up to the units left are the walk's, the attacker stands back by their vsyncs, the cursor by their advances, and the passes run on those steps.
The replay then reaches its gate on retail's weight, accumulator, counter and cursor together (`image` `.929` to `.999`, `camera` `1.000` held). A harness seat: the default step pin is the drive's, and what the engine's own frame pricing makes of that walk is the frame-cost model's question.
The counter's reading comes off the tween table, since the accumulator counts from the walk's last loop re-commit and says nothing of the arrival. Case 7 aims `0x700` under the approach's case 6 and re-arms `ceil(gap / 0xC)` every pass, so the increments fall on one ladder (`150`, then by the step) and the table's increment names how many passes have run (`strike_passes_off_table`): `battle_nilboa_warfish_strike` sits on the first at accumulator `288`, `battle_map02_poisonous_worm_strike` on the second at `384`.
The arrival's idle stage rides the `+0x1DC` bit-0 cut, a walk entry carrying the `+0x76` lock refuses it (`0x80047940..0x80047948`), and the walk plays on until its natural end, restarting the accumulator at each loop re-commit (the [commit](../../subsystems/battle-action.md#the-locked-walk-at-arrival)); the engine's clip age leaves those re-commits out.
The image child stands such a walker on the displayed frame's ring pair and seats its walk cursor at the displayed frame, as it does a struck body: the walk carries it `speed * scale / 8` a vsync, two game frames of which separate the screen from the RAM (`battle_korb2_warhalf_strike` `image` `.812` to `.824`, `battle_tunnelb_warman_strike` `.759` to `.801`).
Its camera is walked back against the endpoint each earlier pass chased: case 7 focuses the midpoint of the two body pairs, and the pass before the RAM's framed the walker's pair one ring slot further back (`walker_end_shift`, the position ring's slot `2` with the pose at the cursor ring's slot `2`, against slot `1`), so its focus endpoint stood half the walk's step from the RAM's.
The return state `0x20` re-arms the same way on each held pass, and when it arms case 8 (a knocked-down or dying target) the focus is the target's pair alone, so the pass before stood the target's whole step back (`return_target_end_shift`; a film of Gala's Flying Knee holds the endpoint on the target's pair at every return pass).
Case 8 copies the target's held pair into the endpoint, so the endpoint is the pair the RAM's arm read; ring slot `1` stands in for it where it decodes, and where that slot ran into its own loop (its decode blends toward the clip's first frame) a target at rest since names it by the endpoint itself. Both cases build the table on the action shots' divisor (`li a3,0xc` at `0x801D67CC` / `0x801D6EF0`), so the return state walks back on `0xC`, not the largest increment's own estimate. `minigame_muscle_dome_retail_tornado_flame` holds both: Red Piura's slot `1` decodes `781` against an endpoint of `957`, and the estimate read `7`; its displayed focus z stands on `940`, not `931` (exact `.513` to `.992`).
The child, standing the walker on that slot, tests its framing against that endpoint rather than the RAM's (`RetailBattle::displayed_cam_end`), and every focus component takes the walked-back pose (`battle_retona_king_frog_strike` `.928` to `.984`, `battle_tunnelb_warman_strike` `.813` to `.848`, `battle_korb2_warhalf_strike` `.824` to `.846`).
The strike loop's first arm chased another yaw. Case 7 subtracts the heading the pass before wrote, the loop re-faces onto the target's **body** pair and the walk states onto its **live** pair (`0x801E3568..0x801E3588` against `0x801E36F0..0x801E371C`), so where the frame on screen stood one arm into the loop (`walk_heading`), the walk back runs against that endpoint rather than the RAM's, and the body draws on the walk's heading.
A monster whose nearest ring slot is `2` is that case: Warhalf's yaw `795`, where the RAM's endpoint gives `759`, on heading `1836` for the RAM's `1730` (`battle_korb2_warhalf_strike` `image` `.845` to `.971`, `battle_tunnelb_warman_strike` `.848` to `.982`, `battle_map02_mad_ogre_strike` `.984` to `.994`; a yaw sweep of the Warhalf child reads `.729`, `.845`, `.938`, `.785` at `700`, `759`, `800`, `850`). Nearest on slot `3` is a pass later and takes no shift: `12` units of it read `battle_noaru_gilium_lv2_strike` `.904` to `.585`.
A walker the `+0x76` lock keeps on the walk clip is the exception: its loop passes back it off the target a ring step at a time (`battle_geremi_ogre_strike` stands `304`, `317`, `330` off on slots `3`, `2`, `1`), so nearest on slot `3` its displayed frame is still the walk's last pass and takes the shift. A yaw sweep of the Ogre child peaks at `190` where the RAM's endpoint gives `168`; the walk back on the shift lands on `189` (`image` `.878` to `.999`, `battle_vozz_twin_tomb_strike` `.957` to `.997`, `battle_map03_dark_ogre_strike` `.988` to `.999`, `battle_tunnelb_gel_frog_strike` `.991` to `.998`).
So does a walker whose RAM pass has just committed its swing while the clip-record ring (`+0x234`) still holds the walk's record on slots `1..=3`: the displayed frame's pass ran the walk (`battle_map03_moldy_worm_strike`, swing clip `5` on the RAM's pass alone, yaw `1429` to `1438`, `image` `.941` to `.999`). An arrival off the walk clip, its record changed by slot `2`, keeps the RAM's endpoint: Gilium's and `battle_korb2_medusa_strike`'s children peak on it.
A monster strike-clip gate also takes the strike cursor `ctx[+0x15]`: a stream whose AI rolled a longer queue plays the captured clip as a later swing (`battle_noaru_gilium_lv2_strike`, retail's first swing `0x08` against the engine's `0x07` then `0x08`). And a state the engine left past retail's age unreached is not re-run on its last tick: it missed another gate, a different swing.

Case 7 arms (`0x801E36E8`) before the pass re-faces the attacker (`sh v0,0x46(s3)` at `0x801E371C`), so retail's endpoint subtracts the previous pass's heading while the capture holds this pass's. Within `8` units the snapped probe's yaw endpoint is taken as retail's (`ground_snap::strike_heading_target`): `battle_map01_gobu_gobu_strike` probes `2944` against retail's `2941` on the captured words.

A magic band shot lags the other way. `0x2B` arms it once, so its table holds that pass's counter where the probe reads the RAM's, which has drifted since: within the same `8` units its yaw endpoint is taken as retail's too (`battle_garmel_songi_hyper_wave_mid_cast`, endpoint `3121`, probe `3124`, three passes in).

Which steps those passes ran on is the close-up accumulator's to say. Each `0x2B` pass adds `8 * step` of its own step, so the passes since the clip commit sum to `ctx[+0x87C]`. Where they sum to it only on the history entries past the newest, the newest names the pass to come, and the displayed frame is walked back on the older two (`frame_step::magic_band_older_steps`). Songi's capture reads `48` over `3, 2, 2, 2`: walked back two step-`2` passes on the shot's own divisor it stands at yaw `3971`, TR z `5066` (`image` `.779` to `.990`), where two step-`3` passes overshot onto the shot's origin.

A capture one pass younger holds no framing of case 7's at all on its screen. The walk's next pass commits the arrival's idle stage at cursor `0`, its walker step still runs on case 6's table, and only then does its SM pass arm case 7. So a capture on the commit's next cursor (clip-record ring `+0x234` slots `0` and `1` alike, slot `2` the walk) has walked one pass on case 7's table, and the frame two passes back predates it.
Case 7's `0x700` unwrap makes that table's increment large, so walking both passes back along it lands hundreds of units away: `battle_map01_gomboo_strike` stood on yaw `896` where the frame shows about `290`.
The walk back takes the case-7 pass and then steps away from case 6's aim on that walk's last pass (`walk_arm_prior_end`: `counter - heading` with the style's half turn, on the heading stored the pass before; the focus on the walker's live pair, ring slot `2`).
It is a reading of the frame on screen, not a capture fault: these states are as faithful as those a pass older.
A walk the `+0x76` lock keeps running makes no such commit, so there the arrival is the walker's nearest ring slot, and it counts only while one pass back along case 7's table still stands within a table step of case 6's aim (`battle_nilboa_warfish_strike` `2` units off, `.628` to `.992`; `battle_korb2_warhalf_strike`, a pass older, about `566` off, and it keeps the [walk-back above](battle-seeding.md)).

## The ground at the phase

The undrift search gets each combatant within some units of its captured
pair, not onto it, and the framings that look at the combatants read what is
left: case 6 the acting seat's live pair, cases 7 and 8 the body pairs, every
case the heading. The capture holds each combatant's live pair and heading
exactly, so once the drive holds the phase, both the headless channel and the
image child stand them there before the camera is aligned
(`legaia_engine_capture::ground_snap`, `LEGAIA_BATTLE_GROUND_SNAP`; the
ground drift the undrift search reads is measured first). That holds for
menu drives as well as action drives: a menu capture's close-up (case 0) is
yawed `0x8F0 - actor[+0x46]`, and the member's heading is the one an earlier
round's turn left, which the replay never runs. Che in
`delilas_che_hammer_gaps_v3` stands at heading `113`, so his ring framing
reads yaw `2175`, against the `2288` of an unturned member.

- **A gauge that sizes a body is seeded with its bars.** Dohati's size class,
  scale and radius follow his Spirit gauge
  ([battle](../../subsystems/battle.md#per-frame-actor-maintenance-fun_8004ce2c)), so
  the bar seed and the re-seat carry the capture's `+0x170` (`:g<gauge>`,
  `RetailBattle::dohati_gauge`) and re-derive them before the action seeds.
  The re-seat lands the gauges at the seed's entry (`BattleActionHost::seed_entry`,
  `World::seed_capture_gauges`), ahead of the framing depth `FUN_801F0348`
  reads off the size byte, not with the bars at the formation recentre that
  follows it: the replay's round raised the gauge to `16`, so
  `battle_dohaty_dohati_strike`'s seed framed on size `26` (TR z `5324`)
  where retail's gauge `8` gave `25` (`5120`; camera `.977` to `1.000`).
- **A reacting monster stands on its body pair.** A body on a reaction clip
  (`2`..`5`, `0x0B`) the replay strikes at another keyframe than retail's
  puts its centroid elsewhere for the same live pair (`rim_elm_gimard_seru_capture_before`'s
  Gimard on its get-up: engine body `(244, 1110)` against retail's
  `(230, 1053)`), so it is moved until its body pair is the captured one. So
  is the acting seat in the strike band `0x1E..=0x20`, whose framing (case
  7) reads body pairs. A party member's reaction is seated on its displayed
  keyframe ([the keyframe each body stands on](battle-history.md#the-keyframe-each-body-stands-on)), which the RAM's body
  pair does not describe, and an actor with no pose has no centroid to move.
- **The framing is the law's on that ground.** The glide in flight was armed
  on the replay's ground. A probe step of a copy of the camera
  (`World::battle_camera_framing_now`) before and after the move says where
  the law arms on each; a component whose glide already heads where the
  pre-move probe does keeps its endpoint, moved by the probe's difference
  (which cancels the probe step's own counter advance), and any other takes
  the post-move probe's. The glide is then aligned onto retail's live pose
  only on the components whose endpoint that framing agrees with
  (`BattleCamera::align_glide_origin_to`), as before, so a framing the law
  gets wrong still reads as one.
- **An aligned frame draws the live pairs.** The body-pair moves serve the
  framing law. Once the image child's alignment has taken retail's live
  pose on every component, the camera no longer reads the engine's bodies,
  so the child stands every combatant back on its captured live pair before
  drawing: retail's draw `FUN_80048A08` poses a body from its live pair, and
  a body moved by the gap between the two poses' centroids draws that far
  off. `battle_vahn_tri_somersault_super` (a counter in the strike band) had
  Vahn `62` units and the reacting monster `76` units off retail's pairs
  (`image` `.843` to `.932`); `rim_elm_gimard_victory` `.840` to `.891`,
  `battle_noa_miracle_art_combo` `.861` to `.892`. A partly aligned camera
  keeps the body-pair ground, which its own framing still reads.
- **Past the end signal** the same holds. The seed stands the bars on the
  capture's closing ground and the replay then runs its one action from there,
  so `battle_results_gimard_retail`'s Vahn walks `875` units past his captured
  `(-33, 126)`. The results framing is `0x800 - actor[+0x46]` on his body pair,
  so the replayed heading and ground were the whole of its camera residual.

## Combatants that had already acted

A capture of a party member's action sits somewhere inside a round, and the
drive replays that round from its prompt. The round's seeder `FUN_801DA780`
gives every living combatant a non-zero initiative key `+0x16C`, and the
action SM's `0x0C` dispatch zeroes the one it takes (`sh zero,0x16c(s3)` at
`0x801E2CDC`), so a living combatant whose key reads `0` has already had its
turn. Replayed with a key, it acts a second time before the capture's seat
does:

- it walks off the ground the seed stood it on, and the framing follows a
  geometry the capture never held;
- it swings at a party the capture holds already hurt by its first swing.
  `player_steal_skeleton_banner`'s lone Vahn stands on `17` of `219` HP behind
  two skeletons whose keys are both spent. Replayed, they kill him on every
  stream but one, and on that one the second skeleton walks `740` units
  before he moves.

So on a pad-driven capture of a **party** seat, every other living combatant
whose key the capture holds spent has its engine key zeroed on the first
battle tick (`RetailBattle::engine_init_keys` over
`RetailBattle::engine_spent_keys`; the `:k` tail of a `LEGAIA_BATTLE_BARS`
entry carries it to the image child, and `apply_bar_seeds` sets `init_key`). The seeder runs at the round start, behind the
opening's passes ([the opening's rand order](../../subsystems/battle-stage-camera.md#the-openings-rand-order)), so the
first battle tick lands ahead of it with no key rolled: `apply_bar_seeds` rolls them there
(`World::seed_battle_initiative`) before zeroing the spent ones, and the round start then finds a key live and rolls
none. Zeroed onto unrolled keys instead, every key read spent, the round start rolled them all, and a member that had
already acted struck first: `battle_garmel_party_gala_flying_knee_mid` reached its gate rounds later on another target
on every stream of the list (`camera` `.71`). The capture's seat keeps the key it rolled and the round is its own. Six
captures move, none down:

| State | `camera` | `image` |
|---|---|---|
| `player_steal_skeleton_banner` | `.836` to `.999` | `.238` to `.673` |
| `rim_elm_gimard_victory` | `.874` to `.985` | `.657` to `.791` |
| `super_queue_replace_*` (three) | `.850` to `.968` | `.550` to `.654` |
| `battle_vahn_tri_somersault_super` | `.848` to `1.0` | `.577` to `.711` |

Two limits are measured rather than argued:

- **A monster's action replays the round's remainder.** The turn pick
  `FUN_801DABA4` only takes the running maximum, so the acting monster held
  the round's highest key when it was picked, and the capture's keys are the
  rest of that round: `0` for each combatant that already dispatched, live
  for each still to act. The seed stands every combatant on its captured key
  (a downed one on `0`) and the actor on one above them all
  (`RetailBattle::engine_init_keys`; `:k<key>` in the child env). Left to the
  engine's own roll, `battle_retona_viguro_lv2_thunder_break_mid_cast`'s
  seat `4`, whose swing the captured HP already holds, struck a second time
  ahead of the caster, and `battle_map01_lippian_kiss_of_death_mid_cast`'s
  other two monsters, whose live keys the engine had rolled above the
  caster's, acted first. Under a monster's **cast** a spent party member is
  the exception: the drive commits it Spirit, which moves no bar, and it
  replays its turn ahead of the caster - sat out, the lone Vahn of the three
  `koru_*_mid_cast` captures left the yaw counter some `1650` units off
  retail's (`camera` `1.0` to `.875` on each). Under a strike it commits
  Attack, so it sits out with the spent monsters. The HUD's HP readout is
  the measured win (Viguro's Gala on `875` where the extra swing left
  `846`, `battle_korb2_aluru_strike`'s on `1287`, not `1129`); the frame
  scores barely move and not one way (`image` `.637` to `.611` on Viguro,
  whose difference is the cast's particle placement, `.946` to `.922` on
  Aluru, whose stream and swing frame changed, `.982` to `.996` on
  `battle_rugi_slippery_poisonous_breath_mid_cast`).
- **A live key keeps its key.** A combatant whose key the capture holds
  live ranks behind the acting seat - the turn pick took the seat over it -
  so retail had not run it yet. `battle_melee_hit_spark`'s Gimard holds `26`
  beside Vahn's spent key, yet on every stream the replay's round runs
  Gimard's swing first, whose knockback moves Vahn `159` units before his
  own turn. Sat out, the round runs in retail's order and lands Vahn within
  `19` units of his pair (`50` otherwise), but the frame frames him on
  another heading (`image` `.720` to `.628`) and
  `nivora_duel_pre_plasma_strike` falls `.921` to `.712`, so live keys stay.
- **A revived victim keeps its key.** A victim seeded at `1` HP for the
  replayed kill reads a spent key as well. Sat out, the two
  `rim_elm_gimard_seru_capture_*` drives frame Vahn's last swing some fifty
  yaw units further off (`camera` `.962` to `.932`, `.953` to `.918`).

A monster's Attack is replayed with the party on Spirit when the capture's
round shows the whole party on Spirit (`+0x1DE == 4` on every seat,
`RetailBattle::party_spirit_round`, the drive's `spare`). A seat that could not
command counts as sat out: a Numb or Stone member reads category `0` (Numb
zeroes `+0x1DE` at `0x801EC09C`), as does a fallen one, so
`battle_deroa_iota_v2_strike`'s Spirit pair beside a Numb Noa is such a round;
read as a swing, it struck Iota A down and its additive defeat fade drew a white
body over the cave's mist. Every monster-strike
capture in the library holds such a round with each monster on its full HP:
the party sat the fight out. A drive whose party swings instead strikes down a
monster the capture holds standing - `battle_tunnelb_warman_strike`'s Warman A
and `battle_retona_king_frog_strike`'s second monster sank through the floor in
the replay's fade while retail's idle behind the fight. The replay's rounds
still hand the monsters theirs, and those can land an ailment the capture's
fight never took: `battle_korb2_medusa_strike`'s replayed Medusa petrified
Vahn in an earlier round, so the frame drew him an opaque grey Stone body
where retail's status word reads `0` and its near-camera ghost is a faint
trace. So when the capture's seat seeds its action, the re-seat also strips
every ailment the captured word does not carry
(`BattleState::capture_reseat_bars`) from both halves of the engine's word -
the tracker and the raw bits a cast module wrote, since the HUD gauge and status
element read the whole word (`battle_korb2_ghost_knight_strike`'s replayed Curse
tinted Vahn's readout where retail's reads `0`) - and takes back the HP and MP the
replay's rounds dealt off a combatant standing on both sides, whose bar the HUD
draws (`battle_tower_guardian_strike`'s Vahn read `258` where retail's reads
`498`). Medusa's frame reads `.885` to `.978` with both. The camera's own
history the Spirit rounds leave apart is the focus of a strike framing whose
endpoint moves with a walker: tested against the RAM's endpoint, the child's
framing on the displayed ground missed it by the walker's half step and kept
its own glide's focus (`battle_retona_king_frog_strike`, focus z `541` against
retail's displayed `512`, `image` `.928`). Tested against the displayed pass's
own endpoint ([the walker's camera](#a-recentre-the-capture-already-holds)), it reads `.984`.

## The Mystic Shield a capture already holds

Cort raises his Mystic Shield on an earlier turn (PROT 0940's arm 4), and the
sphere it seats stays on him for the rest of the fight
([cast-module](../../subsystems/cast-module.md#the-mystic-shield-effect)). A
capture whose shield word `_DAT_8007BD84` is non-null holds it; the replayed
fight casts no shield before the captured phase. `RetailBattle::mystic_shield`
reads the word and the seed raises the shield on the first battle tick, beside
the bars - the headless seed directly, the image child through
`LEGAIA_BATTLE_MYSTIC_SHIELD=1`. `cort_guilty_cross_mid_cast` and
`cort_mystic_circle_mid_cast` are the two.

The sphere's texture is a page its second part, the render-mode-4 scroller
`0x80078720`, rolls one row at a time, so where the page stands is time since
the shield went up - the earlier turn the replay never runs. Raised on the
first battle tick, the engine's page stood a pure rotation of `212` rows off
retail's on `cort_guilty_cross_mid_cast`, with the CLUT at `(0, 485)`
byte-identical, and the sphere's bands fell where retail's had none. The
image child therefore takes every live battle scroller's rect as the
displayed frame held it, through the same `LEGAIA_SEAT_VRAM_RECTS` file the
field child uses ([the seeding model](seeding.md)), written after the
battle VRAM pass's own rotations (`World::apply_battle_vram_moves`). The two
shield frames read `.772` and `.986` seated so, `.387` and `.630` without;
`gimard_burning_attack`'s fire tunnel, a scroller of PROT 0903's, reads `.786` on the same seed, `.569` without.
