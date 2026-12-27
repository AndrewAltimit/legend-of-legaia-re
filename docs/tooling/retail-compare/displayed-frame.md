# The displayed frame of a battle drive

Part of the [retail comparison corpus](../retail-compare.md): how the image child finds the pose, camera and frame step that retail's screen showed, which are two game frames older than the RAM.

A save state's RAM and its screen do not belong to the same game frame. A
battle drive stops on the first engine tick that holds the RAM's phase, and the
frame on retail's screen is two game frames older
([replayed casts](battle-casts.md#replayed-casts)). The difference is called
the display lag. It is `2 * step` vsyncs, with the step rebuilt from the
frame-duration history (`display_lag_vsyncs`). The corpus takes the lag back
separately for two things:

| What | How | Function |
|---|---|---|
| The frame (bodies, effects, HUD) | The child is run again and captured `lag` ticks earlier | `RetailBattle::display_retake` |
| The camera | The pose is computed by walking the camera's tween back two passes | `RetailBattle::displayed_camera` |

Terms used on this page:

- A *pass* is one game frame. It lasts `step` vsyncs.
- The *tween table* is the camera's current move: for each component (pitch, yaw, eye, focus) a target, called its *endpoint*, and an increment per vsync.
- A framing is *re-armed* when the table is rebuilt from the current pose. Many battle states do this every pass.
- The *walk-back* is the computation of an earlier pose from the RAM's pose and the tables.
- A *root* is one of several earlier poses that would all have led to the pose in the RAM.
- The *image child* is the engine process that draws the still; the *parent* is the corpus run that starts it.

The walk-back uses the best evidence the state holds, in this order: the
[walker tasks](#the-walker-tasks-name-the-root) left in the actor pool, the
[older ordering table's floor](displayed-frame-floor.md), and the
[tween table's own arithmetic](#the-camera).

## The frame

The parent gives the child the lag (`LEGAIA_CAPTURE_DISPLAY_LAG`). The child
records the first tick of its current run in the drive's state. When the gate
holds and that run already held `lag` ticks back, the child names the earlier
tick beside its frame (`<shot>.retake`), and the parent runs it again with
`LEGAIA_DIAG_CAPTURE_TICK` set to that tick. The child is tick-locked, so the second run
produces the same frames.

These gates take the retake:

- a party seat's clip-age gate, and every capture-band hold;
- a monster's magic-band clip age, where the gate shows another shot ([shots armed after the displayed frame](displayed-frame-shots.md#a-shot-armed-after-the-displayed-frame));
- a load-window capture (`SpanGate::Loading`, [the victory camera](../../subsystems/battle-round-loop.md#the-victory-camera));
- a results frame opened inside the lag (`SpanGate::Results` with its hold `gp+0xA54` under the lag, `RetailBattle::results_opened_inside_lag`). [Results frames](#results-frames) need more than the retake.

These gates keep the RAM's frame:

| Gate | Reason |
|---|---|
| under `lag` ticks into its state | The displayed frame belongs to the state before, which the drive reaches on its own clock. Taken back across the entry, the `super_queue_*` captures read `0.327` against `0.654` at the gate |
| a monster's clip age, the same shot | Tail Fire's hit rays run on the engine's own clock ([the frames around a gated capture](image.md#the-frames-either-side-of-a-gated-capture)). Retaken, both `battle_gimard_tail_fire_*` frames read lower, and the monster strikes split both ways (`battle_jouind_gilium_lv3_strike` `.953` retaken against `.850`, `battle_vozz_gizam_strike` `.921` against `.964`) |
| `Landed` | Retail waited on the CD with its glide long finished. The engine's gate is the tick its own glide finishes, so the frames before it are mid-glide (`evil_medallion_rage_battle` `0.395` retaken against `0.913`) |
| `DoneHold` | The Done band's captures depend on where the replay left the bodies (`noa_levelup_fight_pre` reads lower retaken) |

**Retakes on a state's first pass.** These are taken. The frame driver flips
the state byte ahead of the node ticks in the same pass, so that pass draws the
state's own clip, at keyframe 0 where the pass committed it
([battle-actor-rendering](../../subsystems/battle-actor-rendering.md#the-commits-clip-tag-ladder)).
The replay has to draw keyframe 0 on an idle commit for this to score. With the
walk's advanced pose drawn instead, a party seat's first strike-loop pass
(`battle_garmel_party_noa_lizard_tail_open`) read `.615` retaken against `.940`
at the gate; with keyframe 0 it scores `1.000`, and
`battle_jou_party_noa_dragon_fangs_super_open` scores `.999`.

**Tick counts.** The retake is counted in the child's ticks. The child runs in
step with the seed ([the image child](battle-seeding.md#the-image-child-plays-the-same-fight)),
so those are the seed's ticks too: the gate tick is the one the seed sampled,
and the retake is `lag` ticks before it. As an example,
`battle_melee_hit_spark` (frame step `3`, lag `6`) gates on child tick `536`,
the seed's last, and retakes at `530`. A sweep of the capture tick over
`526..536` draws one frame per three-tick pass, and the pass at `530..532`
scores best (`0.893`, against `0.812` a pass earlier and `0.768` a pass later).
If the child presses a button one tick late, its world leaves the seed's within
thirty ticks and the gate, two ticks later, catches a different fight; that
frame read `0.908`.

### Results frames

In the results case the RAM has opened the report or loss window and dismissed the HUD,
while the screen still shows the frame before, with the party HUD and the target plaque. The retake
therefore crosses the entry into the results. On
`battle_jou_party_wipe_results_retail` (hold `3`, lag `6`) the retake alone is
worth `.117` of `image`. Three more rules apply to these frames:

- The gate tests the sequencer's phase. Past the end signal the drive's test for
  being in its state (`BattleDrive::in_action_state`) asks for the gate's
  sequencer phase (`SpanGate::phase_kind_held`) and not for the target the seat's
  last action left. The retake then counts back across the results entry and the
  camera takes the displayed pose there. The win also writes its pose seat into
  the acting slot, as retail's victory arm does (`ctx[+0x13]`, a seeded seat
  included). Without this rule `battle_jou_gala_finisher_results_retail` keeps
  the gate's own frame, with the report window half raised.
- The hold includes the results pass. Retail's results frame zeroes `gp+0xA54`
  and adds its own pass's step (`0x8004F738..0x8004F76C`), where the engine opens
  at `0` and counts one vsync per tick. The gate therefore meets retail's hold
  `h` at the engine's `h - step` (`RetailBattle::engine_span_gate`).
- The walk-back stops at the results table's origin
  (`camera_align::results_passes_back`), because the framing before the results
  did not move. For a win, the RAM still has the load window's stand-off; a
  wipe is one pass along the results table. Each rule is read off one capture.
  Behind that origin the walker tasks give the wipe's frame
  ([arm replaced within its pass](#an-arm-halted-inside-its-pass)).

With the label removed by the Done band's list wipe
([settled](../../reference/re-settled-threads/battle.md)), the wipe and the Gala
finisher read `1.000`.

## The camera

Every action drive except a `DoneHold` takes the displayed pose, also where its
frame stays at the RAM's instant. So does every command-menu drive, because its
close-up is usually still easing in.

The correction is largest at the start of an ease, where the camera moves
fastest. On `nivora_duel_mid_blazing_slash` the case-6 yaw still has `589` to
go. Two passes back the camera is some `250` units further round. The far ice crystals
move across the screen while the two duellists stay still, and the frame scored `0.611`
with the crystals `70` to `90` px off.

### Walking an ease back

The walker `FUN_8002149C` steps each component by `increment * frame_step` a
pass, and the re-arm sets `ceil((gap + frame_step * increment) / 0xC)`
([battle-stage-camera](../../subsystems/battle-stage-camera/camera-framing.md#the-tween-is-an-ease-out)).
The pass before therefore stood one step back, and each earlier one
`gap / (0xC - frame_step)` further again. `displayed_cam_live` computes this,
reading the divisor off the table's largest increment. The child aligns its
glide to that pose instead of the RAM's.

The divisor is limited to those whose `ceil(before / d)` gives the increment the
table holds, since a rounded quotient can name one that the walker could not
have used. `battle_map03_speed_wolf_terror_scream_mid_cast`'s yaw stood `217`
off on increment `19` at step `3`. Only `0xC` stores `19` there; the rounded
`11` walked the oldest pass back `3 * 28` where retail's frame stands `3 * 25`
back.

The arithmetic can still miss by a few units when the endpoint itself moves.
`battle_map02_wolf_terror_scream_mid_cast`, the same move, reads best `6` yaw
units further round, as if the pass before chased an endpoint `10` to `22` units
further than the counter's drift puts it. The walker tasks give its pose
exactly (yaw `3464`, the eye and focus a pass further back too: `1.000`).

Command menus on the displayed pose: `cort_evolved_battle_first_menu`,
`koru_strip_forced` `.998`, `evil_medallion_rage_battle` `1.000`, and the four
`overworld_battle_bg_angle_*` frames `.999` to `1.000`. No menu capture reads
lower for it.

### Yaw orbit on the round prompt and the wait arm

Some states turn the yaw with a counter and not with the tween. The child takes
those turns back pass by pass, each on its own step (`display_pass_steps`).

| State | What turns the yaw | Walk-back |
|---|---|---|
| Round prompt | The battle tick takes `yaw -= step * 2` a pass (`0x801D07B8..0x801D07CC`) | Two passes: eight units at the default step, twelve on the PCSX-Redux boss prompts, which run at step `3` |
| Wait arm (flow `0xFF`, action `0x0A`) behind an earlier turn of the round | The arm drifts the yaw forward by the counter's `4 * step / 3` a pass | That much short of the RAM's (`RetailBattle::display_wait_yaw_back`) |
| Wait arm on the round's first turn | Every pass orbits `-2 * step`, and the pass that began the round orbits twice | As for the prompt, plus the second orbit where that pass is inside the lag |

The wait arm's yaw store forks on the round's turns-begun counter `0x801F69D0`
(`0x801E2B9C`,
[battle-stage-camera](../../subsystems/battle-stage-camera/camera-framing.md#how-a-frames-camera-is-chosen)).

The opening pass of a round orbits twice because two routines run in it. It
opens in the commit confirm (`ctx[+6] = 0x6E`), so the battle tick
`FUN_801D0748` orbits it (`0x801D0784..0x801D07CC`, on the flow byte read before
the menu SM commits). The commit then stores flow `0xFF`, so the frame driver
runs the action SM in the same frame (`0x80047048`). Its prologue orbits state
`0x00` again (`0x801E2A3C..0x801E2A6C`) before the arm zeroes the yaw counter
and stores `0x0A`.

The counter dates that pass. Every later `0x0A` pass adds the prologue's drift,
so a counter of zero means that the RAM's own pass began the round.
`rikuroa_caruban_pre_fire_breath` (counter `0`, step `2`) stood twelve units
round of the RAM's yaw on screen, not eight. Under the `Far` option the prologue
skips its drift and its orbit. The engine's camera does not double the opening
pass: its action SM enters `0x00` for every actor's arm and not once a round, so
the edge it sees is not the round's.

These rules do not apply while the last action's framing still moves the yaw.
A tween table whose yaw record has an increment and a gap is `FUN_8002149C`'s to
move, so the displayed yaw is where the table walks back to
(`RetailBattle::open_yaw_walk`). The arm's own turn stood one or two units off
it, which `image` does not see: `teien_berserker_pre_spore_gas` goes from `.804`
of its pixels identical to `.997`.

Stills that read `1.000` under these rules: `noaru_songi_pre_genocidal_cannon`
and `noaru_slippery_v2_pre_poisonous_breath` (an earlier turn),
`rikuroa_caruban_pre_fire_breath`, `nilboa_koru_pre_dead_end_crisis` and
`taiku_topaz_pre_hyper_heal` (the first turn).

<a id="a-component-that-landed-on-the-rams-pass"></a>

## Components on their endpoint

The magic band's framings (`0x29..0x2E`, `FUN_801DC0A0` case `0xA` and its group
shot) re-arm the table every pass, so a component already on its endpoint gets
increment `0`. If a component has a zero gap but its increment is still set, it reached its
endpoint on the RAM's own pass and was short of it on the displayed frame. Its gap before
that pass lay in
`(inc - 1) * d + 1 ..= min(step * inc, inc * d)`. The walk-back takes the middle
of that range, then the re-arm's share as usual (`landed_first_pass`).

Over the retail films' magic and strike bands no set increment on a zero gap had
landed earlier than that pass, and the middle lands within a unit or two of the
recording. On `battle_balden_devil_pump_multi_cutter_mid_cast` the pitch reads
`64` on increment `1`; its recording stood at `59` two passes back. The walk lands on
the same value, and the frame scores `.996`
(`battle_noaru_barra_v2_multi_cutter_mid_cast` `1.000`; no battle state falls).

The rule covers only the magic band, and only a table that some other component
still moves. A turning shot lands its yaw inside every pass with the rest idle,
and the module states keep a once-built table's increments after landing. The
strike band is excluded because it read mixed (`battle_cave01_theeder_strike`
up, `battle_noa_miracle_art_combo` and `battle_melee_hit_spark` down).

<a id="the-oldest-passs-two-roots"></a>

## Roots of the oldest pass

The walk-back can have more than one exact answer. Undoing a re-armed pass
undoes `inc = ceil(g / d)` with `step * inc` taken out of the gap, and the gap
`w` that the pass left admits every `inc` in
`ceil(w / (d - step)) ..= floor((w + d - 1) / (d - step))`. On the oldest pass of
a two-pass walk that range often holds two values. Nothing the table holds
separates them: the older ordering table fits the pose one pass back, the tween
table has only the RAM's pass, and no floor packet of the displayed frame
survives in either primitive pool. The actor pool does
([next section](#the-walker-tasks-name-the-root)), so the choice described here
applies only where its tasks do not chain.

The image child replays the cast forward anyway, so it chooses. The parent gives
it the upper root and the RAM's pose (`LEGAIA_BATTLE_CAM_ALIGN_ALT`,
`displayed_cam_live_alt`). The child takes its own pose of two passes before the
gate and carries it by the gap between the RAM's pose and its own at the gate.
For the pitch and the yaw it uses the root that this lands on, provided the gate
gap is within `8` units and the carried pose is within `4` of a root and a unit
nearer the upper (`pick_displayed_roots`). The eye and the focus keep the lower
root: their roots differ by a unit or two, and chosen this way they read lower on
two stills and higher on none.

| Still | Roots | Result |
|---|---|---|
| `battle_rugi_caruban_2_fire_breath_mid_cast` | yaw `3562` (the walk's lower root) or `3565`, pitch `22` or `19` | Both Caruban stills rise (yaw `3565`). Of the nineteen magic-band stills with a second root, no other moves |
| `battle_jou_orb_v3_grand_beam_mid_cast` | yaw `47` / `44` | The replay carries
the yaw to `68`, so it keeps the lower |

No guard on the replay's landing separates the eye's and the focus's roots. Over
the twenty-one magic-band stills that carry a second root they differ by two or
three units, which is inside what a replay lands on. Where the gate gap is zero
the carried pose names the upper root twice
(`battle_jou_orb_v3_grand_beam_mid_cast`'s TR z and
`battle_rikuroa_caruban_fire_breath_mid_cast`'s TR y), and both read `.001`
lower on it. The one still that reads higher on its upper eye and focus roots,
`battle_nilboa_aluru_v2_aluru_cannon_mid_cast`, is one whose replay matches the lower focus
x. Taking every upper root instead costs the two Caruban stills
`.02` each.

<a id="the-walker-tasks-name-the-root"></a>

## Walker tasks

The actor pool keeps the camera passes that the tween table has overwritten, and
usually gives the displayed pose exactly.

### What a task keeps

Every arm spawns a fresh walker task and halts the last one. The builder
`FUN_801D829C` hands its table to `FUN_80021248` (`jal` at `0x801D84A8`), which:

- sets the halt bit on the task that `gp+0x750` names (`0x80021278..0x8002128C`);
- spawns a new one from the template at `0x8007071C`, and copies the table's twenty
  halfwords to its `+0x80` and the table pointer to `+0x4C`;
- stores the remaining arc of the three angles, `|end - live|` the short way, at `+0x24`;
- signs every increment by its direction (`0x80021318..0x8002144C`).

The walker `FUN_8002149C` takes `|inc * step|` off an angle's arc each pass and
lands the angle once the arc goes negative (`0x800214C0..0x80021534`). The
actor-list walk `FUN_8002519C` marks a halted node `0x0200_0000` and tears it
down the next pass. The allocator `FUN_80020454` touches only the link words, so
a dead task's table and arcs stay in its slot (pool base `0x8007C5AC`, stride
`0xD8`) until the slot is handed out again.

### Chaining the tasks

A task's angle stood at `end - sign * arc` when it last ran, and `step * |inc|`
further back before that pass. The chain starts at the live task, which is the
unmarked one holding the RAM's table. The pass before ran the dead task whose
angles stand where the live one set out from, at the step that makes them meet,
and its increments step the eye and the focus back one more pass
(`walker_tasks::displayed_raw_pose`).

An angle that a pass landed only bounds the task before it, to within one step of
the endpoint. Where that leaves several steps, the frame history's is taken, and
of several tasks the one armed on the same divisor. The oldest pass's task may
have lost its predecessor to a reused slot. Its angles then come off its own arc
on the history's step, whether or not that pass re-armed it, which covers the
Done arm's held pass (case 7's stale increments).

Where the chain holds, it replaces the roots, the endpoint shifts and drifts and
the image child's root choice. `LEGAIA_DIAG_S12_NO_WALKER_TASKS` turns it off.

### Words an earlier pass landed

An eye or focus word that a pass landed on its endpoint gives the chain nothing
to walk it back by. The word is then *open*: the tasks bound it to a few values.
Each task was armed on the builder's `ceil(|gap| / d)` over the halfwords
(`lh` / `subu` / `divu`, `0x801D8438..0x801D8474`) and walked
`increment * vsyncs` on, onto its endpoint once it passed it (`FUN_8002149C`,
`0x8002156C..0x80021664`). The rules below are tried in order.

| Rule | Applies when | Value |
|---|---|---|
| Pin (`walker_tasks::pinned_word`) | One value is left from which every chained task, so armed and so walked, leaves the RAM's word, and from which the oldest task could have set out | That value |
| Displayed source (`walker_tasks::fill_from_displayed_source`) | The scenario's `displayed_source` names a state of the same run on the displayed pass, and its angles and every word the chain gives agree | The word in that state |
| Endpoint (`walker_tasks::stand_open_words_on_endpoint`) | No arm's divisor is known, and the bounds admit the endpoint of the task that walked the displayed pass. All the open words or none | That endpoint |
| Middle (`walker_tasks::stand_open_words_mid_range`) | The live task landed the word on its own pass inside the lag, armed off its endpoint, and the chain's arms bound a divisor. All of those or none, independently of the words an older task landed | The middle of the admitted run. An even run has two middles, and the one further from the endpoint is used |
| None | Otherwise | The walk-back's value |

**Pin.** The arcs alone leave the divisor a range (Scythe Wind's arm 3 chain:
`10..=15`), over which nothing pins. The pins therefore read only the arm's own
divisor, which is the builder's `0xC` where the shot is a capture module's
re-armed every pass. The words pin all together or not at all, because a pose
with some words on the displayed pass and the rest on the RAM's endpoints belongs
to neither pass. `battle_jou_nova_v3_scythe_wind_mid_cast`'s TR z (tasks `-1`,
`-8`, `-17` toward `2816`, `2764`, `2713`) pins at `2849`, but its focus words
(`-1`, `-1`, `0`) stay open, `1..=4` off their endpoints. TR z pinned beside the
focus left on its endpoint scores `.650` against the endpoints' `.732`, so without
a displayed source that still keeps every word on its endpoint.

**Displayed source.** A recording of the Scythe Wind cast from its pre-cast
state, which reaches the state's walker tasks and `rand()` seed word on the same
pass, holds the displayed focus `4` off on each axis (`(-346, 421)` stored). One
of `battle_jou_orb_v3_grand_beam_mid_cast` has its open focus z, which the arms
bound to `-818..=-816`, at `-818`. Both are the far end of the range. A forward
walk from the oldest task left in the pool reaches each value of the range alike,
so the RAM alone does not pin either. With these sources
`battle_jou_orb_v3_grand_beam_mid_cast` scores `.9997` and
`battle_jou_nova_v3_scythe_wind_mid_cast` `.9995` (`exact`), and no other battle
still moves.

**Endpoint.** A word whose increment is a small gap's share lands inside the pass
that the task walks. `chitei2_kemaro_v2_pre_lava_breath`'s focus x, walked `-1`
toward `-296`, `-297` and `-299` by case 8's tasks, is admitted on `-296..=-293`
and stands on `-296`. Over the battle stills the rule names eleven frames and
moves no other:

- `battle_kor_gaza_166_strike`, `battle_jou_puera_v3_strike`, `battle_melee_hit_spark`, `balden_orb_v2_pre_jewel_beam`, `deene_ironman_pre_jagged_earth` and `rim_elm_gimard_seru_capture_after` read `1.000`;
- `battle_jou_vera_v3_strike`, `taiku_thermo_pre_void_accessories`, `battle_jou_gala_finisher_hold_retail` and `battle_garmel_songi_hyper_wave_mid_cast` rise by `.05` to `.08` each.

Grade `capture`: the RAM bounds the word, and the stills choose the endpoint.
`LEGAIA_DIAG_S4_NO_OPEN_WORD_ENDPOINT` turns the rule off.

**Middle.** A word that the live task landed walked `step * |increment|` a pass
until its last pass, which the endpoint cut short. The RAM keeps only the
endpoint, so the chain admits one value, a unit apart, for each place the landing
pass could have set out from. The middle is an estimate and not a law: the two
`displayed_source` states have the far end of their ranges. Grade `capture`.
`LEGAIA_DIAG_S4_NO_MID_RANGE` turns it off.

| Still | Word | Reads |
|---|---|---|
| `battle_deroa_jette_shadow_break_mid_cast` | focus x, walked `+1` a vsync at step 3 toward `-665`, admitted on `-671..=-669`, stands on `-670` | `exact` `1.0000` |
| `battle_map03_speed_wolf_terror_scream_mid_cast` | focus z (`53..=55`) stands on `54` | |
| nineteen stills in all, among them `battle_jouind_gilium_lv3_thunder_storm_mid_cast`, `battle_map02_high_gomboo_steal_mid_cast`, `cort_evil_seru_magic_mid_cast`, `battle_deene_lapis_strike` | odd runs | all up; the four named `1.000` |
| `battle_bubu2_wailing_bird_power_up_mid_cast` | even run | `.9999` |
| `nivora_duel_mid_blazing_slash`, `battle_garmel_zenoir_fire_claw_mid_cast` | even run | `.9998` |
| `player_steal_skeleton_pre` | even run | `.9997` |
| the two flute summons | even run | `.9998` and `.9999` |
| `battle_jou_mad_golem_forced_earthcrush_mid_cast` | even run; the [floor pin](displayed-frame-floor.md) seats its TR y a unit off | `.9579` |

A second run of the Shadow Break fight, resumed from `battle_deroa_jette_strike`
([capture coverage](../capture-coverage.md#filling-the-worklist)), confirms the
first row. It reaches Shadow Break on the same `rand()` seed word with its yaw
one unit off, and its own still scores `.7619` on the chain and `1.0000` with its
displayed-pass state as `displayed_source`, which holds `-670` in RAM. The still
also fits a yaw of 15 at `.8541`, but that yaw only compensates for the wrong
focus.

A word that an older task landed keeps its value, whether the live task then held
it (increment `0`) or walked it on, because the middle reads lower there as often
as higher:

| Still | Word | Scores |
|---|---|---|
| `battle_stone_zenoir_v2_strike` | TR z | `.9904` on the endpoint, `.9721` on the middle |
| `battle_balden_devil_pump_multi_cutter_mid_cast` | | the other way |
| `battle_doman_killer_wolf_terror_scream_mid_cast` | TR z, landed on `4838` by the task before the live one | `.9930` on the walk-back's `4838`, `.9902` on the middle `4836`, `.9991` on `4837` |

A word that an intervening pass landed is read off the older table's floor
([words that reached their endpoint inside the lag](displayed-frame-floor.md#a-word-landed-inside-the-lag)).

### Agreement with sweeps and films

The chain lands on every value that a sweep or a film fixed:

| Still | Chain | Other evidence |
|---|---|---|
| `battle_kor_shade_strike` | yaw `2548` | a sweep gives `2547..2549`; the walk-back read `2539` |
| `battle_vozz_mushrin_strike` | `700` | |
| `battle_dohaty_dohati_strike` | `2620` | |
| `battle_noaru_slippery_v2_strike` | `708` | |
| `battle_geremi_ogre_strike` | `189` | |
| `battle_cave01_theeder_strike` | focus z `-520` | |
| `koru_pre_*` | pitch `4058`, yaw `3598`, TR `(-113, 1280, 5995)`, focus z `-402` | the filmed held pass, to the unit; the walk-back's lower root missed pitch and depth by three |
| `battle_rugi_caruban_2_fire_breath_mid_cast` | the walk's own roots (yaw `3562`, pitch `22`), not the replay's choice | scores `1.000` |

Over the battle states the chain gives a pose on most re-armed framings and moves
the image on about a hundred, for a net change of about `+.4`. The frame's mean
error falls on nearly every moved still. These read `1.000`:
`battle_bubu2_spoon_white_shield_mid_cast` (TR z `410` nearer the endpoint than
the capture band's walk-back), `battle_kor_shade_strike`,
`battle_map02_wolf_terror_scream_mid_cast`, `koru_pre_*` and
`battle_vozz_mushrin_strike`. Grade `disassembly` for the tasks and the walker,
`capture` for the sweeps and the film.

<a id="a-results-table-the-walker-has-not-stepped"></a>

## Results table before its first step

A win's results frame arms its
table at the tail of its own pass (`0x8004FC80..0x8004FC90`), and a state saved
inside that pass, before the walker ran, holds the live task's whole gap as its
arc: the live words are where the pass before left them, so the walk-back along
the results table stops at none (`results_passes_back`) and the display stands
one walk further back, on the task the results arm halted. That task is the
dead one whose angles sit on the RAM's and whose moving words sit on its
endpoints; its predecessor is the one task whose angles stand inside its walk,
and a word the predecessor held at increment `0` stood on its endpoint
(`walker_tasks::displayed_raw_pose_unwalked`). On
`battle_jou_gala_finisher_results_retail` the load window's case-8 stand-off
tasks land the yaw on `3100` and then `3101` (the counter's drift moves the
stand-off's endpoint), the focus on `(681, -117)` and then `(679, -119)`, and
the results table's arc is its whole `369`: the frame is at yaw `3100` with that focus,
which is worth `.313` of `image`. Grade `disassembly` for the tasks,
`capture` for the still.

<a id="an-older-pass-on-a-longer-step-than-the-history-keeps"></a>

## Older pass with a longer step

A pass reads its step off the largest of the sixteen durations the history held
when it ran, and the newest pass has since overwritten one of them. So the
history gives the newest pass's step outright and only bounds the one before it
from below (`frame_step::recent_pass_steps`). The walker tasks keep the walk
itself: where the task of the oldest displayed pass walked more vsyncs than the
history gives that pass, and the excess is less than a pass, the pass ran on the
longer step and the frame stands where the task set out
(`walker_tasks::displayed_raw_pose_on`). Read the other way, as a pass and part
of the one before, the frame lands inside a walk, where no frame is drawn.

`nivora_duel_pre_plasma_strike` holds sixteen durations of step `2`. Its live
task walked two vsyncs from yaw `2324`, and the task before it three, by `2`
from `2318`. The frame is at `2318`: a sweep of the displayed yaw scores
`.625` / `.9994` / `.860` / `.672` / `.536` at `2316` / `2318` / `2319` /
`2320` / `2321`. Grade `disassembly` for the tasks and the step's source,
`capture` for the sweep.

<a id="a-word-past-its-tasks-endpoint"></a>

## Words beyond their endpoint

The walker steps an eye or focus word by its increment and stores the endpoint
over it once the word stands beyond the endpoint in the increment's direction
(`0x80021598..0x800215C8`, `0x8002162C..0x8002165C`). So a word the chain finds
past a task's endpoint the way that task walks was not left there by its walk, because the
walker would have landed it. Another routine wrote the word on those
passes, and the chain leaves it where it is instead of stepping it back along
the task's increment (`walker_tasks::displayed_raw_pose_on`).

The three `super_queue_replace_*` stills have one frame. The seed's table walked
one step-`2` pass from focus `(13, 393)`; the task before it, the commit's
framing, walks focus x `-1` a vsync toward `49` and holds z on `445`. Both words
are off that framing, x on the far side of its endpoint, so the focus was
written behind the walker ahead of the seed (which routine writes it is open).
Stepped back along the `-1`, the seat
stood x on `15`; the frame is at `13`, and all three read `.9995` (a sweep
of the seated focus x scores `.9995` / `.885` / `.830` at `13` / `14` / `15`).
Grade `disassembly` for the walker's landing rule, `capture` for the still.

<a id="a-shot-that-turns-nothing"></a>

## Shots without rotation

The chain links a task to its predecessor by the angles' arcs. A framing whose
angles do not move leaves every arc at zero, and each dead task of the framing
stands on the same angles. The eye and focus endpoints then say which came
first: a shot re-armed every pass on a moving target steps its endpoints a
little each pass, so the task armed just before is the one whose endpoints stand
nearest (`walker_tasks::displayed_raw_pose_on`).

`battle_jou_noa_finisher_hold_retail` is the win-pose script's close-up, 130
vsyncs into the results hold: three tasks on pitch `4064` and yaw `2345` with TR
endpoints `(1273, 1649)`, `(1276, 1644)` and `(1279, 1640)`. The live task
walked TR y `+1` a vsync and the one before it did too, so the frame two
step-`3` passes back stands on TR y `1266`, where the ease law's widening share
put `1263`. The still scores `.9470`, against `.8826`. Grade `disassembly` for
the tasks, `capture` for the still.

`minigame_muscle_dome_retail_skeleton_hyper_arts` is the same shape on cuts:
the art's close-up takes TR z a whole gap a pass (`2150`, `2048`, `1945`, each
increment its gap), and the chain puts the frame on the oldest cut's endpoint
`2150` where the seat had added two of the table's steps to the RAM's depth
(`2151`). It scores `.9969`. The chain's arms bound no divisor on such a
framing, so a word its live task landed is not stood mid-run there.

### Direction of a landed component

The tween table keeps each increment's size, and
the spawn signs the task's copy by the way the component walks
(`0x80021318..0x8002144C`). A component the RAM finds on its endpoint with its
increment still set landed on that pass, and the ease law walks it back out the
side the live task's signed increment names
(`walker_tasks::live_task_increments`); the table alone reads every such walk
as upward. `battle_balden_devil_pump_multi_cutter_mid_cast`'s focus x walked
`-1` a vsync onto `-683` from above: the frame is at `-675`, the middle of
the three values its tasks admit, where the upward reading put `-688`.

<a id="an-arm-halted-inside-its-pass"></a>

## Arm replaced within its pass

A wipe's last action pass arms case 6 on the drifted yaw counter as every
action pass does, and the sequencer's results frame arms the results table
behind it in the same pass (`0x8004FC80..0x8004FC90`). The action's task is
halted before the walker runs it, so the pool holds two dead tasks standing on
the same angles: the one the pass before walked there, and this one, armed from
it with its whole gap still in its arc. The arcs alone do not tell them apart.
The task that walked set out from where a third task stood, and the halted one
has no such predecessor at the arc it holds, and the chain picks between them on that
(`walker_tasks::displayed_raw_pose_on`); a wipe's results capture runs the chain
across the whole display lag for it.

`battle_jou_party_wipe_results_retail` has the results table `(35, 484)` at
yaw `792`, one pass from `897`, and dead tasks to `910` (by `2`, arc `13`),
`906` (by `1`, arc `9`) and `902` (by `1`, arc `8`): the counter's `4` a pass at
step `3`. The `906` task walked `894` to `897`, from where the `902` task left
the yaw, and the `910` task never ran. The frame is at yaw `894` over TR z
`4923` and scores `.9991`, against `.619` on the arming pass's origin `897`.
Grade `disassembly` for the tasks, `capture` for the still.

<a id="a-wipes-hold-turns-with-the-sequencers-counter"></a>

## Yaw counter during a wipe

From the end signal on, the sequencer steps the yaw counter `ctx[+0x6DA]`
itself, `max(1, step >> 1)` a pass (`0x8004E728..0x8004E758`), and the results
frame's tail re-arms case 6 on its pose seat every pass
(`0x8004FC80..0x8004FC90`). A wipe's pose seat is the killing monster, which
takes the in-fight arm, yaw `counter - heading`. So once the results table's own
sweep has landed, each pass arms a table one counter step wide, the walker
closes it inside the pass, and the RAM reads a live yaw on its endpoint with the
increment still set. Such a table has no gap to walk back, but the frame a
pass older stood one counter step short of it
(`camera_align::results_counter_yaw_drift`).

`battle_jou_party_wipe_hold_retail` has yaw `544` on the table `(1, 544)`
under counter `2044` at step `2`, and its frame is at `542`: a sweep of the yaw scores
`.676` / `.788` / `.922` / `.9999` / `.774` at `539` to `543`,
against `.683` on the RAM's `544`. Grade `disassembly` for the counter step and
the re-arm, `capture` for the sweep.

<a id="each-pass-on-its-own-step"></a>

## Frame step of each pass

The two passes the walk-back undoes need not
share a step. The frame driver stores a duration of `0x2D0` hsyncs or more in
the history as the `0x2BC` clamp but takes the step off the raw duration
(`0x800170A8`, `0x800170F8..0x80017104`), so a pass whose own entry reads the
clamp stepped `4` while the history's largest entry names `3` (`pass_steps`;
the history's write cursor is `gp+0x440`). The floor confirms it: the battle
grid's `POLY_GT4` corners sit on a fixed `0x100`-unit lattice, so a pose is
scored by how far each drawn corner lies from the lattice projected under it
(`camera_pool::older_table_step`). The table being built fits the RAM's pose
to under a pixel, and on `delilas_gi_spirit_artifact`, `gimard_burning_attack`
and `nivora_duel_pre_megaton_press` the older table fits the one-pass
walk-back at step `4` and not at `3`. Where the history's per-pass steps
differ from the largest entry's and the older table confirms the newest, the
child walks each pass back on its own step, with the re-arm divisor taken as
the shots' `0xC` wherever every moving component admits it (a small
increment pins it loosely off its own gap). Otherwise the walk-back keeps the
single step. The three Delilas Spirit captures rose with it, their backdrop four to five
pixels closer.

<a id="the-step-bytes-confirm-a-clamp-too"></a>

## Step bytes and the clamp

The frame driver stores the step it
read off the newest entry in `0x1F800393` and copies it to `0x1F800392` only
after the frame's `VSync` (`0x80017170..0x800171D8`), so where the state has
the scratchpad and both bytes read the `4` a clamp names, the newest entry was
a long frame, not a raw `700`, and the passes take their own steps whatever the
floor says (`frame_step::with_step_bytes`, read around the battle observables
in `read_retail`). The floor is weaker evidence on such histories. On the
library's clamped battle states under bytes `4` / `4` it fits `1`, `2` or `3`
about as often as `4`. If the bytes disagree, the state was saved inside that
`VSync`
wait, and its newest entry belongs to the pass to come. The pass in the RAM ran with the
step that the wait byte `0x1F800392` still has. If the history without its newest entry
gives the same step, the two passes on screen use its two newest steps. `battle_map01_lippian_kiss_of_death_mid_cast` (bytes `2` / `4`,
one clamp) shows it: its record-0 ground grid stands one step-`2` pass of
the module shot behind the RAM's pose, and on step-`2` passes the displayed
camera reads `exact` `.9999` (on the rung's `3` it stood yaw `2` and
TR z `55` off). The wait byte takes precedence over the floor: the walker read that step
when the RAM's pass ran, so a floor that fits the clamp's `4` does not move it.
`battle_uru2_nurga_heal_mid_cast` (bytes `2` / `4`, a floor fitting `4`) holds
walker tasks two vsyncs apart with endpoints two counter units apart, the
drift of step `2`; on step-`2` passes its chain names yaw `228` over TR
`(1274, 4843)` and the frame scores `.9994`, against `.649` on the floor's
`4, 2`.
`battle_jou_party_vahn_chain_late` walks back two step-`4` passes this way,
yaw `3203` where the history's rung put `3198`;
`battle_tunnelb_nova_scythe_wind_mid_cast` `1.000`,
`battle_jou_nova_v3_scythe_wind_mid_cast` `1.000`.

The retake behind a monster's action takes the bytes' step too
(`retake_lag_vsyncs`, `RetailBattle::display_lag`: the replay's retake
`LEGAIA_CAPTURE_DISPLAY_LAG`, the displayed phase gate, the dimmed ambient
base). Tested one reader at a time on the clamped states, that lag is the only
one that moves a monster cast:
`battle_noaru_songi_genocidal_cannon_mid_cast` `1.000` and
`battle_jou_aluru_v3_aluru_cannon_mid_cast` `1.000` (ambient base
`112` to `128`) on a retake of eight vsyncs. The stored frame step, the popup, spirit and
HUD-glide lags, the fade lags and the camera's other uses of the step change no score by
more than `.002`. Where the bodies' rings give the passes, the lag is
theirs ([below](#the-bodies-name-the-passes)).

`frame_step` itself keeps the history's rung in the battle half, because the
other readers of it measured both ways.
Taking the bytes' `4` there lifts monster casts
(`battle_noaru_songi_genocidal_cannon_mid_cast` `1.000`,
`battle_jou_aluru_v3_aluru_cannon_mid_cast` `1.000`, the stage
ambient base `112` to `128`) and drops party strikes, whose hit-spark parts
walk back by the display lag (`battle_vahn_tri_somersault_super` by `.008`,
`battle_jou_cort_181_strike` by `.002`). `nivora_duel_pre_megaton_press` also depends on the rung (by `.042`),
although its passes are step `4` both ways: the walk-back takes the
shots' divisor `0xC` only for steps that differ from `frame_step`'s rung. With the rung at `4` it
uses the largest increment's estimate, `7`
for a yaw increment of `2` with `5` to go, and walks the yaw back `28` where
retail's frame stands `16` back.

The confirmed steps (`display_pass_steps`) are also used to move the idle clip cursors back
pass by pass and to place the glides that have ended. The glides still in flight
and the slot-B part seeds take the history's per-pass steps unconfirmed
(`pass_steps`): a glide record steps by its pass's own step, and
`zeto_call_wave_mid_cast`'s message bar shows it - elapsed `11` in the RAM,
`7` in the older table (the bar's frame top at `y = 208`), `3` on screen
(`y = 219`), where twice the history's step-`3` word would seat `5`.

<a id="the-bodies-name-the-passes"></a>

## Steps from the body rings

The anim tick keeps each body's cursor in a ring
of one slot a pass (`+0x17A`), and a pass moves it `(step * speed * rate) >> 1`
(the entry's `+0x78`, the body's `+0x21D`). Slot `k` less slot `k + 1` is therefore the
step of that pass, even where the duration history differs: the history stores
a step-`4` pass as the clamp `0x2BC`, under the `3` rung. In a battle the display lag in vsyncs
(`display_lag_vsyncs`) is the sum of the two newest (`body_ring_steps`), and two
of the history's step where no ring answers: a slot that changed clip, wrapped
or stood still says nothing, and bodies that disagree leave it to the history.
`battle_menu_rugi_barra_retail` reads `3` off the history and `4`, `4` off all
six bodies; its heal pillars and rings stand on the screen's at eight vsyncs.
Grade `disassembly` + `capture`. An older table that fits a large
step is not proof of the step either: `nivora_duel_pre_plasma_strike` and
`rim_elm_gimard_seru_capture_before` have unclamped histories of step `2`, yet
their floor fits the one-pass walk-back best at `4`, so the table moved more
than its increment says on those passes. On the first the walker tasks give the reason:
[the pass before the RAM's ran step `3`](#an-older-pass-on-a-longer-step-than-the-history-keeps).

## Module shots and the endpoint test

On a cast's module shot the remaining error comes from the framing and not from the walk
back.
`gimard_burning_attack`'s floor follows its tween table (the older table
fits a step-`4` walk-back to `0.73` px against `3.34` px for the live pose),
yet aligning the child to the displayed pose changes nothing: the replay's
camera arms a different endpoint (yaw `3137` against retail's ease toward
`3582`), and `align_glide_origin` takes retail's live value only on
components whose endpoints agree.

The endpoints the alignment tests against are the RAM's, the gate tick's.
On a retaken frame the engine's camera arms a framing that is two game frames older and can
be a step short of them: case 6 on a caster drifts with the
yaw counter (`+max(1, 4 * frame_step / 3)` a pass) and with a `0x6F` depth
ramp. Tested on the retake tick, those components read as a different
framing and kept the engine's own pose. So the first run writes the framing
its camera armed on the gate tick into the `<shot>.retake` note beside the
tick, the parent gives it to the re-run (`LEGAIA_BATTLE_CAM_GATE_TARGET`),
and a pitch, yaw or eye component the retake's own framing misses but the
gate's meets is tested on the gate's (`retake_align_target`); the retake
then draws the displayed pose. The focus keeps the retake's framing. It is a
midpoint of the body pairs that the retake draws and does not advance with time.
Tested against the gate's framing, it moved the shot of
`battle_vahn_tri_somersault_super` off its bodies. `zora_glare_petrify_pre` shows
this: at the retake its framing reads yaw `2914` and TR z `4761` against the
RAM's `2919` / `4608`, so yaw and depth stayed on the engine's `2913` /
`4865` where retail's display shows `2897` / `4910`. Vahn stands a few hundred units in
front of the focus, and those 16 yaw units moved him some 20 px across the frame while the
backdrop stayed still.

A `DoneHold` takes it only where the engine's glide heads for retail's
framing on every component (`BattleCamera::glide_endpoint_matches`,
`LEGAIA_BATTLE_CAM_ALIGN_DISPLAYED`): the glide then walks retail's own step
table, so the displayed pose is one it passes through. Where a pushed target
moves the endpoint, the walk-back mixes the displayed instant in the agreeing
components with the engine's own in the rest, and the RAM's pose stays.
`zora_glare_petrify_post` (case 6 on the caster, every endpoint exact) scores
`.862` on the RAM's pose and `.996` on the displayed one: the near
petrified Vahn swings across the frame's edge between the two.
`noa_levelup_fight_pre`'s case 8 frames a target the replay pushed elsewhere
and keeps the RAM's pose.

<a id="the-walk-back-stops-at-the-pass-that-armed-the-table"></a>

## Limit of the walk-back

The walk back stops at the pass that armed the table. Before it, the camera followed the
previous framing's table, which is no longer in the RAM (`tween_passes_back`). The action seed `0x0C` arms case 6 on the yaw
counter's `0x800` rung (`jal 0x801D5854` at `0x801E2D50`), then stores state
`0x14` and the `0x200` rung (`0x801E2F20`). Every later pass drifts the
counter in the prologue before `0x14` re-arms, so a capture reading `0x14`
with the counter still on `0x200` is the walker pass right after the seed's
arm. The `super_queue_replace_*` captures are that pass: yaw `3205` walking to
`4062`, the `0x800` rung's endpoint. Walked back both passes along the seed's
table the eye was at depth `1965`, closer than any pose the seed's ease
passed through; one pass back it stands at `2457`, and the frames
read `1.000`.

<a id="a-walk-in-body-across-arm-0"></a>

## Walk-in bodies and arm 0

A walk-in body's walk that began inside the display lag crosses two
arms of this kind. The walk-in bodies store the yaw counter's `0x200` rung on arm 0 and
frame case 6 there on a style arm 0 rolls (`ctx[+0xD] = rand() % 4`), where
every later `0x70` pass stores `1` and frames from the opposite side
([cast-module](../../subsystems/cast-module/camera-capture-band-arms.md#capture-walk-in-bodies)). 
If a capture's counter is within one step of `0x200`, the capture is one pass past arm 0,
and its frame on screen was drawn on the band entry's table. The walk back undoes the
RAM's pass correctly. It then continues along the half-turned table, although arm 0's
table may have framed the other side. `tunnelc_xain_pre_bloody_horns`'s film
shows it. The pass its twin still holds (yaw `2991`, counter `514`) re-armed
toward `3661`, arm 0's pass (counter `512`) toward `1612` (style `0`, `0x200`
less the heading `2996`), and the frame on screen stood at `3105` on the
`0x6F` table, where the module's once-built walk-back read `2719`.

The re-arm law gives that frame across arm 0. Arm 0 (`0x801F71D0..0x801F72E8`)
turns the caster onto the victim's body pair and arms case 6 on the caster's
pair before the pass's root motion moves it, so its endpoint is the caster's
ring slot `2`, the yaw `0x200` less the heading off that slot, and the style's
pitch and TR y. Undoing the RAM's pass on its own increments and arm 0's on
`ceil(gap / 0xC)` to those endpoints lands on the film's `3105` exactly, once
per style arm 0 may have rolled (`camera_align::walk_entry_poses`). The RAM does
not say which style, and the half turn or the `0x80` of pitch separates the four
by far more than the replay's error, so the image child, which keeps its own
replay set out from retail's cast start (below), stands on the candidate
nearest its own pose, the ghost bits read on it as well
(`RetailBattle::walk_entry_displayed`, `LEGAIA_BATTLE_CAM_WALK_ENTRY`,
`camera_align::pick_walk_entry`). The twin's own pose reads pitch `16`, yaw
`3095`, so arm 0 rolled a tilted style there (pitch `12`, TR y `1250`), and the
replay's focus stood `76` units of x short of the walk-back's. In its frame Xain was
off retail's position by the same amount.

<a id="the-latch-the-tint-pass-read"></a>

## Tint latch

The battle context's latch `ctx[+0x243]` changes how every body is tinted. The
tint pass `FUN_8004A908` sends a body past its radius to the plain arm while the
latch is up (`lbu v0,0x243(v0)` at `0x8004AA14`) and to the depth-cue arm, a
darker copy of itself, while it is down
([the distance fade](../../subsystems/battle-actor-rendering.md#the-distance-fade)).
A strike's solo commit raises the latch, so a strike state can hold it up in RAM
over a frame on screen that was tinted with it down.

The backdrop weight dates the raise. `FUN_80050120` adds `64` to it every vsync
the latch is up (`0x80050600..0x80050648`), so the weight counts those vsyncs,
and a count under the display lag rose after the frame on screen was drawn
(`RetailBattle::displayed_latch_down`, with the ambient base vouching for the
count as it does for [the dimmed base](battle-drive-capture.md)). The image child
then reads the latch down from the captured phase on
(`LEGAIA_DIAG_DISPLAYED_LATCH_DOWN`); films drop the seat. A count equal to the
lag rose on the displayed frame's own pass, ahead of its draw:
`battle_jou_aluru_v3_aluru_cannon_mid_cast` (weight `512`, lag `8`) scores
`1.000` with the latch up and lost a tenth of its frame read down.

`battle_tunnelb_mush_mush_strike` has the latch up over weight `0`. Its RAM
gives Gala (seat 2, view depth `6260`, radius `640`) the plain arm's node words
`0x04808080` / `0x500`; her flat packets on screen, solved texel by texel
against the state's VRAM, take far colour about `0x68` at weight about `0x540`,
the depth-cue arm's `128 * 320 / 391` at `3 * (2 * 391 - 320)`. Seated, the
still scores `.9996`, and five more strike and cast stills with a young weight
move up with it, none down (`battle_nilboa_aluru_v2_aluru_cannon_mid_cast`
`.9997`, `battle_chitei2_kemaro_lv2_strike` `.9968`). This seat belongs to the
harness: the engine's own latch rises on retail's pass, and the still is drawn from the RAM's.

The commit that raises the latch also dims the bystanders. `FUN_8004E13C`
raises `+0x21C = 1` on every live body but the acting seat and its target
(`sb v0,0x21c(v1)` at `0x8004E1B8`) and stores the latch (`sb s0,0x243(v0)` at
`0x8004E2C0`) in the same call, so a frame drawn before the latch rose was drawn
before the dim as well, and the seat lowers both
(`World::seat_battle_displayed_precommit`). The flag reaches the pixel without
the tint SM: on an outdoor stage the tint pass inverts a far body's grey only
while its `+0x21C` reads `0` (`lbu v0,0x21c(s1)` at `0x8004ABB8`).
`battle_map02_hell_s_trigger_strike`'s RAM dates the raise to its own pass: the
weight reads `0`, and the bystanders Vahn and Noa hold `+0x21C = 1` over lanes
still on the neutral `0x20080200`, which arm 1 would have begun to ease. With
the flag left up, they drew the dark depth-cue grey and the still read image
`.997`; with both lowered it scores `1.000`, `.9982` of its pixels identical.

<a id="the-casts-own-start"></a>

## Camera start of a cast

A mid-cast RAM does not hold the camera its cast set
out from, and the band entry's ease (`0x28` to `0x6F`, re-armed every pass on
`ceil(gap / 0xC)`) still carries that start a dozen passes on. A harvest run
with `LEGAIA_SAVE_PRE` keeps the same run's state at the acting seat's `0x0A`,
and the mid-cast scenario names it as its `cast_start_source`. The corpus reads
that state's camera (`RetailObs::seat_cast_start`, the report's
`cast_start_source` detail), and the image child puts its camera on it the
first tick the caster sits in `0x0A` (`LEGAIA_BATTLE_CAM_START`). From
`tunnelc_xain_pre_bloody_horns` the engine's cast film holds retail's camera to
the unit through `0x6E`, `0x6F` and the walk's first passes, and
`battle_tunnelc_xain_bloody_horns_2_mid_cast` scores `1.000`. The other
paired stills (the enemy corpus's `*_pre_*` states beside their mid-casts)
stand on the walk-back's pose at the gate, so the seat moves none of them.
The same harvest's Bull Charge pair (`tunnelc_xain_pre_bull_charge`) films to
the unit through `0x6E`, `0x6F` and the capture band's first arms and names its
source (`battle_tunnelc_xain_bull_charge_2_mid_cast` `1.000`). Its Terio Punch
pair's film parts at `0x6E` on the frame step (the engine runs a step-`3` pass
where retail runs `2`), so `battle_tunnelc_xain_terio_punch_2_mid_cast` (`.998`)
names none.

A recording is not byte-repeatable
([PCSX-Redux](../pcsx-redux-automation/setup.md#a-recording-is-not-byte-repeatable-at-any-speed)),
so a still with no pre-cast state of its own run cannot be given its own. A
near twin can stand in. `battle_tunnelc_xain_bloody_horns_mid_cast` is an
earlier harvest of the same fight, and its RAM stands where the twin's does:
every combatant within `10` units of `battle_tunnelc_xain_bloody_horns_2_mid_cast`'s
ground and the camera within `5` yaw units (`2986` against `2991`). It names
`tunnelc_xain_pre_bloody_horns` as its `cast_start_source` too. Set out from the
seed's camera its band entry eased onto yaw `3056` against retail's about `3100`
and the still kept the walk-back (`.854`); set out from the twin's cast start it
kept its own replay's pose and read `.913`, Noa solid there: she stood `4` units
outside the pass's radius on the replay's focus, and `69` inside it on the walk
back's, where retail's frame ghosts her
([battle-actor-rendering](../../subsystems/battle-actor-rendering.md#the-near-camera-ghost-pass-fun_8004dc68)).
On the walk-back across arm 0 both stills read `1.000`,
each on a plain or a tilted even style. The twin's cast start is a stand-in for
the earlier still's own history, a harness seat; the pose is the RAM's.
