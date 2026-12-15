# A drive's frame is the one the display showed

Part of the [retail comparison corpus](../retail-compare.md): the display-lag retake of a battle drive: which pose, camera and step the image child draws.

A battle drive stops on the first engine tick that holds the RAM's phase,
but the frame on retail's screen is two game frames older than the RAM
([replayed casts](battle-casts.md#replayed-casts)): `2 * step` vsyncs, the step rebuilt from the
frame-duration history (`display_lag_vsyncs`). Two things are taken back by
that lag, each where the corpus measures it better
(`RetailBattle::display_retake`, `RetailBattle::displayed_camera`).

## The frame

The parent hands the child the lag
(`LEGAIA_CAPTURE_DISPLAY_LAG`). The child notes the first tick of its current
run in the drive's state; when the gate holds and that run already held `lag`
ticks back, it names the earlier tick beside its frame (`<shot>.retake`), and
the parent runs the child again with `LEGAIA_DIAG_CAPTURE_TICK` set to it.
The child is tick-locked, so the re-run walks the same frames. A party seat's
clip-age gate and every capture-band hold take it, and a monster's
magic-band clip age takes it where the gate shows another shot
([a shot armed after the displayed frame](displayed-frame-shots.md#a-shot-armed-after-the-displayed-frame)). A load-window capture takes
it too (`SpanGate::Loading`, [the victory camera](../../subsystems/battle-round-loop.md#the-victory-camera)). A results frame opened
inside the lag (`SpanGate::Results` with its hold `gp+0xA54` under the lag,
`RetailBattle::results_opened_inside_lag`) takes it across the entry: the RAM
has opened the report or loss window and dismissed the HUD, while the screen
still shows the frame before, the party HUD up and the target plaque over it.
`battle_jou_party_wipe_results_retail` (hold `3`, lag `6`) reads `.638` to
`.755` on that retake alone. Three more pieces hold these frames:

- **The state is the sequencer's phase.** Past the end signal the drive's
  "in its state" test (`BattleDrive::in_action_state`) asks for the gate's
  sequencer phase (`SpanGate::phase_kind_held`), not the target the seat's last
  action left, so the retake counts back across the results entry and stands
  the camera on the displayed pose there. The win also writes its pose seat
  into the acting slot, as retail's victory arm does (`ctx[+0x13]`, a seeded
  seat included). `battle_jou_gala_finisher_results_retail` had kept the
  gate's own frame, the report window half raised.
- **The hold counts the results pass.** Retail's results frame zeroes
  `gp+0xA54` and adds its own pass's step (`0x8004F738..0x8004F76C`), where the
  engine opens at `0` and counts a vsync a tick, so the gate meets retail's
  hold `h` at the engine's `h - step` (`RetailBattle::engine_span_gate`).
- **The walk back stops at the results table's origin**
  (`camera_align::results_passes_back`): the framing before the results stood
  still. The win's RAM still holds the load window's stand-off, the wipe's one
  pass along the results table, each read off its one capture. Behind that
  origin the walker tasks name the wipe's frame
  ([an arm halted inside its pass](#an-arm-halted-inside-its-pass)).

With the label the Done band's list wipe removes
([settled](../../reference/re-settled-threads/battle.md)), the wipe reads
`1.000` and the Gala finisher `.623` to `.976` (`camera` `.955` to `.976`:
the engine's opening tick has already stepped the results table once). The
rest keep the gate's own frame:

| Gate | Why it keeps the RAM's frame |
|---|---|
| under `lag` ticks into its state | the displayed frame belongs to the state before, which the drive reaches on its own clock; taken back across the entry the `super_queue_*` captures read `0.327` against `0.654` at the gate |
| a monster's clip age, the same shot | Tail Fire's hit rays run on the engine's own clock ([the frames either side of a gated capture](image.md#the-frames-either-side-of-a-gated-capture)); retaken, both `battle_gimard_tail_fire_*` frames read lower, and the monster strikes split both ways (`battle_jouind_gilium_lv3_strike` `.953` retaken against `.850`, `battle_vozz_gizam_strike` `.921` against `.964`) |
| `Landed` | retail sat on the CD wait with its glide long landed, and the engine's gate is the tick its own glide lands: the frames before it are mid-glide (`evil_medallion_rage_battle` `0.395` retaken against `0.913`) |
| `DoneHold` | the Done band's captures part on where the replay left the bodies (`noa_levelup_fight_pre` reads lower retaken) |

A retake that lands on the state's first pass is taken. The frame driver flips the state byte ahead of the node ticks in the same pass, so that pass draws the state's own clip, its keyframe 0 where the pass committed it ([battle-actor-rendering](../../subsystems/battle-actor-rendering.md#the-commits-clip-tag-ladder)). The rule that kept the gate's frame there was read off a replay whose idle commit drew the walk's advanced pose: a party seat's first strike-loop pass (`battle_garmel_party_noa_lizard_tail_open`) read `.615` retaken against `.940` at the gate. With the idle commit drawing keyframe 0 the same retake reads `1.000`, `battle_jou_party_noa_dragon_fangs_super_open` `.999`, and no battle state reads lower.

The retake is counted in the child's ticks, and with the child in step with
the seed ([the image child plays the same fight](battle-seeding.md#the-image-child-plays-the-same-fight)) those are the
seed's ticks: the gate tick is the one the seed sampled, and the retake is
`lag` ticks before it. `battle_melee_hit_spark` (frame step `3`, lag `6`)
gates on child tick `536`, the seed's last, and retakes at `530`; a sweep of
the capture tick over `526..536` draws one frame per three-tick pass, and the
pass at `530..532` scores best (`0.893`, against `0.812` a pass earlier and
`0.768` a pass later). The `0.908` this state read before the halves were in
step was the frame of another fight: the child pressed one tick late from
its first press, its world left the seed's within thirty ticks, and it gated
two ticks later on a different realisation.

## The camera

A camera still closing on its framing draws the displayed
frame well short of the RAM's pose, and the ease is fastest at its start.
The walker `FUN_8002149C` steps each component by `increment * frame_step`
a pass and the re-arm sets `ceil((gap + frame_step * increment) / 0xC)`
([battle-stage-camera](../../subsystems/battle-stage-camera/camera-framing.md#the-tween-is-an-ease-out)),
so the pass before stood one step back and each earlier one
`gap / (0xC - frame_step)` further again (`displayed_cam_live`, the divisor
read off the table's largest increment). That read is held to the divisors
whose `ceil(before / d)` is the increment the table holds, since a rounded
quotient can name one the walker could not have used:
`battle_map03_speed_wolf_terror_scream_mid_cast`'s yaw stood `217` off on
increment `19` at step `3`, only `0xC` stores `19` there, and the rounded `11`
walked the oldest pass back `3 * 28` where retail's frame stands `3 * 25` back.
  `battle_map02_wolf_terror_scream_mid_cast`, the
same move, stands past that walk back: its frame reads best `6` yaw units
further round, as if the pass before chased an endpoint `10` to `22` units
further than the counter's drift puts it. The walker tasks name it (yaw
`3464`, the eye and focus a pass further back too: `.986` to `1.000`;
[the walker tasks](#the-walker-tasks-name-the-root)). The child aligns its glide to that pose rather than the RAM's. On `nivora_duel_mid_blazing_slash` the case-6
yaw still has `589` to go: two passes back the camera stands some `250`
units round, the far ice crystals swing across the screen while the two
duellists hold still, and the frame read `0.611` against retail's with the
crystals `70` to `90` px off. Every action drive but a `DoneHold` takes the
displayed pose, also where its frame stays at the RAM's instant, and so does
every command-menu drive, whose close-up is usually still easing in
(`cort_evolved_battle_first_menu`, `koru_strip_forced`
`.904` to `.945`, `evil_medallion_rage_battle` `1.000`, the four
`overworld_battle_bg_angle_*` frames to `.999`-`1.000`; no menu capture
fell). The idle orbit that owns the yaw on the round prompt is the same
clock: the battle tick takes `yaw -= step * 2` a pass (`0x801D07B8..0x801D07CC`),
and the child seats it the two passes back, each on its own step
(`display_pass_steps`). At the default step that is eight units;
  the PCSX-Redux boss prompts run
at step `3`, twelve units, where a fixed eight left the close-up on the
leader's back a few pixels round. A landed pre-seed capture
(flow `0xFF`, action `0x0A`) sits in the wait arm, whose yaw store forks on the
round's turns-begun counter `0x801F69D0` (`0x801E2B9C`,
[battle-stage-camera](../../subsystems/battle-stage-camera/camera-framing.md#how-a-frames-camera-is-chosen)).
Behind an earlier turn the arm drifts the yaw forward by the counter's `4 * step / 3`
a pass, so the displayed frame stood that much short of the RAM's, each pass on its
own step (`RetailBattle::display_wait_yaw_back`): `noaru_songi_pre_genocidal_cannon`
`.986` to `.994`, `noaru_slippery_v2_pre_poisonous_breath` `1.000`. On the
round's first turn every pass orbits `-2 * step`, and the pass that began the
round orbits twice. That pass opens in the commit confirm (`ctx[+6] = 0x6E`), so
the battle tick `FUN_801D0748` orbits it (`0x801D0784..0x801D07CC`, on the flow
byte read before the menu SM commits), and the commit stores flow `0xFF`, so the
frame driver runs the action SM in the same frame (`0x80047048`), whose prologue
orbits state `0x00` again (`0x801E2A3C..0x801E2A6C`) before the arm zeroes the
yaw counter and stores `0x0A`. The counter dates that pass: every `0x0A` pass
after it adds the prologue's drift, so a counter of zero means the RAM's own pass
began the round. `rikuroa_caruban_pre_fire_breath` (counter `0`, step `2`) stood
twelve units round of the RAM's yaw on screen, not eight: `.954` to `.994`;
`nilboa_koru_pre_dead_end_crisis` `1.000`, `taiku_topaz_pre_hyper_heal`
`.979` to `.990`. Under the `Far` option the prologue skips its drift and its
orbit. The engine's camera does not double the opening pass: its action SM
enters `0x00` for every actor's arm, not once a round, so the edge it sees is not
the round's.

Neither rule holds while the last action's framing still walks the yaw. A tween
table whose yaw record has an increment and a gap is `FUN_8002149C`'s to move, so
the displayed yaw is where the table walks back to (`RetailBattle::open_yaw_walk`).
The arm's own turn stood one or two units off it, which `image` does not see:
`teien_berserker_pre_spore_gas` goes from `.804` of its pixels identical to `.997`.

## A component that landed on the RAM's pass

The magic band's framings
(`0x29..0x2E`, `FUN_801DC0A0` case `0xA` and its group shot) re-arm the table
every pass, so a component already on its endpoint is armed increment `0`. One
whose increment is still set on a zero gap therefore reached its endpoint on
the RAM's own pass, and stood short of it on the displayed frame: its gap
before that pass lay in `(inc - 1) * d + 1 ..= min(step * inc, inc * d)`, and
the walk-back takes the middle of that range, then the re-arm's share as
usual (`landed_first_pass`). Over the retail films' magic and strike bands no
set increment on a zero gap had landed earlier than that pass, and the middle
lands within a unit or two of the recording. On
`battle_balden_devil_pump_multi_cutter_mid_cast` the pitch reads `64` on
increment `1`; its recording stood at `59` two passes back, which is where the
walk lands, and the frame reads `.950` to `.985` (`battle_noaru_barra_v2_multi_cutter_mid_cast`
`.972` to `1.000`; no battle state falls). It is held to the magic band and to
a table some other component still walks: a turning shot lands its yaw inside
every pass with the rest idle, and the module states keep a once-built table's
increments after landing. The strike band read mixed (`battle_cave01_theeder_strike`
up, `battle_noa_miracle_art_combo` and `battle_melee_hit_spark` down), so it
stays out.

## The oldest pass's two roots

Undoing a re-armed pass undoes `inc = ceil(g /
d)` with `step * inc` taken out of the gap, and the gap `w` the pass left admits
every `inc` in `ceil(w / (d - step)) ..= floor((w + d - 1) / (d - step))`. On the
oldest pass of a two-pass walk that range often holds two, each an exact
predecessor, and nothing the table holds parts them: the older ordering table
fits the pose one pass back, the tween table holds only the RAM's pass, and no
floor packet of the displayed frame survives in either primitive pool. The
actor pool does ([below](#the-walker-tasks-name-the-root)), and the pick
here stands only where its tasks do not chain.
`battle_rugi_caruban_2_fire_breath_mid_cast`'s yaw admits `3562` (the walk's
lower root) or `3565`, its pitch `22` or `19`. The image child replays the cast
forward anyway, so it picks: the parent hands it the upper root and the RAM's
pose (`LEGAIA_BATTLE_CAM_ALIGN_ALT`, `displayed_cam_live_alt`), and the child
carries its own pose of two passes before the gate by the gap between the RAM's
pose and its own at the gate, and takes for the pitch and the yaw the root that
lands on, where the gate gap is within `8` units, the carried pose within `4` of
a root and a unit nearer the upper (`pick_displayed_roots`). The eye and the
focus keep the lower root: their roots part by a unit or two, and picked this
way they read lower on two stills and higher on none. Both Caruban stills rise
(`.940` to `.994`, `.951` to `.995`, the yaw `3565`); of the nineteen
magic-band stills that carry a second root, no other moves.
`battle_jou_orb_v3_grand_beam_mid_cast`'s replay carries its yaw to `68`
against roots `47` / `44`, and keeps the lower.

No guard on the replay's landing parts the eye's and the focus's roots. Over
the twenty-one magic-band stills that carry a second root they part by two or
three units, inside what a replay lands on. Where the gate gap is zero the
carried pose names the upper root twice, `battle_jou_orb_v3_grand_beam_mid_cast`'s
TR z and `battle_rikuroa_caruban_fire_breath_mid_cast`'s TR y, and both read
lower on it (`.998` to `.997`, `.999` to `.998`). The one still that reads higher
on its upper eye and focus roots, `battle_nilboa_aluru_v2_aluru_cannon_mid_cast`,
  has its replay land on the lower focus x exactly. Taking
every upper root instead costs the two Caruban stills `.02` each.

## The walker tasks name the root

**The walker tasks name the root.** The pool keeps the passes the tween table
forgets. Every arm spawns a fresh walker task and halts the last: the builder
`FUN_801D829C` hands its table to `FUN_80021248` (`jal` at `0x801D84A8`), which
sets the halt bit on the task `gp+0x750` names (`0x80021278..0x8002128C`),
spawns a new one off the template at `0x8007071C` and copies the table's twenty
halfwords to its `+0x80` and the table pointer to `+0x4C`. For the three
angles it stores the remaining arc `|end - live|` (the short way) at `+0x24`,
and it signs every increment by its direction (`0x80021318..0x8002144C`). The
walker `FUN_8002149C` takes `|inc * step|` off an angle's arc each pass and
lands the angle once the arc goes negative (`0x800214C0..0x80021534`). The
actor-list walk `FUN_8002519C` marks a halted node `0x0200_0000` and tears it
down the next pass, and the allocator `FUN_80020454` touches only the link
words, so a dead task's table and arcs stay in its slot (pool base
`0x8007C5AC`, stride `0xD8`) until the slot is handed out again.

So a task's angle stood at `end - sign * arc` when it last ran, and
`step * |inc|` further back before that pass. Chained from the live task (the
unmarked one holding the RAM's table), the pass before ran the dead task whose
angles stand where the live one set out from, at the step that makes them meet,
and its increments step the eye and the focus back one more pass
(`walker_tasks::displayed_raw_pose`). An angle a pass landed only bounds the
task before it (within one step of the endpoint); where that leaves several
steps the frame history's is taken, and of several tasks the one armed on the
same divisor. The oldest pass's task may have lost its predecessor to a reused
slot; its angles then come off its own arc on the history's step, whether or
not that pass re-armed it, which covers the Done arm's held pass (case 7's
stale increments). Where the chain holds it names the displayed
pose outright: the roots, the endpoint shifts and drifts, and the image child's
root pick stand aside. `LEGAIA_DIAG_S12_NO_WALKER_TASKS` turns it off.

An eye or focus word a pass landed on its endpoint leaves the chain nothing to
walk it back by, but the tasks' own arms still bound it. Each task was armed on
the builder's `ceil(|gap| / d)` over the halfwords (`lh` / `subu` / `divu`,
`0x801D8438..0x801D8474`) and walked `increment * vsyncs` on, onto its endpoint
once it passed it (`FUN_8002149C`, `0x8002156C..0x80021664`). The pin
(`walker_tasks::pinned_word`) takes the one displayed value from which every
chained task, so armed and so walked, leaves the RAM's word, and from which the
oldest task could have set out on some walk the chain allows; where several
values fit, the word stays open. The arcs alone leave the divisor a range
(Scythe Wind's arm 3 chain: `10..=15`), over which nothing pins, so the pins
read only the arm's own divisor, the builder's `0xC` where the shot is a
capture module's re-armed every pass. The words pin all together or not at all:
a pose with some words on the displayed pass and the rest on the RAM's
endpoints is neither pass's. `battle_jou_nova_v3_scythe_wind_mid_cast`'s TR z
(tasks `-1`, `-8`, `-17` toward `2816`, `2764`, `2713`) pins at `2849`, but its
focus words (`-1`, `-1`, `0`) stay open, `1..=4` off their endpoints, and TR z
pinned beside the focus left on its endpoint reads `.650` against the endpoints'
`.732`; so that still keeps every word on its endpoint. A recording of the
cast from its pre-cast state, which reaches the state's walker tasks and
`rand()` seed word on the same pass, holds the displayed focus `4` off on each
axis (`(-346, 421)` stored), and `battle_jou_orb_v3_grand_beam_mid_cast`'s
open focus z, which the arms bound to `-818..=-816`, at `-818`: the far end of
the range both times, and a forward walk from the oldest task left in the pool
reaches each value of the range alike, so the RAM alone does not pin either.
A scenario's `displayed_source` names such a state of the same run on the
displayed pass; where its angles and every word the chain names agree, the
chain's open words come off it (`walker_tasks::fill_from_displayed_source`):
`battle_jou_orb_v3_grand_beam_mid_cast` `.9997` and
`battle_jou_nova_v3_scythe_wind_mid_cast` `.9995` (`exact`), no
other battle still moved.

Where no arm's divisor is known, the arms still bound an open word to a range,
and the frame stands on the endpoint of the task that walked the displayed
pass wherever that range admits it (all the open words or none;
`walker_tasks::stand_open_words_on_endpoint`). A word whose increment is a
small gap's share lands inside the pass that task walks.
`chitei2_kemaro_v2_pre_lava_breath`'s focus x, walked `-1` toward `-296`,
`-297` and `-299` by case 8's tasks, is admitted on `-296..=-293` and stands
on `-296`. Over the battle stills it names eleven
frames and moves no other: `battle_kor_gaza_166_strike` `1.000`,
`battle_jou_puera_v3_strike` `1.000`, `battle_melee_hit_spark` `.767`
to `.921`, `balden_orb_v2_pre_jewel_beam` `1.000`,
`deene_ironman_pre_jagged_earth` `1.000`,
`rim_elm_gimard_seru_capture_after` `1.000`,
`battle_jou_vera_v3_strike`, `taiku_thermo_pre_void_accessories`,
`battle_jou_gala_finisher_hold_retail` and
`battle_garmel_songi_hyper_wave_mid_cast` each by `.05` to `.08`. Grade
`capture`: the RAM bounds the word, the stills pick the endpoint.
`LEGAIA_DIAG_S4_NO_OPEN_WORD_ENDPOINT` turns it off. Open words the arms do
not admit there keep the walk back's value.

A word the live task landed on its own pass (armed off its endpoint, and the
RAM on the endpoint)
inside the lag is open in another way: it walked `step * |increment|` a pass
until its last, which the endpoint cut short, and the RAM keeps only the
endpoint, so the chain admits one value a unit apart for each place the
landing pass could have set out from. Where the endpoint rule leaves such
words open, each stands on the middle of its admitted run
(`walker_tasks::stand_open_words_mid_range`): all of those or none, whatever
the words an older task landed do, and only where the chain's arms bound a
divisor. An even run has
two middles, and the word stands on the one further from the endpoint.
`battle_deroa_jette_shadow_break_mid_cast`'s focus x, walked `+1` a vsync at
step 3 toward `-665` and admitted on `-671..=-669`, stands on `-670`: the
still reads `exact` `.7261` to `1.0000`. A run of the same fight resumed from
`battle_deroa_jette_strike` ([capture coverage](../capture-coverage.md#filling-the-worklist))
reaches Shadow Break on the same `rand()` seed word with its yaw one unit off,
and its own still behaves the same way: `.7619` on the chain, `1.0000` with its
displayed-pass state as `displayed_source`, which holds `-670` in RAM. The
yaw-15 fit the still once read (`.8541`) leaned the camera to stand in for
the focus. `battle_map03_speed_wolf_terror_scream_mid_cast`'s focus z
(`53..=55`) stands on `54`. Over the battle stills it
moves nineteen, all up (among them `battle_jouind_gilium_lv3_thunder_storm_mid_cast`
`.816` to `.990`, `battle_map02_high_gomboo_steal_mid_cast` `1.000`,
`cort_evil_seru_magic_mid_cast` `1.000`, `battle_deene_lapis_strike`
`.916` to `.999`). The even runs move seven more, all up:
`battle_bubu2_wailing_bird_power_up_mid_cast` reads `.9997`,
`nivora_duel_mid_blazing_slash` `.9988`, `player_steal_skeleton_pre` `.9573`
(TR y admitted on `1020..=1021` under `1024`; a sweep reads `.9573` on `1020`,
`.9157` on `1021` and `.8252` on the endpoint), the two flute summons `.9357`
and `.9302`, `battle_jou_mad_golem_forced_earthcrush_mid_cast` `.9723` and
`battle_garmel_zenoir_fire_claw_mid_cast` `.9066` (TR y and focus x, six
values each). A word an older task landed keeps its value, whether the
live task then held it (increment `0`) or walked it on: the middle there loses
as often as it wins (`battle_stone_zenoir_v2_strike`'s TR z reads `.9904` on
the endpoint and `.9721` on the middle,
`battle_balden_devil_pump_multi_cutter_mid_cast` the other way;
`battle_doman_killer_wolf_terror_scream_mid_cast`'s TR z, landed on `4838` by
the task before the live one, reads `.9930` on the walk back's `4838`, `.9902`
on the middle `4836` and `.9991` on `4837`). The middle is a best guess and
not a law: the two `displayed_source` states hold the far end of their
ranges. Grade `capture`. `LEGAIA_DIAG_S4_NO_MID_RANGE` turns it off.

The chain lands on every value a sweep or a film pinned:
`battle_kor_shade_strike` yaw `2548` (the walk back read `2539`, a sweep
`2547..2549`), `battle_vozz_mushrin_strike` `700`, `battle_dohaty_dohati_strike`
`2620`, `battle_noaru_slippery_v2_strike` `708`, `battle_geremi_ogre_strike`
`189`, `battle_cave01_theeder_strike` focus z `-520`, and the filmed held pass of
`koru_pre_*` to the unit (pitch `4058`, yaw `3598`, TR `(-113, 1280, 5995)`,
focus z `-402`), where the walk back's lower root missed pitch and depth by
three. On `battle_rugi_caruban_2_fire_breath_mid_cast` it names the walk's own
roots (yaw `3562`, pitch `22`), not the replay's pick, and reads `.960` to
`1.000`.

Over the battle states it names a pose on most re-armed framings and moves the
image on about a hundred: `battle_bubu2_spoon_white_shield_mid_cast` `.956` to
`1.000` (TR z `410` nearer the endpoint than the capture band's walk back), `battle_kor_shade_strike` `1.000`,
`battle_map02_wolf_terror_scream_mid_cast` `1.000`, `koru_pre_*`
`.991` to `1.000`, `battle_vozz_mushrin_strike` `1.000`, net about
`+.4`. The frame's mean error falls on nearly every moved still. Two stills
lose pixels within tolerance while their mean error falls:
`battle_deene_ironman_jagged_earth_mid_cast` (`.999` to `.983`, mean error `8.9`
to `8.2`) and `battle_deene_lapis_strike` (`.987` to `.978`, `8.6` to `5.7`);
on both the backdrop lands and the residue left is on the bodies, which the
walk back's camera had been covering. Grade `disassembly` for the tasks and
the walker, `capture` for the sweeps and the film it meets.

## A results table the walker has not stepped

A win's results frame arms its
table at the tail of its own pass (`0x8004FC80..0x8004FC90`), and a state saved
inside that pass, before the walker ran, holds the live task's whole gap as its
arc: the live words are where the pass before left them, so the walk back along
the results table stops at none (`results_passes_back`) and the display stands
one walk further back, on the task the results arm halted. That task is the
dead one whose angles sit on the RAM's and whose moving words sit on its
endpoints; its predecessor is the one task whose angles stand inside its walk,
and a word the predecessor held at increment `0` stood on its endpoint
(`walker_tasks::displayed_raw_pose_unwalked`). On
`battle_jou_gala_finisher_results_retail` the load window's case-8 stand-off
tasks land the yaw on `3100` and then `3101` (the counter's drift moves the
stand-off's endpoint), the focus on `(681, -117)` and then `(679, -119)`, and
the results table's arc is its whole `369`: the frame stands on yaw `3100` with
that focus, `image` `.570` to `.883`. Grade `disassembly` for the tasks,
`capture` for the still.

## An older pass on a longer step than the history keeps

A pass reads its step off the largest of the sixteen durations the history held
when it ran, and the newest pass has since overwritten one of them. So the
history names the newest pass's step outright and only bounds the one before it
from below (`frame_step::recent_pass_steps`). The walker tasks keep the walk
itself: where the task of the oldest displayed pass walked more vsyncs than the
history gives that pass, and the excess is less than a pass, the pass ran on the
longer step and the frame stands where the task set out
(`walker_tasks::displayed_raw_pose_on`). Read the other way, as a pass and part
of the one before, the frame lands inside a walk, where no frame is drawn.

`nivora_duel_pre_plasma_strike` holds sixteen durations of step `2`. Its live
task walked two vsyncs from yaw `2324`, and the task before it three, by `2`
from `2318`. The frame stands on `2318`: a sweep of the displayed yaw reads
`.625` / `.9994` / `.860` / `.672` / `.536` at `2316` / `2318` / `2319` /
`2320` / `2321`. Grade `disassembly` for the tasks and the step's source,
`capture` for the sweep.

## A word past its task's endpoint

The walker steps an eye or focus word by its increment and stores the endpoint
over it once the word stands beyond the endpoint in the increment's direction
(`0x80021598..0x800215C8`, `0x8002162C..0x8002165C`). So a word the chain finds
past a task's endpoint the way that task walks is not one its walk left: the
walker would have landed it. Something wrote the word behind the walker on those
passes, and the chain stands it where it is instead of stepping it back along
the task's increment (`walker_tasks::displayed_raw_pose_on`).

The three `super_queue_replace_*` stills hold one frame. The seed's table walked
one step-`2` pass from focus `(13, 393)`; the task before it, the commit's
framing, walks focus x `-1` a vsync toward `49` and holds z on `445`. Both words
are off that framing, x on the far side of its endpoint, so the focus was
written behind the walker ahead of the seed (which routine writes it is open).
Stepped back along the `-1`, the seat
stood x on `15`; the frame stands on `13`, and all three read `.9995` (a sweep
of the seated focus x reads `.9995` / `.885` / `.830` at `13` / `14` / `15`).
Grade `disassembly` for the walker's landing rule, `capture` for the still.

## A shot that turns nothing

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
put `1263`. The still reads `.9470`, against `.8826`. Grade `disassembly` for
the tasks, `capture` for the still.

`minigame_muscle_dome_retail_skeleton_hyper_arts` is the same shape on cuts:
the art's close-up takes TR z a whole gap a pass (`2150`, `2048`, `1945`, each
increment its gap), and the chain stands the frame on the oldest cut's endpoint
`2150` where the seat had added two of the table's steps to the RAM's depth
(`2151`). It reads `.9969`. The chain's arms bound no divisor on such a
framing, so a word its live task landed is not stood mid-run there.

**A landed component's side.** The tween table keeps each increment's size, and
the spawn signs the task's copy by the way the component walks
(`0x80021318..0x8002144C`). A component the RAM finds on its endpoint with its
increment still set landed on that pass, and the ease law walks it back out the
side the live task's signed increment names
(`walker_tasks::live_task_increments`); the table alone reads every such walk
as upward. `battle_balden_devil_pump_multi_cutter_mid_cast`'s focus x walked
`-1` a vsync onto `-683` from above: the frame stands on `-675`, the middle of
the three values its tasks admit, where the upward reading put `-688`.

## An arm halted inside its pass

A wipe's last action pass arms case 6 on the drifted yaw counter as every
action pass does, and the sequencer's results frame arms the results table
behind it in the same pass (`0x8004FC80..0x8004FC90`). The action's task is
halted before the walker runs it, so the pool holds two dead tasks standing on
the same angles: the one the pass before walked there, and this one, armed from
it with its whole gap still in its arc. The arcs alone do not tell them apart.
The task that walked set out from where a third task stood, and the halted one
has no such predecessor at the arc it holds, which is how the chain picks
(`walker_tasks::displayed_raw_pose_on`); a wipe's results capture runs the chain
across the whole display lag for it.

`battle_jou_party_wipe_results_retail` holds the results table `(35, 484)` at
yaw `792`, one pass from `897`, and dead tasks to `910` (by `2`, arc `13`),
`906` (by `1`, arc `9`) and `902` (by `1`, arc `8`): the counter's `4` a pass at
step `3`. The `906` task walked `894` to `897`, from where the `902` task left
the yaw, and the `910` task never ran. The frame stands on yaw `894` over TR z
`4923` and reads `.9991`, against `.619` on the arming pass's origin `897`.
Grade `disassembly` for the tasks, `capture` for the still.

## A wipe's hold turns with the sequencer's counter

From the end signal on, the sequencer steps the yaw counter `ctx[+0x6DA]`
itself, `max(1, step >> 1)` a pass (`0x8004E728..0x8004E758`), and the results
frame's tail re-arms case 6 on its pose seat every pass
(`0x8004FC80..0x8004FC90`). A wipe's pose seat is the killing monster, which
takes the in-fight arm, yaw `counter - heading`. So once the results table's own
sweep has landed, each pass arms a table one counter step wide, the walker
closes it inside the pass, and the RAM reads a live yaw on its endpoint with the
increment still set. Such a table holds no gap to walk back, but the frame a
pass older stood one counter step short of it
(`camera_align::results_counter_yaw_drift`).

`battle_jou_party_wipe_hold_retail` holds yaw `544` on the table `(1, 544)`
under counter `2044` at step `2`, and its frame stands on `542`: a sweep of the
seated yaw reads `.676` / `.788` / `.922` / `.9999` / `.774` at `539` to `543`,
against `.683` on the RAM's `544`. Grade `disassembly` for the counter step and
the re-arm, `capture` for the sweep.

## Each pass on its own step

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

## The step bytes confirm a clamp too

The frame driver stores the step it
read off the newest entry in `0x1F800393` and copies it to `0x1F800392` only
after the frame's `VSync` (`0x80017170..0x800171D8`), so where the state holds
the scratchpad and both bytes read the `4` a clamp names, the newest entry was
a long frame, not a raw `700`, and the passes take their own steps whatever the
floor says (`frame_step::with_step_bytes`, read around the battle observables
in `read_retail`). The floor is the weaker witness on such histories: on the
library's clamped battle states under bytes `4` / `4` it fits `1`, `2` or `3`
about as often as `4`. Bytes that disagree name a state saved inside that
`VSync` wait, whose newest entry is the pass to come, and the pass the RAM
holds ran the step the wait byte `0x1F800392` still reads: where the history
less the newest entry reads that byte, the two passes on screen take its two
newest steps. `battle_map01_lippian_kiss_of_death_mid_cast` (bytes `2` / `4`,
one clamp) shows it: its record-0 ground grid stands one step-`2` pass of
the module shot behind the RAM's pose, and on step-`2` passes the displayed
camera reads exact `.564` to `.9998` (on the rung's `3` it stood yaw `2` and
TR z `55` off). The wait byte outranks the floor: the walker read that step
when the RAM's pass ran, so a floor that fits the clamp's `4` does not move it.
`battle_uru2_nurga_heal_mid_cast` (bytes `2` / `4`, a floor fitting `4`) holds
walker tasks two vsyncs apart with endpoints two counter units apart, the
drift of step `2`; on step-`2` passes its chain names yaw `228` over TR
`(1274, 4843)` and the frame reads `.9994`, against `.649` on the floor's
`4, 2`.
`battle_jou_party_vahn_chain_late` walks back two step-`4` passes this way,
yaw `3203` where the history's rung put `3198`;
`battle_tunnelb_nova_scythe_wind_mid_cast` `1.000`,
`battle_jou_nova_v3_scythe_wind_mid_cast` `1.000`.

The retake behind a monster's action takes the bytes' step too
(`retake_lag_vsyncs`, `RetailBattle::display_lag`: the replay's retake
`LEGAIA_CAPTURE_DISPLAY_LAG`, the displayed phase gate, the dimmed ambient
base). Split consumer by consumer on the clamped states, that lag is the only
reader that moves a monster cast:
`battle_noaru_songi_genocidal_cannon_mid_cast` `1.000` and
`battle_jou_aluru_v3_aluru_cannon_mid_cast` `1.000` (ambient base
`112` to `128`) on a retake of eight vsyncs. The stored frame step, the popup, spirit and
HUD-glide lags, the fade lags and the camera's own step readers move nothing
above `.002` either way. Where the bodies' rings name the passes, the lag is
theirs ([below](#the-bodies-name-the-passes)).

The battle half still keeps the history's rung in `frame_step` itself, and
not for want of a step: everything else that reads it measured both ways.
Taking the bytes' `4` there lifts monster casts
(`battle_noaru_songi_genocidal_cannon_mid_cast` `1.000`,
`battle_jou_aluru_v3_aluru_cannon_mid_cast` `1.000`, the stage
ambient base `112` to `128`) and drops party strikes, whose hit-spark parts
walk back by the display lag (`battle_vahn_tri_somersault_super` `.977` to
`.969`, `battle_jou_cort_181_strike` `.963` to `.961`). The rule
that once parted `nivora_duel_pre_megaton_press` (`1.000` to `.958`) moved no
pass step: its passes are step `4` both ways, but the walk-back takes the
shots' divisor `0xC` only for steps that differ from `frame_step`'s rung, and
with the rung at `4` it fell back on the largest increment's estimate, `7`
for a yaw increment of `2` with `5` to go, walking the yaw back `28` where
retail's frame stands `16` back.

The confirmed steps (`display_pass_steps`) also take back the idle clip
cursors pass by pass and seat the retired glides. The glides still in flight
and the slot-B part seeds take the history's per-pass steps unconfirmed
(`pass_steps`): a glide record steps by its pass's own step, and
`zeto_call_wave_mid_cast`'s message bar shows it - elapsed `11` in the RAM,
`7` in the older table (the bar's frame top at `y = 208`), `3` on screen
(`y = 219`), where twice the history's step-`3` word would seat `5`.

## The bodies name the passes

The anim tick keeps each body's cursor in a ring
of one slot a pass (`+0x17A`), and a pass moves it `(step * speed * rate) >> 1`
(the entry's `+0x78`, the body's `+0x21D`). Slot `k` less slot `k + 1` is
therefore the step of that pass, whatever the duration history says: it stores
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
than its increment says on those passes. On the first the walker tasks say why:
[the pass before the RAM's ran step `3`](#an-older-pass-on-a-longer-step-than-the-history-keeps).

## Module shots and the endpoint test

A cast's module shot is not held back by the walk-back but by its framing.
`gimard_burning_attack`'s floor follows its tween table (the older table
fits a step-`4` walk-back to `0.73` px against `3.34` px for the live pose),
yet aligning the child to the displayed pose changes nothing: the replay's
camera arms a different endpoint (yaw `3137` against retail's ease toward
`3582`), and `align_glide_origin` takes retail's live value only on
components whose endpoints agree.

The endpoints the alignment tests against are the RAM's, the gate tick's.
On a retaken frame the framing the engine's camera arms is two game frames
older and can stand a step short of them: case 6 on a caster drifts with the
yaw counter (`+max(1, 4 * frame_step / 3)` a pass) and with a `0x6F` depth
ramp. Tested on the retake tick, those components read as a different
framing and kept the engine's own pose. So the first run writes the framing
its camera armed on the gate tick into the `<shot>.retake` note beside the
tick, the parent hands it to the re-run (`LEGAIA_BATTLE_CAM_GATE_TARGET`),
and a pitch, yaw or eye component the retake's own framing misses but the
gate's meets is tested on the gate's (`retake_align_target`); the retake
then draws the displayed pose. The focus keeps the retake's framing: it is a
midpoint of the body pairs the retake draws, not a clock, and tested on the
gate's it framed `battle_vahn_tri_somersault_super` off its bodies. `zora_glare_petrify_pre` is the
case: at the retake its framing reads yaw `2914` and TR z `4761` against the
RAM's `2919` / `4608`, so yaw and depth stayed on the engine's `2913` /
`4865` where retail's display shows `2897` / `4910`. Vahn stands a few
hundred units in front of the focus, and those 16 yaw units moved him some
20 px across the frame while the backdrop held still.

A `DoneHold` takes it only where the engine's glide heads for retail's
framing on every component (`BattleCamera::glide_endpoint_matches`,
`LEGAIA_BATTLE_CAM_ALIGN_DISPLAYED`): the glide then walks retail's own step
table, so the displayed pose is one it passes through. Where a pushed target
moves the endpoint, the walk back mixes the displayed instant in the agreeing
components with the engine's own in the rest, and the RAM's pose stays.
`zora_glare_petrify_post` (case 6 on the caster, every endpoint exact) reads
`.862` on the RAM's pose and `.996` on the displayed one: the near
petrified Vahn swings across the frame's edge between the two.
`noa_levelup_fight_pre`'s case 8 frames a target the replay pushed elsewhere
and keeps the RAM's pose.

## The walk back stops at the pass that armed the table

The walk back stops at the pass that armed the table: before it the camera
walked the previous framing's table, which the RAM no longer holds
(`tween_passes_back`). The action seed `0x0C` arms case 6 on the yaw
counter's `0x800` rung (`jal 0x801D5854` at `0x801E2D50`), then stores state
`0x14` and the `0x200` rung (`0x801E2F20`). Every later pass drifts the
counter in the prologue before `0x14` re-arms, so a capture reading `0x14`
with the counter still on `0x200` is the walker pass right after the seed's
arm. The `super_queue_replace_*` captures are that pass: yaw `3205` walking to
`4062`, the `0x800` rung's endpoint. Walked back both passes along the seed's
table the eye stood at depth `1965`, closer than any pose the seed's ease
passed through; one pass back it stands at `2457`, and the frames read `.656`
to `.744`.

## A walk-in body across arm 0

A walk-in body's walk that began inside the display lag crosses two such
arms. The walk-in bodies store the yaw counter's `0x200` rung on arm 0 and
frame case 6 there on a style arm 0 rolls (`ctx[+0xD] = rand() % 4`), where
every later `0x70` pass stores `1` and frames half a turn round
([cast-module](../../subsystems/cast-module/camera-capture-band-arms.md#capture-walk-in-bodies)). A
capture whose counter stands within a rung of `0x200` is one pass past arm 0,
so its frame on screen was drawn on the band entry's table: the walk back
undoes the RAM's pass exactly, then runs on along the half-turned table where
arm 0's may have framed the other side. `tunnelc_xain_pre_bloody_horns`'s film
shows it. The pass its twin still holds (yaw `2991`, counter `514`) re-armed
toward `3661`, arm 0's pass (counter `512`) toward `1612` (style `0`, `0x200`
less the heading `2996`), and the frame on screen stood at `3105` on the
`0x6F` table, where the module's once-built walk back read `2719`.

That frame is the re-arm law's across arm 0. Arm 0 (`0x801F71D0..0x801F72E8`)
turns the caster onto the victim's body pair and arms case 6 on the caster's
pair before the pass's root motion moves it, so its endpoint is the caster's
ring slot `2`, the yaw `0x200` less the heading off that slot, and the style's
pitch and TR y. Undoing the RAM's pass on its own increments and arm 0's on
`ceil(gap / 0xC)` to those endpoints lands on the film's `3105` exactly, once
per style arm 0 may have rolled (`camera_align::walk_entry_poses`). The RAM does
not say which style, and the half turn or the `0x80` of pitch part the four
by far more than the replay misses by, so the image child, which keeps its own
replay set out from retail's cast start (below), stands on the candidate
nearest its own pose, the ghost bits read on it as well
(`RetailBattle::walk_entry_displayed`, `LEGAIA_BATTLE_CAM_WALK_ENTRY`,
`camera_align::pick_walk_entry`). The twin's own pose reads pitch `16`, yaw
`3095`, so arm 0 rolled a tilted style there (pitch `12`, TR y `1250`), and the
replay's focus stood `76` units of x short of the walk back's, which is where
Xain stood off retail's in its frame.

## The latch the tint pass read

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
`battle_jou_aluru_v3_aluru_cannon_mid_cast` (weight `512`, lag `8`) reads
`1.000` with the latch up and lost a tenth of its frame read down.

`battle_tunnelb_mush_mush_strike` holds the latch up over weight `0`. Its RAM
gives Gala (seat 2, view depth `6260`, radius `640`) the plain arm's node words
`0x04808080` / `0x500`; her flat packets on screen, solved texel by texel
against the state's VRAM, take far colour about `0x68` at weight about `0x540`,
the depth-cue arm's `128 * 320 / 391` at `3 * (2 * 391 - 320)`. Seated, the
still reads `.9996`, and five more strike and cast stills with a young weight
move up with it, none down (`battle_nilboa_aluru_v2_aluru_cannon_mid_cast`
`.9997`, `battle_chitei2_kemaro_lv2_strike` `.9968`). A harness seat: the
engine's own latch rises on retail's pass, and the still is drawn from the RAM's.

The commit that raised the latch also dimmed the bystanders. `FUN_8004E13C`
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
`.997`; with both lowered it reads `1.000`, `.9982` of its pixels identical.

## The cast's own start

A mid-cast RAM does not hold the camera its cast set
out from, and the band entry's ease (`0x28` to `0x6F`, re-armed every pass on
`ceil(gap / 0xC)`) still carries that start a dozen passes on. A harvest run
with `LEGAIA_SAVE_PRE` keeps the same run's state at the acting seat's `0x0A`,
and the mid-cast scenario names it as its `cast_start_source`. The corpus reads
that state's camera (`RetailObs::seat_cast_start`, the report's
`cast_start_source` detail), and the image child stands its camera on it the
first tick the caster sits in `0x0A` (`LEGAIA_BATTLE_CAM_START`). From
`tunnelc_xain_pre_bloody_horns` the engine's cast film holds retail's camera to
the unit through `0x6E`, `0x6F` and the walk's first passes, and
`battle_tunnelc_xain_bloody_horns_2_mid_cast` reads `1.000`. The other
paired stills (the enemy corpus's `*_pre_*` states beside their mid-casts)
stand on the walk back's pose at the gate, so the seat moves none of them.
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
and the still kept the walk back (`.854`); set out from the twin's cast start it
kept its own replay's pose and read `.913`, Noa solid there: she stood `4` units
outside the pass's radius on the replay's focus, and `69` inside it on the walk
back's, where retail's frame ghosts her
([battle-actor-rendering](../../subsystems/battle-actor-rendering.md#the-near-camera-ghost-pass-fun_8004dc68)).
On the walk back across arm 0 both stills read `1.000` (`.926` before on the twin),
each on a plain or a tilted even style. The twin's cast start is a stand-in for
the earlier still's own history, a harness seat; the pose is the RAM's.
