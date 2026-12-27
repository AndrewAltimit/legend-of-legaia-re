# The displayed frame: casters, strikes and shots

Part of the [retail comparison corpus](../retail-compare.md): how the image child finds the pose
that the frame on screen showed, for casts, strikes and camera shots that moved between that frame
and the RAM. Read [the displayed frame](displayed-frame.md) first.

The frame on screen is two battle passes older than the RAM of the same state. The *image child*,
the process that draws the engine's frame, therefore walks the RAM's pose back over those passes.
A pass adds an increment to each camera component, and a state that arms its shot again on every
pass also moves the endpoint. The sections below say, for each kind of capture, what moved
and where the RAM still records it. All of these adjustments are made by the harness and
not by the engine.

| Capture | What has to be walked back | Section |
|---|---|---|
| Monster's cast | heading and position of caster and target | [Casters and targets](#casters-and-targets) |
| Strike loop `0x1E` | focus, yaw, the attacker's heading | [Monster strikes](#camera-pose-of-a-monsters-strike), [party strikes](#camera-pose-of-a-party-strike) |
| State that arms case 6 on every pass | yaw, by the counter's drift | [Case-6 framing](#yaw-of-a-case-6-framing) |
| Module arm that drifts the camera | the whole pose | [Shots re-armed every pass](#shots-re-armed-every-pass) |
| Capture band `0x70` | the tick of the retake | [Capture-band retakes](#capture-band-retakes) |
| First passes of `0x2B` | the framing before the shot | [Shots armed after the displayed frame](#shots-armed-after-the-displayed-frame) |

## Casters and targets

<a id="a-casters-heading-on-a-cast-on-itself"></a>

### Caster heading on a self-targeted cast

The cast begin skips its facing store for a self target (`beq v0,t2` at `0x801E4350`). A monster
that casts on itself keeps the heading that its last turn left, and its module frames from it. The
seed puts the caster on the capture's heading (`RetailBattle::seeded_facing`). Example:
`battle_nilboa_neo_grude_power_up_mid_cast` has heading `0` on the Power Up shot's yaw
`0x800 - facing`, where the replay's heading is `2048` and the shot is from the opposite side.

<a id="a-casts-target-keeps-the-heading-its-last-turn-left"></a>

### Target heading during a cast

The cast begin turns only the acting seat (`0x801E4334..0x801E43A4` stores `actor[+0x46]`
of the caster and nothing for its target). A replayed cast is dispatched at the fight's
first prompt,
where every monster still stands on its seat's `0x800`. The seed therefore puts the target on
the capture's heading, as it does for a bystander, while the target is still idle in the
RAM (clip `0`), that is, until the cast reaches it (`RetailBattle::seeded_facing`). The
caster keeps the replay's heading, because the cast writes it. A target that is already on
a reaction clip also keeps the replay's heading.

| State | Gobu Gobu's heading, left by its own strike at Vahn | `exact` | With the monster on `0x800` |
|---|---|---|---|
| `flute_lippian_midcast` | `2138` | `.9995` | `.9357` |
| `flute_spikefish_midcast` | `2136` | `.9996` | `.9302` |

<a id="a-caster-held-on-its-ground-through-the-cast"></a>

### Caster position during a cast

A monster's magic cast spawns its effects from its clip's effect script at the caster's live pair,
rotated by its heading, and nothing in the magic band moves a monster caster. The replay's earlier
rounds can leave it elsewhere. The image child therefore puts the acting monster on the
capture's ground from cast begin `0x28` through the pre-cast wait `0x29`
(`ground_snap::hold_cast_caster`), and not only at the captured phase. Example:
`battle_retona_viguro_lv2_thunder_break_mid_cast` had seeded Thunder Break's two masters from
`(-509, 1099)` against retail's caster at `(-434, 874)`.

Only the capture's own caster is held, and only on a capture of a monster's magic cast. 
When the position was held through every monster cast of the replayed fight, a strike
capture's fight differed from the headless seed's and the strike never reached its phase
(`battle_rugi_barra_strike`).
`battle_rugi_slippery_poisonous_breath_mid_cast` scores `1.000`.

<a id="a-monsters-strike-stands-on-the-walked-back-pose"></a>

## Camera pose of a monster's strike

The image child's alignment uses retail's live pose only for the components whose endpoint
matches the replay's framing. In a monster's strike loop the replay's case 7 reads the body
pairs one pass later than retail did when it built its table, so the focus differs by a few
steps and stays the engine's. Example: `battle_korb2_aluru_strike`'s endpoint `(54, 60)` is
the midpoint on
the attacker's body at `(131, 146)`, and the RAM's body reads `(176, 173)`.

`0x1E` arms case 7 on every pass, so the walk back along the table gives retail's own pose,
and the child uses it (`RetailBattle::stand_on_displayed_pose`,
`LEGAIA_BATTLE_CAM_STAND_DISPLAYED`).
The camera channel is still computed from the camera law. This is not a general rule. On
every other battle state, using the walked-back pose scores lower
(`cort_evolved_final_crisis_mid_cast` `1.000` to `.344`,
`battle_rugi_barra_windcutter_mid_cast` `.861` to `.543`), because the table of a shot
armed once does not describe the passes before it.

<a id="a-party-strike-stands-on-the-walked-back-pose-too"></a>

## Camera pose of a party strike

`0x1E` arms case 7 on every pass for a party member's strike too, so its strike-loop
captures use the walked-back pose as well. When only the agreeing endpoints were aligned,
the replay's glide started from its own history: `battle_jou_party_gala_chain_mid` drew its
frame at yaw `2897`, where retail's was at `2972`. Retail films of the strike
(`cast-sequence.py --physical --retail-only` from the
matching `_open` or `_mid` state, which replays to the later capture) put the displayed frame two
passes back:

| State | `image` on the film's pose two passes back | One pass back |
|---|---|---|
| `battle_jou_party_gala_chain_mid` | `.992` | `.821` |
| `battle_garmel_party_noa_lizard_tail_mid` | `.996` | `.788` |
| `battle_ropeway_party_gala_flying_knee_late` | `.985` | `.818` |

### Endpoints that move

The walk back chases the endpoint that each earlier pass armed, and in a party strike both halves
of it move (`walker_end_shift`'s party arm, `party_strike_end_shift`).

- **Focus.** Case 7 focuses the midpoint of the attacker's and the target's body pairs. The
  swing's root motion moves the attacker and the hits knock back the target, so each pass's
  midpoint is computed from both actors' rings (position slot, cursor slot and clip record,
  decoded as
  `framing_body` does). Gala's chain endpoint z was `19`, `-10` and `-36` on the RAM's pass
  and the two before it.
- **Yaw.** Case 7's yaw is `ctx[+0x6DA] + 0x900 - heading`, plus half a turn for an odd
  style `ctx[+0xD]`. It is armed before the pass turns the attacker again, so the heading
  that was used is the one in the table (Gala `129` under a stored `157`). The one before
  it is rebuilt
  from the rings as the bearing from the attacker's live pair onto the target's body pair, on
  whichever slot pairing rebuilds both of those headings. Across a target clip commit inside those
  slots the rebuild is not used, because a hit reaction turns the target and the rings keep no
  heading; the pass takes the counter's drift alone.
- **Gap that changes side.** An endpoint that turned past the pose (the attacker crossing the yaw
  it frames) was chased from the other side. The walk back then steps the other way and does not
  stop.

The headless camera channel uses the same information. If the harness sets the attacker to
the heading that its pass stored, it subtracts the strike's turn, as given by the RAM
(`RetailBattle::strike_arm_turn`), from the probe's yaw
(`ground_snap::strike_heading_target`). The channel then compares the counter and the law
without a tolerance of eight units.

### Heading across a hit reaction

The RAM does not hold the heading on the pass where a target's hit reaction turned it: the
target's ring slot from before the turn decodes by the new heading. An earlier state of the same
strike still has the old one. The scenario gives that state as its `strike_source`, and the
walk back decodes the slot with the source's heading if the source has the target on the
same clip record (`retail_compare_battle::with_earlier_headings`).

Example: from `battle_ropeway_party_gala_flying_knee_mid` the late capture's slot-`3` target pose
decodes to `(28, -21)`, the retail film's, where the RAM's heading put it at `(24, -14)`. 
The walk back gives yaw `2149` (`2143` before); retail's frame was at `2152`.

The remaining three units come from the attacker's side of the same store. Several ring pairings
rebuild both the heading that the RAM's pass stored and the one that its arm read. The arm's
heading is the table's own, while the stored one depends on where in the pass the state was
saved, so a pairing is ranked on the arm's heading first. Here `(1, 1)` rebuilds the arm's
`807` (the
store `4` off) and reads the film's `822` two passes back. The first pairing within the slack,
`(0, 1)`, is `2` off each and reads `819`.

The source is named by hand where a film confirms it, because a target can turn between two states
without a clip commit. From `battle_garmel_party_noa_lizard_tail_open` the
`battle_garmel_party_noa_lizard_tail_mid` walk back turns `73` units (`.983` to `.879`). The
source also does not settle the pass steps where the history and the floor disagree
(`battle_jou_party_vahn_chain_late`: steps read `3, 3`, the film ran `4, 3`, yaw `3198` against
`3206`).

<a id="a-shot-whose-endpoint-walks-with-the-clip"></a>

## Shot endpoint on the anim cursor

The magic band's case `0xA` re-arms on the anim cursor, so its yaw endpoint moved on the passes
that the table no longer holds. `clip_clock_end_shift` reads that move off the cursor ring when
the RAM's endpoint fits the case's law, and the walk back runs against it
(`displayed_cam_live_steps`'s `end_shift`). This only reads the capture and changes no game
state.

<a id="a-case-6-framings-yaw-walks-with-the-counter"></a>

## Yaw of a case-6 framing

### Counter drift

Some states arm case 6 before anything else on every pass: `0x14..=0x19`, `0x32`, `0x37`,
`0x3C..=0x40`, `0x46`, `0x47` (`0x3E` at `0x801E3E14`). They aim the yaw at `ctx[+0x6DA] -
facing`, plus half a turn for an odd style. The action state machine's prologue
drifts that counter by `step * 4 / 3` (at least `1`) on every pass ahead of the arm
(`0x801E29E4..0x801E2A24`, skipped under camera option `2`).

On each earlier pass the endpoint was therefore short of the RAM's by the drift of the
later passes. The walk back removes those drifts pass by pass (`case6_counter_yaw_drift`)
if the RAM's yaw endpoint follows that law for the seat or its target. Evidence grade:
`disassembly`.

Example: in `battle_taiku_topaz_hyper_heal_mid_cast` the RAM arms `4042` on counter `2093` at step
`4`, so the passes behind it chased `4037` and `4033`, and the ghost pose is at yaw `3878`
(`3869` on the RAM's endpoint). The near-camera test there puts Vahn `1293` from the test point
against a radius of `1299`, and retail draws him as the ghost. With the RAM's endpoint he
is `1300` away, one unit outside the radius.

### Monster strikes

The strike loop `0x1E` re-arms case 7 every pass (`li a1,0x7` at `0x801E36EC`) on the same
counter, yaw `ctx[+0x6DA] + 0x900 - heading`, so a monster's strike walks back against the drift
as well. The arm reads the heading that the pass before stored, and the pass then turns the
attacker again (`0x801E371C`). The RAM's heading is therefore a few units off the one that
the endpoint subtracted (`0..=5` on the library's first swings; the law is accepted within
`8`).

On a first swing the sweep onto the two-shot is still fast, and the drift decides on which of the
oldest pass's two exact roots the frame stood:

| State | Yaw | `image` |
|---|---|---|
| `battle_dohaty_dohati_strike` | `2620`, where the RAM's endpoint alone gave `2617`; a sweep of the displayed yaw scores best on `2620` | `1.000` |
| `battle_noaru_slippery_v2_strike` | `705` to `708` | `.999` |

Over the battle states twenty stills score higher and six lower, by at most `.003`
(`battle_korb2_kemaro_strike`, `battle_retockin_skull_knight_strike`), net `+.036`. A walker whose
turn `walk_heading` reads, and a party seat (`party_strike_end_shift`), include the drift
in their own shift, so this rule leaves them out. Evidence grade: `disassembly` for the
law, `capture` for the roots.

### The turn on top of the drift

For a monster the turn is left out, because it cannot be rebuilt from the rings. The store
is the same for both sides: `0x801E36F0..0x801E371C` takes the bearing from the target's
body pair to the attacker's live pair, `+ 0x800`, on every pass of `0x1E`, and the approach
poll's
(`0x801E3568..0x801E3588`) from the target's live pair. On the library's first monster swings the
rings rebuild the two headings that the RAM holds (the arm's, off the table, and the stored one)
to within two units on slots `2` and `1`.

Taken one slot further, for the heading that the oldest pass's arm read, neither law predicts the
yaw of the displayed frame:

| State | Best endpoint shift in a sweep | Body-pair rebuild | Live-pair rebuild |
|---|---|---|---|
| `battle_vozz_mushrin_strike` | `-16..-8` | `+30` | `+62` |
| `battle_stone_zenoir_v2_strike` | `-12..-8` | `+4` | `+30` |
| `battle_map02_wolf_strike` | `0..8` | `+0` | `+39` |

Slot `3` there is the walk's record, up to `92` units from slot `2`, and so not the live pair from
which the arrival pass took its bearing. Applied as a party seat's turn is, the rebuild costs the
strike set `.16` net (`.085` of it on `battle_vozz_mushrin_strike`). Evidence grade: `disassembly`
for the store, `capture` for the sweeps.

The two states that read lowest disagree on which pass turned, so no single law over the rings
fits both:

- `battle_kor_shade_strike` (a second swing, `ctx[+0x15] = 2`) walks back to yaw `2539`, and a
  sweep scores `1.000` on `2547..2549`. Under the walker's re-arm law that means an
  endpoint `25..30` lower on the pass before the RAM's, and a heading near `2190`, where
  the RAM's arm read `2165`. Over every ring slot the body-pair store gives `2157..2165`
  and the live-pair store `2181..2185`. The latter gives the two roots `2545` / `2548`.
- `battle_vozz_mushrin_strike` needs no turn on that arm: its sweep reads best on the upper root
  of the RAM's own heading.

The walker tasks give both frames without the heading ([the walker
tasks](displayed-frame.md#the-walker-tasks-name-the-root)). `battle_kor_shade_strike`'s pass
before the RAM's ran a task that left the yaw at `2098` and set out from `2548`, and
`battle_vozz_mushrin_strike`'s set out from `700` (both `1.000`). Evidence grade: `capture`.

### Second root of the oldest pass

The strike loop re-arms case 7 on the walker's re-arm law every pass, as the magic band re-arms
case `0xA`. The second root of its oldest pass is therefore given to the image child too
(`displayed_cam_live_alt`), and the child uses it only if its own forward replay reaches it
(`pick_displayed_roots`). If the walker tasks form a chain, they give the root and the
child gets no second one.

The replay of a strike rarely follows retail's sweep. The upper root of
`battle_vozz_mushrin_strike` is yaw `700`, where a sweep scores best, but at the gate its
replay is `33` units off the RAM's yaw and matches neither root. The replay of
`battle_stone_zenoir_v2_strike` (`705`) is three hundred units off both.
`battle_nilboa_aluru_v2_strike` takes the upper pitch (`24` to `26`, `image` `.991`), and
no other state changes.

### Heading of the attacker's body

The walker tasks give the body's heading as well, because each endpoint includes the
heading that the pass before it drew ([the striker's
heading](displayed-frame-floor.md#the-strikers-heading)). The ring laws below apply if a
turn is too wide to come from the loop.

#### First passes of a strike loop

With the stream cursor `ctx[+0x15]` still `0`, the frame two passes back can be one whose
clip-record slot still has the monster's walk entry. That pass ran the approach, which
takes its bearing from the target's live pair. The RAM's heading comes from the loop, which
uses the target's body pair. The
image child puts the attacker on the approach's bearing over position-ring slot `3`
(`ram_read::displayed_walk_heading`, the displayed seat's facing). A later swing's walk entry is
the strike's own (Frog's hop, `ctx[+0x15] = 2`) and keeps the RAM's heading. Evidence grade:
`disassembly` for the laws, `capture` for the slot.

| State | Result |
|---|---|
| `battle_noaru_songi_strike` | Songi has `2269`, from Gala's body pair `(9, -33)`, and was drawn at `2298`, from his live pair `(0, 0)` |
| `battle_garmel_vera_v2_strike`, `battle_garmel_zeto_strike`, `battle_jou_mad_golem_forced_strike`, `battle_map02_death_wings_strike` | `1.000` |

#### Casts that walk the caster in

A module cast that walks its caster in has the same two laws a pass earlier. The cast-begin store
faces the caster on its target's live pair (`0x801E4334..0x801E43A4`), and the walking arms turn
it every pass on the target's body pair ahead of their step (PROT 0952's arms 0 and 1,
`0x801F7240..0x801F7260` and `0x801F735C..0x801F7380`). A capture saved two passes into the walk
shows the frame before arm 0's first pass, with the caster still on its starting pair. The
position ring's displayed slot and the one before it have the same pair, and the live slot
has another. There the image child puts the caster on the cast-begin bearing over the
displayed slot
(`ram_read::displayed_cast_begin_heading`).

A PCSX-Redux write watch from `tunnelc_xain_pre_bloody_horns` gives the order: `0x801E43A4` stores
`3010` (Xain at `(594, 202)`, Gala live at `(-766, 71)`), arm 0 stores `2996` twenty vsyncs later
and steps him to `(550, 196)`, and arm 1 holds `2996..3006` along the walk. Evidence grade:
`disassembly` for the laws, `capture` for the order.

<a id="a-shot-that-re-aims-every-pass"></a>

## Shots re-armed every pass

The alignment changes only the components whose endpoint matches the replay's framing. That
works for a shot armed once. A shot that is armed again every pass reads its inputs at
different times, so no component matches and the child would stay on the replay's pose. For
these captures the child always uses the walked-back pose
(`RetailBattle::stand_on_displayed_pose`,
`LEGAIA_BATTLE_CAM_STAND_DISPLAYED`):

- The strike loop, a monster's or a party seat's.
- Scythe Wind's arms `3..=5`.
- Terror Scream's arms `1..=4` (PROT 0955). Each moves the live camera every pass by
  writing the eye words directly, past the table's endpoint
  ([cast-module](../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0955-terror-scream)).
  Arm 1 drifts pitch, TR y and TR z for Terror Face (`0x7F`) and pitch, yaw and TR y for the other
  casters. Arms 2 to 4 drift TR z (`+= 2 * step * scalar` into `0x800840C0`,
  `0x801F7C0C..0x801F7C4C`). `battle_taiku_terror_face_terror_scream_mid_cast` scores `.609` on the
  agreeing components and `.9999` on the displayed pose.
- A walk-in body whose displayed pass can still be found from the walker tasks
  (`RetailBattle::walk_entry_chained`). Its walk began inside the display lag ([a walk-in
  body](displayed-frame.md#a-walk-in-body-across-arm-0)), and the chain walks back across
  the table that the band entry left, which is gone from the RAM's own table.
  `LEGAIA_BATTLE_CAM_OWN_DISPLAYED` stays off. `battle_tunnelc_xain_bloody_horns_mid_cast`
  scores
  `.764` on the replay's pose and `.916` on the chain's (yaw `3100`, TR z `5030`); the
  similar capture `_2` scores `.792` and `.914`.

<a id="a-capture-band-retake-counts-from-the-rams-pass"></a>

## Capture-band retakes

### Tick of the retake

A monster's capture on the capture band's module tick (`0x70`) gates on the module's countdown
(`SpanGate::CaptureFade`), which can open one pass after the replay pass whose parts match
the RAM's. A retake counted back from the gate is then one pass too late.

The parent gives the child the RAM's live module parts as `(record, wait)`
(`RetailBattle::part_ages`, `LEGAIA_CAPTURE_PART_AGES`). The child records the latest run
of ticks on which its own parts had the same values. When the gate opens on that run, or
within a pass after it, the child counts the lag back from the run's first tick. If the
parts never match the RAM's, the capture keeps the gate tick
(`cort_evolved_ultra_charge_mid_cast`, where the replay times the rings differently).

Example: `battle_nilboa_neo_grude_power_up_mid_cast`'s emitter `0x801F81B8` and its three rings
`0x801F81D0` read waits `88` / `24`, `120`, `216` in the RAM and on child ticks `989..992`. The
countdown's gate opens on `992`, where the next pass has run.

### Frame step of the image child

A monster's `0x70` capture past arm 0, with the module's parts live and the fifteen or sixteen
newest passes on one other step, runs the image child on that step
(`RetailBattle::image_frame_step_seed`). With the [mid-walk
seat](../../subsystems/move-vm.md#a-part-seated-during-the-walk) a part gets its first tick
on the pass that creates it, and with the child's default step of `2` that pass is half as
long as retail's. Ultra Charge's rings were `16` off the RAM's wait phase until the child
ran with retail's `4`.

The headless seed keeps the default step, because with the seeded step its camera scored
only `.998`. An arm-0 capture keeps the default too, because the seeded step changed the
camera on twenty frames.

<a id="a-shot-armed-after-the-displayed-frame"></a>

## Shots armed after the displayed frame

The magic band's shot arms on the first `0x2B` pass
([battle-action](../../subsystems/battle-action.md#the-cast-effect-drivers-camera-script)). A
monster's cast captured two passes into `0x2B` therefore displays the case-6 framing that
the shot replaced. The gate's case 7 or `0xE` is a different framing and not a later point
of the same one.

The child's first run checks when its camera armed the shot on which it stands
(`BattleCamera::spell_shot_armed_at`). On a monster's magic-band clip age
(`RetailBattle::retake_on_shot_only`, `LEGAIA_CAPTURE_RETAKE_SHOT`) it retakes when that shot was
armed after the retake's tick. The state rule does not reject the tick, although two passes
back from a step-`4` capture is the commit pass, which reads `0x2A`.

What the retake frames depends on the shot. A shot still walking (the group breaths' six-frame
case 9) leaves retail's table in the RAM, so the retake uses the pose walked back along it
(`BattleCamera::stand_on_pose`). A one-frame shot finishes on the pass that arms it and
keeps no data of the framing before it, so the frame on screen is the [case-6
walk](#case-6-walk-under-a-one-frame-shot).

### Frame step through the shot's start

The drive runs the capture's own step through `0x2A` and `0x2B` (`RetailBattle::frame_step_seed`),
since the gate is an accumulator. On the engine's default step, accumulator `48` comes one
pass later than after retail's three step-`3` passes, the clip's cursor reads `32` instead
of retail's `36`, and the frame two passes back already shows the new shot.

The step can rise inside `0x2B`. A pass runs with the step that the frames before it left
in the ring ([the frame
step](../../subsystems/battle-stage-camera/frame-cost-lead-in.md#a-pass-runs-on-the-step-the-frames-before-it-left)).
The first `0x2B` pass draws the breath and arms the shot, but it still runs with the step
of the `0x29` frames. Only the passes after it get the longer step. The seed waits until
the accumulator has counted
the passes before the run (`RetailBattle::step_run_accum_hold`,
`BattleState::frame_step_seed_after_accum`, `LEGAIA_BATTLE_FRAME_STEP_AFTER_ACCUM`), and the
display lag takes the pass behind the run at the ordinary step (`drive_display_lag`).

The hold is taken only when the history's per-pass gains add up to the capture's accumulator
exactly, and only when the passes before the run ran at the replay's ordinary step, on which the
replay counts them. `battle_deene_ironman_jagged_earth_mid_cast` runs three step-`3` passes ahead
of its step-`4` run, and keeps the whole-state seed. The step is the one measured in
retail. The engine's own cost table has no entry for the breath.

Example: Caruban's Fire Breath on a full party (`battle_rugi_caruban_2_` /
`_3_fire_breath_mid_cast`) holds accumulator `64` over steps `2`, `3`, `3`; its ring reads `553`,
`550`, then `451` and older entries near `450`. With the step applied to all three passes,
the replay reached `72` in steps of `24`, and its displayed frame was one pass too far into
the shot.

| Seed | Camera yaw (retail `3493`) | `image` | `camera` |
|---|---|---|---|
| Over all three passes | `3521` | `.654` / `.687` | `.994` |
| With the hold | | `.929` / `.938` | `1.000` |

### Case-6 walk under a one-frame shot

On the second `0x2B` pass (accumulator `2 * 8 * step`) the display shows the `0x2A` terminator
pass. Its pose can be computed from what is still in the RAM
(`RetailBattle::retake_stale_walk_pose`):

- **Passes.** They are read from the frame history: the seed state `0x0C`, `0x28`, then
  `0x29` draining
  the `0x14` timer that `0x28` stores (`0x801E43C4`) by each pass's step to the pass that reads
  negative, then the terminator (`case6_walk_passes`). That is fourteen passes at step `2` and ten
  at step `3`.
- **Movement on an armed pass.** Each moves `ceil(gap / 0xC) * step`. The terminator arms
  nothing and moves by the increment before it (`case6_walk`).
- **Endpoints.** They are those of case 6: pitch `0`, TR y `0x500`, TR z the prescaled
  `ctx[+0x6D0]`, focus
  the caster.
- **Start.** The earlier actor's framing, or the prompt's far framing on a round's first actor
  (`walk_start`).

Over the recordings `retona_viguro_v2_pre_thunder_break` and
`noaru_slippery_v2_pre_poisonous_breath` this gives the pitch, TR y, TR z and focus of the
terminator row, and the engine's live walk matches the recording row by row. A low score on
such a frame therefore came from the harness and not from the port.

Two neighbouring passes need a variant:

- **Accumulator `0` in `0x2B`.** The RAM is that of the terminator pass, which stored
  `0x2B` and armed nothing. The tween table is the one that the `0x2A` pass before it
  armed, and both passes
  of the display lag moved `increment * step` on it, and not the growing steps of a
  re-armed walk (`chain_terminator_pass`, walked by `displayed_module_cam_live`). The table
  shows which: its
  largest increment is what an arm one pass earlier stores, and not what one on the RAM's pass
  would. `battle_garmel_zenoir_fire_claw_mid_cast` has yaw `3311` on increment `12` with `70` to
  go at step `3` (an arm there would store `9`). Its frame draws at yaw `3239`, TR z `5493`, where
  the re-arm walk had put `3209` / `5448`. The camera channel reads the RAM's pose and was `1.000`
  throughout.
- **One pass into `0x2B`.** The display shows the last pass of `0x29`, an armed pass, with
  the terminator still to come (`case6_walk_passes`'s `shot_passes`).
  `battle_kor_gaza_166_astral_wave_mid_cast` is that case. Its ring reads step `3` under a
  newest `4`, so the walk uses the ring's steps and not the newest one.

In the Astral Wave capture the earlier actor is party seat `1`'s Spirit on style `2` (pitch
`0x80`, TR y `0x400`). With the plain start the walk ends at pitch `0`, and retail's whole
3D layer is one pixel left of and two above the engine's, while the HUD matches (`.937`).

With the style-`2` start the walk reaches pitch `9`, TR y `1262`, and the frame scores
`.985` at yaw `438`. The shift does not come from the screen offset: the state's GTE has
`OFX = 160`, `OFY = 114`, and only `SetGeomOffset` writes them (no `ctc2` to registers `24`
/ `25` in any overlay or PROT entry).

### Inputs that are not in the RAM

Three inputs of the case-6 walk are lost by the time of the capture:

| Input | Why it is lost | What the walk uses |
|---|---|---|
| The actor before | `FUN_801DABA4` picks the highest key among ties by `rand()` and zeroes spent keys, so no battle order is left | The last party member to act on a Spirit (`gauge_actor`) |
| The style byte `ctx[+0xD]` of the earlier action | Overwritten | The plain style |
| The caster's old heading, on which the seed state arms the yaw | `0x28` has replaced it | A caster in its starting position; the yaw of a turning shot is still computed from the law (`retake_turning_yaw`) |

The walker tasks replace the inferred walk where the tasks that the pool still holds chain back
across the display lag ([the walker tasks](displayed-frame.md#the-walker-tasks-name-the-root)).
They give the displayed pose directly, and `retake_stale_walk_pose` returns it. The tasks
form a chain in every capture that once needed a style or yaw read from its own frame, so
no capture has a fitted value any more. The inferred walk was a few units off:

| State | Inferred walk | Chained tasks |
|---|---|---|
| `battle_retona_viguro_lv2_thunder_break_mid_cast` | pitch `2`, TR y `1270`, TR z `5226` | `5`, `1257`, `5187` |
| `battle_kor_gaza_166_astral_wave_mid_cast` | pitch `9`, TR z `5153`, focus `(48, 686)` | `6`, `5171`, `(43, 696)` |

Of the two hundred cast stills nine score higher and none lower. Besides the two above they
include Moldy Breath (`battle_jou_slippery_v3_moldy_breath_mid_cast`), Windcutter on Barra
and Boogie Pump (`1.000`)
and `battle_vozz_viguro_thunder_break_mid_cast` (`.9992`).

### Turning case-`0xE` shots

The yaw of a turning case `0xE` shot still shows the framing that it replaced. The case
turns the live yaw by `step * 4` on every pass (`0x801DCB18`), and the accumulator counts
its passes, so the RAM's yaw can be walked back to the case-6 yaw
(`RetailBattle::retake_turning_yaw`,
`LEGAIA_CAPTURE_RETAKE_YAW`). Retail's own recording of Aluru Cannon reads `629` on the pass
before the shot and `645` on its first. On a step-`4` capture the display is one more pass
older, one case-6 step away from that yaw.

For such a capture the RAM gives the whole pose (`RetailBattle::retake_turning_pose`,
`LEGAIA_CAPTURE_RETAKE_POSE`):

1. The shot moves every component to its endpoint in one frame, so the tween table's steps
   give the pose of the terminator pass before it.
2. That pass armed nothing and walked on the increment of the pass before it, the one that the
   display shows, which armed case 6 at `ceil(gap / 0xC)` and walked in the same pass. Both
   moves use the same increment, computed from the older gap, so that gap can be recovered
   (`stale_pass_gap`). Retail's recording walks TR z `4772`, `4808`, `4856` to `4915` on steps `3`
   and `4`.
3. The yaw's endpoint is the counter less the prologue's drift since that pass, minus the facing.
   The capture was saved inside the frame driver's wait, after the pass had stored its own
   step, so slot `k` of `recent_pass_steps` is the step of the pass `k - 1` back. Aluru
   Cannon's ring reads `4, 4, 4, 3`, and step `3` belongs to the armed pass. The recording
   shows this, and the pose scores highest with it.

The table's steps are unsigned, so each sign has to be chosen:

- Pitch and TR y take the sign nearer case 6's endpoint.
- For the focus, the sign follows from the bearing of the earlier actor this round that
  best fits the two focus steps, because case 6 starts from the framing of the action
  before. That sign is inference. A round's first
  action walks off the far framing and keeps the yaw-only retake.
- The sign of TR z is read from the frame. Case 6 can reach the shot's depth from either
  side, depending on the earlier framing, and the older ordering table drew the pass before
  the shot. Each sign's
  pass-before pose is scored against its floor quads (`camera_pool::older_ground_quads`, the same
  floor fit that confirms the step of an arrival's walk back). If no floor table has that
  pass, the walk is assumed to come from below (`RetailBattle::turning_tr_z_sign`).

The two Aluru Cannon captures differ in the sign of TR z:

| State | Direction | Evidence | `image` |
|---|---|---|---|
| `battle_korb2_aluru_cannon_mid_cast` | up, from a party Spirit's depth | older floor at TR z `4836` under the shot's `4915` | |
| `battle_jou_aluru_v3_aluru_cannon_mid_cast` | down, from a far framing: TR z `5036`, focus `(-578, 793)` | every corner of that floor within a pixel | `.993`; from below `.948`, with the eye about `450` units of depth too near the caster and the floor's texture on other pixels |

The walker tasks also give the answer for both captures, and the retake returns their pose
if they form a chain. The RAM's table is a cut (every increment is the whole gap, `d = 1`),
so it started where the case-6 task left the camera: korb2's yaw `3825` on increment `18`.
That task walked seven vsyncs from
where the task before it left the yaw (`3699`). Only `ceil(210 / 0xC) = 18` fits, so it walked the
pass that armed it and the `0x2A` terminator pass after it, which arms nothing
(`0x801E4774..0x801E479C`).

Both history entries read `0x2BC`, which is either the clamp or a raw `700`. The case-6
endpoint shows which of the two ran with step `4`. The task armed on `3909`, and the
counter less the
caster's heading now reads `3919`, two drifts of `5`. The terminator pass was therefore step `4`,
and the displayed frame is at yaw `3753`, focus x `496`. On jou the same walk reads yaw `15`.
Evidence grade: `disassembly` for the walk, `capture` for the drift.

### Gates within the lag of the band's entry

A monster's capture-band gate within the lag of the band's entry retakes in the same way
(`RetailBattle::retake_across_band_entry`, `LEGAIA_CAPTURE_RETAKE_ENTRY`). Its displayed frame is
the pass before the first arm spawned its parts. Example:
`battle_map01_lippian_kiss_of_death_mid_cast`'s gate frame draws PROT 0955's shell parts
around the caster, and retail's screen shows none of them.
