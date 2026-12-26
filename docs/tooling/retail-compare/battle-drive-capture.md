# Battle states: placing a capture inside a state

Part of the [retail comparison corpus](../retail-compare.md): the clocks that place a capture
inside one action state, captures that need special handling, and the open cases.

## Placing a capture inside a state

Every action-SM state lasts several frames. The drive reaches each state on its first tick,
while the retail save can be anywhere in it. A capture is therefore placed inside its state
by retail's own counters (`SpanGate`):

| Capture | Gate | Retail words it is placed by |
|---|---|---|
| Any action state | `SpanGate::Age` | close-up accumulator `ctx[+0x87C]` |
| Results sequence (past the end signal) | `SpanGate::Loading` / `Results` / `Exit` | `_DAT_8007BD2C`, `ctx[+0x6CE]`, `gp+0xA54` |
| Done band `0x51` / `0x52` | `SpanGate::DoneHold` | countdown `ctx[+0x6D8]` |
| Capture band `0x6E` / `0x6F` / `0x70` | `SpanGate::CaptureFade`, `BattleDrive::steer` | `ctx[+0x87C]`, `ctx[+0x6D0]`, `ctx[+0x6DA]` |
| `0x00` / `0x0A` / `0x0B` | `SpanGate::Landed` | tween table `ctx[+0x118C]`, seat from `ctx[+0x274]` |
| `0x70` under a directed module | module arm + countdown, or the arm alone (`PHASE_ONLY`) for a body that gates on no module word | `ctx[+0x279]`, [`capture_countdown_va`](../../subsystems/cast-module/camera-capture-band.md#a-capture-class-module-owns-the-camera-in-0x70) |

## Capture-band modules

### Arms without a module word

PROT 0962's charge bodies wait on the caster's cursor, so `capture_countdown_va` has no
word for them. Their `0x70` captures are gated on the capture's arm alone
(`battle_drive::PHASE_ONLY`), and only for a body that the engine directs.
`koru_blade_breath_mid_cast` is in arm 3, and its `camera` scores
`.862` with the gate and `.763` without, where the replay is taken on the band's first tick.

Past arm 0 the arm alone would place the capture one pass early. The arm's clip commit
zeroed the
close-up accumulator `ctx[+0x87C]` and every pass's framing call advances it, so the gate also
waits for the engine's accumulator to reach the capture's.
`battle_tunnelc_xain_bloody_horns_mid_cast` reads `16`, one pass past the walk's commit; on the
arm's first tick its retake fell on the band's `0x6F` frame, and `image` read `.719` where the
gate's own pass scores `.799`. Arm 0 commits no clip of its own, so its accumulator counts
from the start of the band, and the arm alone is its gate.

That later gate is inside the walk arm's case-6 follow, which arms again every pass toward an
endpoint that the RAM holds, from a start that depends on the replay. The headless channel takes
retail's live camera there (`RetailBattle::walk_arm_follow_aligned`,
`BattleCamera::align_module_shot`), with the yaw as far short of the engine's endpoint as
retail's was of its own, if the two endpoints agree within the yaw ease band (`3653`
against retail's
`3658`). The image child keeps the displayed pose that its `LEGAIA_BATTLE_CAM_ALIGN` sets, because
walking the follow's table back stops on its last arm and not on the displayed frame.

### A shot after a walk-in

Those bodies' arms 0 and 1 walk Koru into reach and frame him through case 6 on every pass. A
retail film of the walk (`koru_pre_thunder_needle`, 36 vsyncs of arm 1) turns that framing to yaw
`2168`, from which arm 2's shot starts. A `0x70` capture puts Koru on the walked ground, 
already in reach, so the replay runs arms 0 to 2 in a tick or two and its shot would start
from the unturned framing.

For such a capture (`RetailBattle::walk_in_shot_aligned`: a charge body, arm 2 or later, retail's
shot still walking) both channels align the shot to retail's pose
(`BattleCamera::align_module_shot`; the image child to the displayed frame's, walked back along
the shot's own table), and the image child keeps the gate's tick, because a display-lag retake
would fall on `0x70`'s first tick, before the shot. The three Koru mid-casts read `camera` `1.000`
(`.862`) and `image` `.822` / `.790` / `.789` (`.719` each).

## Walking a module shot back

The displayed frame is two passes older than the RAM, so the camera pose is walked back along the
shot's own step table. The rule depends on how the arm moves the camera:

| Arm | Walk back | Example |
|---|---|---|
| builds its shot once | on the table's increments, to the shot's origin at most (`module_shot_frames`) | Koru's arm 2 |
| the same, and the shot began inside the lag while the previous framing was moving | past the origin, on the previous framing | Kiss of Death's arm 0, Glare's arm 0 |
| writes the camera globals itself every pass | on that drift (`displayed_module_drift_live`) | Genocidal Cannon's arm 1 |
| moves the eye alone | on the table | Big Wave's arm 4 |
| builds its shot again every pass, before its countdown gate | with the larger step of each re-arm (`capture_shot_rearms_every_pass`) | Scythe Wind's arms 3 to 5, Bloody Horns' 3 to 6 |

### Origin of the shot

Arm 2 builds its table once over `0xC` frame-step units (`WIND_UP_SHOT_FRAMES`), so a table with
`left` units to go (`ceil(gap / inc)` on the component that moves furthest a unit) has walked
`0xC - left` since the arm, and the frame before the arm showed the walk-in framing.
`module_shot_frames` limits the walk there for a charge body waiting in arm 3. In the Koru
mid-casts the table is two units in, one step-`2` pass. Walked back the lag's two passes
their frames were
at yaw `1970`, `198` units round of the shot's `2168` origin; at the origin they read `image`
`.943` each.

<a id="the-module-shots-walk-back"></a>
### Past the origin

Kiss of Death's arm 0 (PROT 0955) builds its shot over `0xC` units (`li a3,0xc` at `0x801F8808`,
builder `jal 0x801D829C` at `0x801F883C`; `KISS_OF_DEATH_ARM0_SHOT_FRAMES`) out of the
magic-capture fade `0x6F`, which arms case 6 again on every pass.
`battle_map01_lippian_kiss_of_death_mid_cast` has the table two units in (pitch `3` a unit with
`26` to go, TR z `301` with `3005`), so the RAM's pass built it and ran at step `2`. The
history's newest entry (`0x2BC`) belongs to the step-`4` pass to come, and a forward film
then moves `4 * inc` a
pass. The displayed frame was one pass further back, on the fade's framing (`module_shot`,
`prior_walks`).

- **The fade's pass** closes a share of its gap each pass: walked back from the shot's origin it
  steps `step * ceil(gap / (0xC - step))` away from the fade's endpoint (`fade_prior_ends`: pitch
  `0`, TR y `0x500`, TR z the prescaled `ctx[+0x6D0]` that the ramp left, the focus on the
  caster's live pair).
- **Yaw.** It walks back on the fade's own endpoint, `ctx[+0x6DA] - facing` with the counter taken
  back by the newest pass's drift, plus half a turn for an odd style
  (`fade_prior_yaw_end`). The
  rolled style is not in the RAM (`0x70` stores `1` over it), but the fade armed one endpoint
  every pass, so the shot's origin is within a quarter turn of it and the other candidate is half
  a turn away. The yaw's step is large, so this is used only where the history's two newest passes
  ran at its step: here (newest entry a clamp, the pass before it step `2`) step `3` would walk
  the yaw `20` units past the frame, and the yaw keeps the shot's increments.
- **Scan.** Two passes back on the shot's increments the frame scored `.903`. Along the
  same line it scored best four units back (`.945`, TR z `5812`, yaw `3670`), one pass past
  the shot's
  origin, which showed that the earlier pass belongs to another framing.
- **Result.** `image` scores `.890` at the origin, `.953` on the shot's increments throughout and
  `.999` on the fade.

Glare's arm 0 (PROT 0940, `li a3,0xc` at `0x801F6B94`, `GLARE_ARM0_SHOT_FRAMES`) starts from the
same fade and walks the same way while arm 1 has not yet drained the module word from its seed:
`battle_uru2_nurga_glare_mid_cast` `1.000` on the shot's increments, `.999` on the fade's
style-`0` yaw (`3634` drawn, `3648` before; the backdrop had been `5` px off).

<a id="a-drifting-arm-walks-back-on-its-drift"></a>
### Drifting arms

Genocidal Cannon's arm 1 (PROT 0963, `0x801F6C34..0x801F6C8C`) takes `step << 8` off TR z and
`step << 3` off the pitch and adds `step << 4` to TR y every pass, starting from arm 0's one-frame
cut. The table in RAM is that cut, and its increments are the whole gap. Walked back on
them, the displayed TR z was `-136662`, which draws only the HUD.
`battle_noaru_songi_genocidal_cannon_mid_cast` scores `image` `.187` with the table and
`.971` with the drift. The drift is read from the body's camera director on a held pass,
and only where no
component it moves is more than one increment off its endpoint: Glare's arm 1 (PROT 0940) drifts
while arm 0's twelve-frame shot still walks, and stays on the table.

<a id="a-shot-that-moves-the-eye-alone"></a>
### Shots that move only the eye

Big Wave's arm 4 (PROT 0946, `wave_camera`) builds a dolly from TR z `z / 2` to `2z` over `0x100`
units with its angles and focus already finished, so only the translation is off its endpoints.
The walker `FUN_8002149C` adds `increment * step` to each translation word and stores the endpoint
once the word passes it in the increment's direction (`0x80021598..0x800215C8`). If a word
is short of its endpoint on the increment's side, by more than one increment, the table is
therefore still moving it. A drift that moved the eye off a finished table is on the other
side
(`module_shot_walking`).

Read as a framing armed every pass, `battle_noaru_slippery_v2_big_wave_mid_cast` (TR z `4928` on
increment `28` with `4595` to go) drew at `4613`. Its history has sixteen clamped entries
(`0x2BC`), and the stage draws no grid to confirm the step. A module shot therefore uses
the history's step if the history has the same step through the display lag and the pass
before it. Here that gives two step-`4` passes, TR z
`4704` (a TR z sweep of the still scores `.938` at `4613`, `.954` at `4760` and `.988` at `4704`).
The cream-coloured body near the frame's right edge came from the wrong walk back.

## Age inside the state: `SpanGate::Age`

The acting actor's clip commit zeroes `ctx[+0x87C]`, and every framing call adds `8 * frame_step`.
The drive samples the first tick in the state on which the engine's accumulator has reached
the capture's value. If the engine leaves the state sooner, the fight is run again on the
same stream and sampled on the state's last tick
(`EngineBattle::age_short`). Without the gate a monster's approach `0x19` or a Spirit band `0x47`
scores the glide onto the actor instead of its framing.

- **Seed pass.** A `0x14` capture with the yaw counter still on the seed's `0x200` is the one pass
  after the seed, so its gate is met on entry (`accum` `0`). The accumulator there counts
  from the acting seat's idle clip: the anim commit zeroes the word at every restart of the
  looping idle (`0x8004BF50..0x8004BF78`). The phase of that loop was drawn at battle setup
  from a random stream that the replay does not share. With a gate on the word, the
  `super_queue_replace_*` drives met `96` only while the
  engine restarted the seat's idle at the seed, which retail never does
  ([settled](../../reference/re-settled-threads/battle/actions.md#the-action-sms-idle-request-keeps-a-playing-idle)).

- **Clip gate.** The strike loop `0x1E` commits one clip per queued swing, so an age alone
  would match the first swing that runs as long. For a party seat on a swing
  clip the drive also waits for the engine's current clip to equal retail's
  committed clip `+0x1D9` (art clips on their dynamic slot `0x10` / `0x11`,
  which both sides store).
- **Idle clip.** A party seat's idle `0` is not gated, because between the approach and the
  first strike retail commits it and the engine keeps the walk clip. The exception is the
  return state `0x20`, which first waits while the attacker's
  `+0x1D9 != 0` (`0x801E54EC`). A capture reading `0` there is past the last swing, and its
  accumulator counts from the idle commit. Without the gate, the sample falls inside the
  last art clip (`player_steal_skeleton_banner`,
  `rim_elm_gimard_seru_capture_before`).

### Random draws aligned to the capture

While the engine is in the capture's state, the drive aligns three draws:

| Draw | Retail word | Roll | Alignment |
|---|---|---|---|
| Framing style | `ctx[+0xD]` | rolled by the action seed; the post-strike cases fork on it | set to retail's. Not inside the capture band: `0x70` pins the style to `1` without re-arming a framing, so a band capture's camera was placed under the rolled style |
| Yaw half-turn | `ctx[+0x6DA]` | a party attacker's first swing-clip commit re-seeds it to `(rand() % 2) * 0x800 + 0x280` (`FUN_8004E13C`); cases 6 to 8 film from the side that this draw picks | `BattleCamera::align_action_yaw_half`, from the seat's seed pass to the capture's state; the drift is left to the engine |
| Track coin | `ctx[+0x26D]` | `FUN_8004E13C` stores `rand() % 2` on every clip commit whose header byte `+0x87` is non-zero; it picks the per-art track column and the `0x200` offset in case 8's dead-target yaw | `BattleCamera::align_phase_cursor` |

## End signal and Done band

Once the `0x5A` gate raises `DAT_8007BD71 = 0xFE` the action SM is no longer stepped. `ctx[+0x07]`
reads `0x5A` and `ctx[+0x13]` the pose actor through the whole results sequence, several hundred
vsyncs. Such a capture is placed by the sequencer's own words: the phase word `_DAT_8007BD2C`, the
phase halfword `ctx[+0x6CE]` and the results hold `gp+0xA54`, against `World::battle.victory` on
the same pose actor
([battle](../../subsystems/battle.md#battle-end-retails-way---the-results-sequencer)).

The Done band's continuation `0x52` lasts for its countdown `ctx[+0x6D8]` (`0xB4` frames
after an
absorb), so a `0x52` capture waits for the engine's countdown to reach retail's. The fade-down
`0x51` ticks the same word (the `0x3C` tail timer that `0x50` seeds) and is placed by it. The
accumulator does not work there, because it counts from whichever idle or return commit the acting
actor's clip lengths put last, and if the engine's actor committed nothing since its cast
clip, the accumulator is far past retail's.

## Reads of the capture band: `SpanGate::CaptureFade`

The capture band's `0x6E` and `0x6F` wait on the disc: `0x6E` on the CD-ready poll
`FUN_8003DE7C(1)` (`0x801E4F08`), `0x6F` on `FUN_8003F2B8(1)` (`0x801E5024`) while the drive seeks
the monster's voice file ([audio](../../subsystems/audio/pcm-drive.md#the-capture-bands-seek)).
The progress of a read is not in RAM, so a seed inside them would cross both in a tick each.
Retail's own words show how long the reads took:

- every frame of either state calls `FUN_801D5854(ctx[+0x13], 6)`, whose
  prologue adds `8 * frame_step` to `ctx[+0x87C]`;
- `0x6F` ramps `ctx[+0x6D0]` down by `16 * frame_step`, a word that `0x70` does not change;
- the yaw counter `ctx[+0x6DA]` counts from the seed (the seed stores `0x800`,
  the SM's prologue adds about one a frame unless the Battle Camera option is
  Far), where the accumulator counts only from the caster's last clip commit.

Both the in-process seed and the image child use PCSX-Redux's short `0x6F` wait and not the
modelled seek (`CastFxState::capture_seek_recorded`). Every monster cast's camera score was
measured with that wait, and with the modelled seek `78` scores fell (`0.83..0.998`).

The drive holds the engine's polls busy (`BattleDrive::steer`) until three conditions are met:

- **Depth** has come down to retail's. For a capture past `0x6F` the wait ends on the pass
  whose ramp reaches that depth, because `0x6F` ramps before it polls. When it ended one
  pass late, the engine cut
  every `0x70` shot one ramp step deeper (`cort_evolved_final_crisis_mid_cast` TR z `26` short per
  vsync, `77` per battle frame). The replay's fixed step can still end its last ramp up to a pass
  short of retail's mixed steps, so the depth is set to retail's before arm 0 cuts on it.
- **The accumulator** has reached retail's value, less what the `0x6F` frames still to come
  add.
- **The yaw counter** agrees. The value compared is the one that the last waiting pass will
  leave, because that pass moves the counter in the SM's prologue before its poll. When the
  counter's current value was compared,
  `battle_rugi_berserker_2_spore_gas_mid_cast` read counter `2076` against retail's `2072`, its
  case-6 yaw endpoint `4` off and outside the glide alignment (camera `.940`); with the rule it
  and `battle_map01_gomboo_steal_mid_cast` read `1.000`. A `0x70` capture's counter is reduced by
  its ticks inside the band, which already counts that pass, and uses the plain comparison.

The yaw matters under retail's ease-out camera: the three Delilas specials
(`che_delilas_megaton_press_mid_cast` and its two siblings) are `34` frames further into the wait
than the accumulator shows, a fifth of a turn of yaw. The engine then ends on the framing
that every such capture has: pitch `0`, `TR y = 0x500`, focus on the caster's seat.

### Details of the hold

- **Accumulator older than the action.** Only a clip commit zeroes it (`FUN_8004AD80`,
  `sw zero,0x87c` at `0x8004BF74`), and a monster's capture-class cast commits none on its way
  into the band: the seed pass calls `FUN_801EFE44` and the framing, and the cast begin's capture
  route stores `0x6E` at once. The accumulator then counts from the caster's last idle commit or
  wrap. The counter counts from the seed's `0x800` and gains at least a unit a display frame,
  where the accumulator gains `8`. If the accumulator has run more frames than the counter has
  units (`accum_predates_seed`), the counter alone places the hold.
  - `battle_korb2_mage_void_accessories_mid_cast` reads accumulator `384` (`48` frames) against
    counter `0x820` (`32` units). With a gate on both, the engine's counter ran `18` to
    `24` units past retail's, and its camera had finished while retail's was still turning
    (yaw `1117` against
    `1257`). That put the second monster between the eye and the caster, drawn as the near-camera
    ghost
    ([`FUN_8004DC68`](../../subsystems/battle-actor-rendering.md#the-near-camera-ghost-pass-fun_8004dc68),
    mode `3`), a large dark translucent body. Retail also ghosts that slot on that frame
    (`+0x8 = 0x83000000`), but there it is outside the picture.
- **The engine's clip age** (`BattleCamera::clip_age`) is compared with the accumulator. It
  is the engine's accumulator without the restarts at the natural end of a looping clip
  ([placing the   phase](battle-phase.md#placing-the-phase) for the action gates, which
  read the accumulator). The engine's raw accumulator could wrap just as its yaw counter
  reached the right value: `zora_glare_petrify_pre`'s
  `0x6E` waited out a whole idle cycle and reached the capture fourteen counter units past
  retail's `0x848`.
- **Camera step in `0x6F`.** Retail ramps `ctx[+0x6D0]` and arms case 6 on the new depth in the
  same pass (`0x801E5014` / `0x801E501C`). The engine ramps a vsync at a time and steps its camera
  every frame step on its own phase, so its gate tick could frame the depth one ramp step behind
  (`zora_glare_petrify_pre`: TR z `4633` against `4608`). The drive moves the camera's step phase
  onto that tick (`BattleCamera::sync_step_phase`).
- **A caster idling into the band.** The image child sets a body that idles in the band
  `0x6F..=0x71` to the capture's own cursor, because the band stages no clip on it, and treats the
  entry `0x6E` the same way. `nivora_duel_mid_blazing_slash`'s Gala goes from `.985` back to
  `.996`.
- **Counter past the band's start.** For a `0x70` gate the wait ends before retail's
  counter value, earlier by the module ticks that the band takes to reach the gate's arm
  and countdown
  (`capture_band_ticks_to_arm`: the capture director's or countdown table's own walk, run from a
  default state). Mystic Shield's arm-0 shot (`cort_mystic_shield_mid_cast`, `34` vsyncs into its
  `0x40` frames) tweens the yaw from where `0x6F` left it. With a wait for the whole
  counter, the engine started the shot `42` units further round (yaw `56` against retail's
  `14`, camera `.986`). With the shorter wait the yaw is `22` (camera and image `1.000`).
  The eight units left come from the counter's
  rate. The capture's tween table (pitch `288` of `0x200` at `8` a vsync, yaw `14` at `2` a vsync
  onto `0`) puts retail's shot `36` vsyncs in, opening from yaw `86`. The replay starts
  from `94`, because the wait ends `35` band ticks early and retail's counter climbed `43`
  units over those vsyncs. The counter gains `4 * step / 3` a pass, which is more per vsync
  at steps `3` and `4` than at `2`, and retail ran part of that span at a higher step than
  the replay's `2`.
- **A counter that was stored again.** A walk-in body that stores its own counter value on arm 0
  (PROT 0951 and 0952, `capture_approach_yaw_base`) no longer counts from the seed: past
  that arm the word counts the walk from `0x200`. For such a capture neither the counter
  nor its half-turn draw is used
  (`seed_plan::yaw_counter_reseeded_by`). When it was read as counting from the seed, the
  `514` of `battle_tunnelc_xain_bloody_horns_mid_cast` kept the replay in `0x6E` for some
  `500` ticks and flipped the draw to `4`. Its band then framed `0x200 - 3000`, half a turn
  away from retail's framing of about `0x800 - 3000`.

## A `0x70` capture inside a module arm's shot

A shot that a director builds once with `FUN_801D829C` (`0x70` arms no framing) is aligned as a
summon module's is (`BattleCamera::align_module_shot`), on both the headless seed and the image
child, when that aligns more of the pose than the glide-origin align, which compares a chase
glide's endpoint and misses a module shot's. Its displayed frame then walks the RAM's table back
on the table's own increments, as a `0x6F` capture's does, once retail's module has left arm 0
(`ctx[+0x279]` past `0`) and the table still walks on its angles or focus (`module_shot_walking`).
With the re-arm's larger step instead, the displayed pose of the Koru captures (PROT 0962)
was `64` yaw units off (`image` down `.210`). `battle_map01_lippian_kiss_of_death_mid_cast`
(PROT 0955
arm 1, the arm-0 shot one pass in) scores `1.000` on both channels, as `zeto_call_wave_mid_cast`
(PROT 0946 arm 2, on arm 1's `0x100`-frame pan) does on the table's walk.

### Arms that build the shot every pass

The table in RAM was built on the RAM's own pass, so each pass before it is further back by
the re-arm's larger step, as for a framing armed every pass
([cast-module](../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0951-scythe-wind)).
`battle_dohaty_nova_v2_scythe_wind_mid_cast` is in arm 4 at step `4`, TR z `2940` with `80` to go
at `10` a unit: two passes back on the table's own increments it is at `2860`, on the re-arm's
share at `2840`, and the image scores `.860` and `.982`. A scan of the displayed pose along the
table puts the best frame there (`.997` at ten units back, `.860` at eight). Grade `disassembly` +
`capture`.

A word that is already on its endpoint cannot be walked back, because the newer pass may have
finished it. `battle_tunnelb_nova_scythe_wind_mid_cast` has arm 4's focus x on the victim's pin
(`-788`) with increment `0` on the RAM's pass, while the task that the pass before armed
has increment `1` toward it, so on that pass the word was somewhere in `-784..-787`. The
value can be computed from arm 4: arm 3 framed the caster's pin (`0x801F89DC`, `-709`) and
left with its countdown on zero,
adding `scalar << 7`; arm 4 drains `scalar * step` before each re-arm, so the countdown's `768`
counts eight step-`4` passes, and the focus x, walking `ceil(gap / 0xC) * step` a pass from
`-709`, is at `-785` two passes back (`scythe_wind_arm4_focus_x`). The rest of the pose comes from
the walker tasks (yaw `350`, TR z `3085`, focus z `-506`), and the still reads `exact` `.9999`. 
Before this rule the still scored `.7379`, and a sweep of the other components reached
`.8092` at TR z `3095`, focus z `-502`.

### Module countdown

What a `0x70` capture shows is the cast module's own shot (Cort's Ultra Charge pulls out to
`TR (0, 3072, 7315)`), which the body's camera director arms
([cast-module](../../subsystems/cast-module.md)); a body with no director keeps the case-6
pose that `0x6F` left. A capture of a module whose countdown the engine directs has the
module arm
`ctx[+0x279]` and the countdown word, and the drive waits until the engine's module is in
that arm and its word has run down to the same value.

Neo Star Slash and Doomsday gate on such words: PROT 0960's `0x801F8E50` (`scalar * delta` a pass,
the director's own unit) and PROT 0965's `0x801F8370`, which counts vsyncs and is scaled into it
(`capture_countdown_units`). With a gate on the arm alone, both were taken on arm 1's first
tick, before the engine's camera had moved through arm 0's shot. Retail's word (`96`, `16`)
places the frame most of the way through that shot. With the word
`gaza2_card_neo_star_slash_mid_cast` and
`cort_evolved_card_doomsday_mid_cast` read `camera` `1.000`.

The word drains `scalar * step` a pass, so the replay's countdown moves in whole passes from the
arm's start, and so does the caster's clip cursor. The length of retail's frames depends on
how much they draw, so a capture can be half a pass off: `cort_guilty_cross_mid_cast` has
arm-1 word `456` and Cort's
cursor `142` (rate `4`), where the replay's step-`2` passes give `464` / `448` and `140` /
`144`.
On the arm's first pass the drive makes one pass a step longer (`World::stretch_battle_frame`,
settled on the pass after), which brings both values to retail's.

## Stage darkening

The backdrop pair's depth-cue weight darkens the stage during a cast. `FUN_80050120` ramps the
records' `+0x78` by `step << 6` a pass while the latch `ctx[+0x243]` is set, and lowers the
ambient
base by `8` a vsync from the same start (`0x80050600..0x80050714`). With the latch clear
the base climbs `2` a vsync (`0x80050714..0x8005075C`). How long ago the latch was raised
depends on waits
that the replay does not share, so both words are copied, less what the display lag moved them
(`World::seat_battle_backdrop_cue`, `LEGAIA_BATTLE_BACKDROP_CUE`, `LEGAIA_BATTLE_AMBIENT_BASE`):

| Capture | When the latch was raised | Functions |
|---|---|---|
| capture band | by the cast begin's capture route, after the `0x6E` store (`0x801E44FC`), several passes later than the engine's | `RetailBattle::capture_band_backdrop_cue`, `displayed_backdrop_cue` |
| Spirit / Item band `0x3D..=0x40` | by `0x3C` (`0x801E3B68`); `0x3D` then waits out the caster's idle | the same, plus the yaw counter (`ActionSteer::rung`) |
| the same, weight at its ceiling | dated by the yaw counter, which leaves `0x800` beside the latch and climbs `4 * step / 3` a pass | `RetailBattle::spirit_band_ceiling_backdrop_cue` |
| shortly after a cast's exit | dated by the ambient base, which the exits set to `0x21` a channel (`0x801E4E8C..0x801E4EA4`, `0x801E5214..0x801E5248`): an odd base is `(base - 0x21) / 2` vsyncs past it | `RetailBattle::cast_exit_backdrop_cue` |
| a monster's magic band | by the clip commit (`0x8004E2C0`) | `RetailBattle::displayed_ambient_base` |
| any other action | a weight short of its ceiling counts the vsyncs, and the base must agree | `RetailBattle::displayed_dim_vsyncs` |

Cases:

- **Capture band.** `battle_noaru_gilium_lv2_thunder_storm_mid_cast`: retail `0x6C0`, the engine
  on the indoor ceiling `0x800`.
- **Item band.** `battle_deene_garnet_heal_mid_cast`: retail `0x500`, the replay on `0x800`;
  `image` `1.00` with retail's value. The yaw counter runs through the same wait, so the
  band uses retail's word even if the replay's is far from it
  (`battle_bubu2_spoon_heal_mid_cast`: retail
  `2064`, the replay `2136`; `image` `1.000`). The counter also keeps retail's value
  through the wait `0x3D`. The clip commit that ends the wait zeroes the accumulator that
  an `Age` gate counts, so the replay can meet its gate on the pass that enters the
  capture's state (`battle_garmel_vera_v2_heal_mid_cast`: retail `2060`, the replay's wait
  `36` passes longer;
  `camera` and `image` `1.000`).

- **At the ceiling.** `battle_taiku_topaz_hyper_heal_mid_cast` has `0x800` under counter `2093`,
  which is thirty-four vsyncs, and the ceiling is reached after thirty-two. The displayed
  frame, seven vsyncs earlier, drew `1728`.

- **After the exit.** The weight falls `64` a vsync, so a capture a few passes later has
  `0`, while the displayed frame still drew some darkening. The ceiling it started from is
  the one that reaches zero by the RAM's pass but not by the displayed frame's.
  `zora_glare_petrify_post` has base `0x67` over weight `0` with a lag of two step-`3`
  passes. That is thirty-five vsyncs past the exit. The outdoor ceiling `0x800` reaches
  zero at the thirty-second, so the weight on screen was `192`. Without this rule the
  backdrop is one 5-bit step too bright over the top of the frame (`image` `.5675` exact,
  `.9612` with it; `.6299`, `.7600` and `.7462`
  on `64`, `128` and `256`).

- **Magic band.** The ice stage's `battle_noaru_*` casts read darker than retail before this.

- **Base of a monster's heal.** `battle_garmel_vera_v2_heal_mid_cast` holds base `0x38` (nine
  vsyncs of dim, its backdrop weight `576` agreeing), where the replay had reached the floor
  `0x20` and drew the ground at half retail's brightness.

- **Other actions.** `battle_jou_vera_v3_heal_mid_cast` holds weight `960` and base `0x20`, and
  shows `0x38`. With the latch clear the frame on screen was darker (`koru_pre_*`: `0x44`
  in RAM,
  `0x38` on screen). Most of these are one 5-bit step over
  the ground, which only the `exact` share shows.
- **Latch raised inside the lag.** The tint pass reads the same latch. While it is set,
  every body past its radius is drawn normally (`lbu v0,0x243(v0)` at `0x8004AA14`). While
  it is clear, such a body is drawn with the depth cue, as a darker copy. If the weight
  counts fewer vsyncs than the lag, the latch was set after the displayed frame was drawn,
  so the image child treats the latch as clear for that frame
  (`RetailBattle::displayed_latch_down`, `LEGAIA_DIAG_DISPLAYED_LATCH_DOWN`).
  `battle_tunnelb_mush_mush_strike` has the latch set over weight `0`, and Gala's packets
  on screen have the depth cue's far colour and weight (image `.9996`). If the count equals
  the lag, the latch was set on the displayed frame's own pass:
  `battle_jou_aluru_v3_aluru_cannon_mid_cast` (weight `512`, lag `8`)
  keeps the latch up.

- **Base at the floor.** If the base is at its minimum `0x20` under a weight of at least
  `64 * (12 + lag)`, it was there before the displayed frame and is used unchanged.
  `battle_uru2_nurga_heal_mid_cast` holds weight `0x800` over base `0x20`, where the replay's own
  dim, two vsyncs short of the floor, drew the ground at `0x30`.

## Before the seed pass: `SpanGate::Landed`

`0x00`, `0x0A` and `0x0B` run before the seed pass copies the next actor into `ctx[+0x13]` from
`ctx[+0x274]` (`0x801E2C50..0x801E2C5C`). A capture there reads the previous actor in `ctx[+0x13]`
(at a round's start, the last ring member), so its seat is `ctx[+0x274]`. `0x0A` waits on the CD
(`FUN_8003F2B8(1)`) for as long as the actor's data takes. If the tween table
(`ctx[+0x118C]`) of a capture has every moving component at its endpoint, the state had
lasted long enough for the far framing to finish. The drive holds the engine's wait until
its own glide ends, and the yaw is aligned like that of the idle orbit, because case 9
leaves it unchanged and nothing in `0x0A` writes it.
`evil_medallion_rage_battle` is one.

## Special captures

| Capture | What the RAM holds | What the drive does |
|---|---|---|
| Taken on the killing blow | a party action in progress whose target already reads `0` HP. With that value seeded, the fight ends at the first `0x5A` wipe gate before the swing starts | When no seed reaches it with the HP as read, the search re-runs with each such victim at `1` HP (`RetailBattle::action_victims`); the victim's HP is then read at the phase. The other members commit Spirit (`BattleDrive::Action`'s `spare`), since any swing kills a `1`-HP victim |
| The killing blow's body | a `0`-HP victim is no target, so the auto-target picks the next standing monster | The phase is held only with the acting seat on that target (`ActionSteer::target`); otherwise the search moves on to the `1`-HP re-run |
| A party wipe | a monster's action past the end signal with every seated member at `0` HP; the sequencer frames that monster (`ctx[+0x13]`). With those values seeded, the first member to act ends the fight on its own wipe gate, and the results frame that member | The search runs first with the party at `1` HP (`RetailBattle::party_wipe_victims`) and the party on Spirit (`spare`), so the monster's replayed action makes the wipe; the party's HP is read at the phase. A wipe picks no win pose, so the monster's `+0x1DB` is not compared as one. `battle_jou_party_wipe_hold_retail` `phase` `0` to `1`, `image` unscored to `.996` |
| An absorbed Seru | the Done band's banner hold `0x52` has the absorbed Seru in `ctx[+0x269]`, and the grant already prepended spell `seru + 0x80` to the acting character's list | The drive takes the spell back off that list on its first battle tick (`absorbed`), so the replayed kill's absorb lookup stages the banner instead of leaving `0x51` for `0x5A` |
| A strike past the self-heal gate | a monster Attack on HP `<= max / 3` with the latch `DAT_801C8FE0[i + 4]` clear, which the picker (`0x801EAD38`) answers with a `0x52` heal for ids `0x47`, `0x48`, `0x68`..`0x6A`. A harvest probe lowered the HP at the prompt, after the round's setup had picked. This cannot happen in normal play. | The bar seed sets the latch (`RetailBattle::heal_gate_passed`, `:v`). With the latch clear, `battle_map03_heavy_grude_strike` healed on all forty streams and the next strike killed its lone Vahn: `phase` `0` to `1`, `camera` `1.0`, `image` `1.0` |
| A landed roll | the steal caption (HUD element `0x5B`) or an absorbed Seru: the outcome of a `rand() % 100` the replay's stream does not share | The drive seeds the outcome (`BattleState::forced_steal` / `forced_absorb`): the roll still draws a random number, and succeeds. When the drive searched for a stream with that outcome instead, any change to the swing's own draws (a damage term) decided whether the phase was reachable (`player_steal_skeleton_banner`) |
| A counterattack's HUD | a timed message up (HUD element `0x66`, hold `0x801F6964` non-zero) has its overlay string and the time it still has to run; a target plaque can have a content word of zero (the strike loop's counter swap clears it) | The drive reaches a counterer's strike loop through the member's own turn, so it raises both when it holds the state (`ActionSteer::message` / `plate_cleared`). The text is read off the engine's own PROT 0898 image (`battle_vahn_tri_somersault_super`) |

## Monster casts the drive relies on

- **Capture-class specials.** Retail casts a monster's capture-class special (Cort's, Zeto's,
  Dohati's, the Delilas duels') through the capture band `0x6E..=0x71`, selected by the
  spell table's class byte. Every monster pick, including the seed's forced cast, builds
  that record from the disc table (`World::monster_cast_def`), so the Cort and Delilas
  captures reach `0x6F` / `0x70`. Three behaviours depend on it: Dohati's Chaos Breath arm
  3
  spends the caster's `+0x170` gauge the pick is gated on ([cast
  module](../../subsystems/cast-module/routine-catalogue.md#the-twelve-bodies-the-trampoline-map-names));
  Mystic Circle and Doomsday report that they are done, so that the band leaves `0x70`; and
  Cort's Mystic Shield
  halves the party's damage until he is at half HP and blocks his Evil Seru Magic until
  then
  ([cast
  module](../../subsystems/cast-module/routine-catalogue-bodies.md#the-fourteen-trampoline-arms-that-are-the-bands-other-tick-bodies)).
  Neither boss fight involved is a scripted loss: no story flag 0 latch precedes `dohaty` P2[10]'s
  `3E FF 0A` (Dohati, monster `0x8A`) or `chitei2` P2[13]'s `3E FF 0D` (Cort, `0xB4`).
- **Plain cast clips.** Retail stages a monster cast's clip as the tag-`0x23`
  archive entry its pick walked to (`FUN_801E9FD4`, `sb s2,0x1e0(s4)` at
  `0x801EA540`), not an entry tagged with the spell id. The engine walks the
  same entries, which gives Gimard's Tail Fire its `0x2A` / `0x2B` chain after
  `0x29`
  ([monster animation](../../formats/monster-animation.md#action-tags-and-the-0x1ef-reaction-map)).
- **The walk continues past its match.** The picker's stores fall through to the loop bottom
  (`0x801EA948`), so every later tag-`0x23` entry matches again and the clip is the last one from
  the `k`-th on ([monster animation](../../formats/monster-animation.md#a-magic-picks-cast-clip)).
  The Tower Guardian's Windhash (`k = 0`) therefore plays entry `0x0B`, as
  `battle_tower_guardian_windhash_mid_cast` holds (`34 0B 0E FF`), not the first entry `0x0A`,
  whose hit landed on Noa on the first `0x2B` pass while retail's frame still shows her unhurt.

## Open cases

- **Zeto's waves.** The forced cast is armed but never used within the drive's time limit,
  because the monster pick that would use it is not reached on Zeto's seat. So `0x70` is
  not reached. The reason is not known.
- **An Auto pick's queue.** `noa_levelup_fight_pre`'s Noa holds the committed queue `0D 0C 0F 0F`
  over a record band of `0F 0F 0F 0F`: no input confirm wrote it back (`FUN_801DA59C`,
  `0x801D22BC`), so the Auto branch of the round start (`FUN_801F0450`) built it from
  weighted
  `rand()` picks. On those bytes, the replay strikes three times before Gobu Gobu's knockdown
  (`9`, `19`, `31` accumulated) where retail's frame shows `2 HIT`, `TOTAL 19`, and both bodies
  are further off retail's ground (`image` down `.073`), so the drive keeps the engine's own
  picks. It is not known why retail's strike loop ends after the second hit.
- **A frame older than the surface.** `arts_input_start_gala_nail` is in the arts entry `0x50`
  with all thirteen HUD glide records at `elapsed` `0` against a display lag of six vsyncs. The
  entry opened on the capture's own pass, and the displayed frame is the Auto / Command prompt
  `0x78`, with retail's member close-up already finished. Driven to the prompt instead, the engine
  frames the prompt's target (case `1` on the member's `+0x1DD`) and not the close-up (`image`
  down `.611`), so the drive keeps the entry's frame until that framing is understood.
- **A stream that meets the gate on the wrong swing.** `battle_map01_frog_strike` has the queue
  `06 06 06` at strike cursor `2`, on its first clip `0x06` at accumulator `16`. The pass
  after a commit reads the next byte, so the cursor already reads `2` during the first
  swing. Played forward
  under `autorun_melee_string_trace.lua` the state runs all three swings (reactions at vsyncs
  `36`, `108` and `179`).
  - A replay that drew `07 06 ff` has its cursor on `2` during the second swing and matches
    clip, age and cursor, but its frame shows Vahn's reaction with his HP reduced (`image`
    `.866`). The gate therefore also compares the queue up to the cursor
    (`ActionSteer::played`), and a capture that no stream
    reaches on those picks runs the strike-stream fallback at any accumulator: the frame scores
    `.946`, HP `178` and no spark. The hit count is not the cause: a [`--physical`
    recording](../cast-sequence-oracle.md#a-monsters-physical-attack) of the strike shows
    one HP drop on each side.
  - The remaining difference was the Lippian to the left of the Frog. It is opaque on the
    displayed buffer and absent from the next, because it is drawn as the near-camera
    ghost. The ghost pass reads the pose one pass behind the one under
    which a frame draws
    ([battle-actor-rendering](../../subsystems/battle-actor-rendering.md#the-near-camera-ghost-pass-fun_8004dc68)),
    so the displayed frame's bits come from one pass further back than its pose. The image child
    uses that pose (`LEGAIA_BATTLE_GHOST_POSE`, `displayed_ghost_pose`), and the frame scores
    `.991`.
  - In the capture band `0x6E..=0x71` the child runs the pass on that pose even when its camera
    took only part of retail's, because only the near-camera test sets a bit there. A
    magic-band frame keeps the replay's bits, which were set for the target row. A strike
    on its first case-7 pass keeps the displayed pose: the arm's yaw is `0x700` past its
    endpoint, and the pass before it belongs to
    the case-6 framing that had almost finished there.
- **Seat and timing.** A pick that no seed reproduces (a monster's plain strike on a given seat)
  can run out of budget or end the fight first.
- **A fading body that retail does not draw.** `player_steal_skeleton_banner` has the killed
  skeleton in its defeat fade (lanes `0xF0`, node colour `0x3C3C3C`, sunk `183`), and the frame's
  ordering table has no packet for it. Its render node's `+0x42` reads `1`: the defeat code
  sets it together with the height (`0x800504AC`), and the battle draw clips such a body at
  the stage floor
  ([renderer](../../subsystems/renderer/mesh-leaf.md#the-disc-does-ship-writers-of-0x42)).
  A lying body `183` down is completely below the floor. The desktop and browser versions
  both clip it now. The engine had also drawn the body too high, because the sign of its
  height was not flipped in the placement.
