# Battle states: placing a capture inside a state

Part of the [retail comparison corpus](../retail-compare.md): the clocks that place a capture inside one action state, special captures and the open cases.

## Placing a capture inside a state

Every action-SM state spans frames. The drive reaches each on its first tick,
while a retail capture sits wherever the save was made, so a capture is placed
inside its state by retail's own clocks (`SpanGate`):

| Capture | Gate | Retail words it is placed by |
|---|---|---|
| Any action state | `SpanGate::Age` | close-up accumulator `ctx[+0x87C]` |
| Results sequence (past the end signal) | `SpanGate::Loading` / `Results` / `Exit` | `_DAT_8007BD2C`, `ctx[+0x6CE]`, `gp+0xA54` |
| Done band `0x51` / `0x52` | `SpanGate::DoneHold` | countdown `ctx[+0x6D8]` |
| Capture band `0x6E` / `0x6F` / `0x70` | `SpanGate::CaptureFade`, `BattleDrive::steer` | `ctx[+0x87C]`, `ctx[+0x6D0]`, `ctx[+0x6DA]` |
| `0x00` / `0x0A` / `0x0B` | `SpanGate::Landed` | tween table `ctx[+0x118C]`, seat from `ctx[+0x274]` |
| `0x70` under a directed module | module arm + countdown, or the arm alone (`PHASE_ONLY`) for a body that gates on no module word | `ctx[+0x279]`, [`capture_countdown_va`](../../subsystems/cast-module/camera-capture-band.md#a-capture-class-module-owns-the-camera-in-0x70) |

**The Attack arm's seed pass.** A `0x14` capture with the yaw counter still
on the seed's `0x200` rung is the one pass after the seed, which the rung
names, so its `SpanGate::Age` is met on entry (`accum` `0`). The capture's
`ctx[+0x87C]` there is the acting seat's idle clock, not the action's: the
anim commit zeroes the word at every re-commit of the looping idle
(`0x8004BF50..0x8004BF78`), so it counts from the idle's last wrap, a phase
battle setup drew under a stream a pinned replay does not share. Gated on
the word, the `super_queue_replace_*` drives met `96` only while the engine
restarted the seat's idle at the seed, which retail never does
([settled](../../reference/re-settled-threads/battle/actions.md#the-action-sms-idle-request-keeps-a-playing-idle)).

**A caster idling into the capture band.** The image child seats a body
idling in the band `0x6F..=0x71` on the capture's own cursor, since the band
stages no clip on it. The band's entry `0x6E` is seated the same way: a caster
still on its idle there has staged nothing since the seed, and on a pinned
replay its loop's phase is the replay's. `nivora_duel_mid_blazing_slash`'s Gala
goes from `.985` back to `.996` (harness-only).

**A directed body with no module word.** PROT 0962's charge bodies wait on
the caster's cursor, so `capture_countdown_va` names no word for them. Their
`0x70` captures are still held to the capture's arm
(`battle_drive::PHASE_ONLY`), for a body the engine directs only; without it the replay is filmed on the band's first tick. `koru_blade_breath_mid_cast` sits in arm 3, and its `camera` reads `.862` gated, `.763` without.

Past arm 0 the arm alone places the capture a pass early: the arm's clip commit zeroed
the close-up accumulator `ctx[+0x87C]` and every pass's framing call advances it, so the
capture's word says how far into the arm it sits. The gate waits for the engine's
accumulator to reach it. `battle_tunnelc_xain_bloody_horns_mid_cast` reads `16`, one pass
past the walk's commit; taken on the arm's first tick its retake fell on the band's `0x6F`
frame, and `image` read `.719` where the gate's own pass reads `.799`. Arm 0 commits no clip
of its own, so its word counts the band and the arm alone stays its gate.

That later gate stands inside the walk arm's case-6 follow, which re-arms every pass
toward an endpoint the RAM holds; where it set out from is the replay's history. The
headless channel takes retail's live camera there (`RetailBattle::walk_arm_follow_aligned`,
`BattleCamera::align_module_shot`), with the yaw put as far short of the engine's endpoint
as retail's stood from its when the two endpoints agree within the yaw ease band (the
follow heads for `3653` against retail's `3658`): `camera` `.878` to `1.000`. The image
child keeps the displayed pose its `LEGAIA_BATTLE_CAM_ALIGN` seats, since walking the
follow's table back stops on its last re-arm, not on the frame on screen.

**A shot armed past a skipped walk-in.** Those bodies' arms 0 and 1 walk Koru
into reach and frame him through case 6 on every pass; a retail film of the
walk (`koru_pre_thunder_needle`, 36 vsyncs of arm 1) swings that framing onto
yaw `2168`, and arm 2's shot sets out from there. A `0x70` capture stands
Koru on the walked ground, already in reach, so the replay's arms 0 to 2 pass
in a tick or two and its shot would leave from the unturned framing. For
such a capture (`RetailBattle::walk_in_shot_aligned`: a charge body, arm 2 or
later, retail's shot still walking) both channels align the shot onto
retail's pose (`BattleCamera::align_module_shot`; the image child onto the
displayed frame's, walked back along the shot's own table) and the image
child keeps the gate's tick: a display-lag retake would land on `0x70`'s
first tick, ahead of the shot. The three Koru mid-casts read `camera`
`1.000` (`.862`) and `image` `.822` / `.790` / `.789` (`.719` each).

The walk back stops at the shot's origin. Arm 2 builds its table once over
`0xC` frame-step units (`WIND_UP_SHOT_FRAMES`), so a table holding `left`
units to go (`ceil(gap / inc)` on the component that moves furthest a unit)
has walked `0xC - left` since the arm, and the frame before the arm stood on
the walk-in framing the shot set out from. `module_shot_frames` bounds the
walk there for a charge body waiting in arm 3. The Koru mid-casts hold the
table two units in, one step-`2` pass: walked back the lag's two passes their
frames stood yaw `1970`, `198` units round of the shot's `2168` origin, and
read `image` `.943` each at the origin.

<a id="the-module-shots-walk-back"></a>
The walk goes past the origin when the framing the arm cut from was still
walking. Kiss of Death's arm 0 (PROT 0955) builds its shot over `0xC` units
(`li a3,0xc` at `0x801F8808`, builder `jal 0x801D829C` at `0x801F883C`;
`KISS_OF_DEATH_ARM0_SHOT_FRAMES`) out of the magic-capture fade `0x6F`, which
re-arms case 6 on every pass. `battle_map01_lippian_kiss_of_death_mid_cast`
holds the table two units in (pitch `3` a unit with `26` to go, TR z `301`
with `3005`), so the RAM's pass built it and ran at step `2`: the history's
newest entry (`0x2BC`) names the step-`4` pass to come, and a forward film
then moves `4 * inc` a pass. The frame on screen stood one pass further back,
on the fade's framing (`module_shot`, `prior_walks`). That pass walks on the
fade's own case-6 re-arm, which closes a share of its gap each pass: walked
back from the shot's origin it steps `step * ceil(gap / (0xC - step))` away
from the fade's endpoint (`fade_prior_ends`: pitch `0`, TR y `0x500`, TR z the
prescaled `ctx[+0x6D0]` the ramp left, the focus on the caster's live pair).
The yaw walks back on the fade's own endpoint, `ctx[+0x6DA] - facing` with the
counter taken back by the newest pass's drift, or half a turn on for an odd
style (`fade_prior_yaw_end`). The style the fade rolled is not in the RAM (`0x70`
stores `1` over it), but the fade re-armed one endpoint every pass, so the shot's
origin stands within a quarter turn of it and the other candidate lies half a
turn away. The yaw's walk back is as long as its gap is wide, so it is taken
only where the history's two newest passes ran at its rung: on
`battle_map01_lippian_kiss_of_death_mid_cast` (newest entry a clamp, the pass
before it step `2`) the rung's step `3` walks the yaw `20` units past the frame,
and that still keeps the shot's increments (`.999`). `image` reads `.890` at the
origin, `.953` on the shot's increments throughout and `.999` on the fade. Glare's
arm 0 (PROT 0940, `li a3,0xc` at `0x801F6B94`, `GLARE_ARM0_SHOT_FRAMES`) sets out
from the same fade and walks the same way while arm 1 has not yet drained the
module word from its seed: `battle_uru2_nurga_glare_mid_cast` `.957` to `.971` on
the shot's increments, `.999` on the fade's style-`0` yaw (`3634` drawn where the
stand-in stood at `3648`; the backdrop had sat `5` px off).

<a id="a-drifting-arm-walks-back-on-its-drift"></a>
An arm that writes the camera globals itself on every pass walks back on that
drift, not on the table (`displayed_module_drift_live`). Genocidal Cannon's
arm 1 (PROT 0963, `0x801F6C34..0x801F6C8C`) takes `step << 8` off TR z and
`step << 3` off the pitch and adds `step << 4` to TR y every pass, off arm 0's
one-frame cut; the table the RAM holds is that cut, whose increments are its
whole gap, and walked back on them the displayed TR z stood at `-136662`, a
frame of nothing but the HUD. `battle_noaru_songi_genocidal_cannon_mid_cast`
reads `image` `.187` on the table and `.971` on the drift (a harness seat).
The drift is read off the body's camera director on a held pass, and only
where no component it moves sits more than one increment off its endpoint:
Glare's arm 1 (PROT 0940) drifts while arm 0's twelve-frame shot still walks,
and stays on the table.

<a id="a-shot-that-moves-the-eye-alone"></a>
A shot that moves the eye alone walks on the table too. Big Wave's arm 4
(PROT 0946, `wave_camera`) builds a dolly from TR z `z / 2` to `2z` over
`0x100` units with its angles and focus already home, so only the translation
stands off its endpoints while it walks. The walker `FUN_8002149C` adds
`increment * step` to each translation word and stores the endpoint back once
the word passes it in the increment's direction (`0x80021598..0x800215C8`), so a
word short of its endpoint on the increment's side, more than one increment
out, is a table still walking; a drift that moved the eye off a landed table
does not stand there (`module_shot_walking`). Read as a re-armed ease instead,
`battle_noaru_slippery_v2_big_wave_mid_cast` (TR z `4928` on increment `28`
with `4595` to go) drew at `4613`. Its history holds sixteen clamped
entries (`0x2BC`), which the floor would settle, but the stage draws no grid
to confirm against, so a module shot whose history ran one step through the
display lag and the pass before it walks back on that step: two step-`4`
passes, TR z `4704`, where the frame on screen stands (a TR z sweep of the
still reads `.938` at `4613`, `.954` at `4760` and `.988` at `4704`). `image`
`.938` to `.988`; the near body at the frame's right edge, the cream body the
dolly carries in, was this walk back. A harness seat.

Neo Star Slash and Doomsday do gate on module words, which their directors
carry in the countdown the gate reads: PROT 0960's `0x801F8E50` (`scalar *
delta` a pass, the director's own unit) and PROT 0965's `0x801F8370`, which
counts vsyncs and is scaled into it (`capture_countdown_units`). Held to the
arm alone, both captures were filmed on arm 1's first tick, before the
engine's camera had walked arm 0's shot, where retail's word (`96`, `16`)
places the frame most of the way through it: `camera` `.780` to `1.000` for
`gaza2_card_neo_star_slash_mid_cast` and `.734` to `.965` for
`cort_evolved_card_doomsday_mid_cast`.

**How far into the state (`SpanGate::Age`).** The acting actor's clip commit
zeroes `ctx[+0x87C]` and every framing call adds `8 * frame_step`. The drive
takes the first tick in the state whose engine accumulator has run as far; a
state the engine leaves sooner is re-run on the same stream and sampled on its
last tick (`EngineBattle::age_short`). Without the gate a monster's approach
`0x19` or a Spirit band `0x47` scores the glide onto the actor instead of its
framing.

- **Clip gate.** The strike loop `0x1E` commits one clip per queued swing, so an
  age alone names the first swing that runs as long. For a party seat on a swing
  clip the drive also waits for the engine's current clip to equal retail's
  committed clip `+0x1D9` (art clips on their dynamic slot `0x10` / `0x11`,
  which both sides store).
- **Idle clip.** A party seat's idle `0` is not gated - between the approach and
  the first strike retail commits it and the engine holds the walk clip - except
  in the return state `0x20`, whose first hold waits while the attacker's
  `+0x1D9 != 0` (`0x801E54EC`). A capture reading `0` there is past the last
  swing and its accumulator counts from the idle commit; ungated, the sample
  lands inside the last art clip (`player_steal_skeleton_banner`,
  `rim_elm_gimard_seru_capture_before`).

**Three draws the drive aligns to the capture** while the engine holds the
capture's state:

| Draw | Retail word | Roll | Alignment |
|---|---|---|---|
| Framing style | `ctx[+0xD]` | rolled by the action seed; the post-strike cases fork on it | set to retail's. Not inside the capture band: `0x70` pins the style to `1` without re-arming a framing, so a band capture's camera was placed under the rolled style |
| Yaw half-turn | `ctx[+0x6DA]` | a party attacker's first swing-clip commit re-seeds it to `(rand() % 2) * 0x800 + 0x280` (`FUN_8004E13C`); cases 6 to 8 film from the side that coin picks | `BattleCamera::align_action_yaw_half`, from the seat's seed pass to the capture's state; the drift is left to the engine |
| Track coin | `ctx[+0x26D]` | `FUN_8004E13C` stores `rand() % 2` on every clip commit whose header byte `+0x87` is non-zero; it picks the per-art track column and the `0x200` offset in case 8's dead-target yaw | `BattleCamera::align_phase_cursor` |

**Past the end signal.** Once the `0x5A` gate raises `DAT_8007BD71 = 0xFE` the
action SM is no longer stepped: `ctx[+0x07]` reads `0x5A` and `ctx[+0x13]` the
pose actor through the whole results sequence, so the state names a span of
several hundred vsyncs. Such a capture is placed by the sequencer's own words:
the phase word `_DAT_8007BD2C`, the phase halfword `ctx[+0x6CE]` and the results
hold `gp+0xA54`, against `World::battle.victory` on the same pose actor
([battle](../../subsystems/battle.md#battle-end-retails-way---the-results-sequencer)).

The Done band is placed the same way. Its continuation `0x52` holds for its
countdown `ctx[+0x6D8]` (`0xB4` frames after an absorb), so a `0x52` capture
waits for the engine's countdown to run down to retail's. The fade-down `0x51`
ticks the same word (the `0x3C` tail timer `0x50` seeds) and is placed by it,
not by the accumulator: in the Done band the accumulator counts from whichever
idle or return commit the acting actor's clip lengths put last, and an engine
whose actor committed nothing since its cast clip reads it far past retail's.

**A monster's capture-class cast mid-load (`SpanGate::CaptureFade`).** The
capture band's `0x6E` and `0x6F` wait on the disc: `0x6E` on the CD-ready poll
`FUN_8003DE7C(1)` (`0x801E4F08`), `0x6F` on `FUN_8003F2B8(1)` (`0x801E5024`)
while the drive seeks the monster's voice file ([audio](../../subsystems/audio/pcm-drive.md#the-capture-bands-seek)). A seed inside them stands on an idle drive (its
progress is not in RAM), so unheld it crosses both in a tick each. Retail's own words say how long the
reads took:

- every frame of either state calls `FUN_801D5854(ctx[+0x13], 6)`, whose
  prologue adds `8 * frame_step` to `ctx[+0x87C]`;
- `0x6F` ramps `ctx[+0x6D0]` down by `16 * frame_step`, a word `0x70` leaves
  alone;
- the yaw counter `ctx[+0x6DA]` counts from the seed (the seed stores `0x800`,
  the SM's prologue adds about one a frame unless the Battle Camera option is
  Far), where the accumulator counts only from the caster's last clip commit.

The corpus, its in-process seed and its image child alike, keeps PCSX-Redux's short `0x6F` hold,
not the modelled seek (`CastFxState::capture_seek_recorded`): every monster cast's camera row was
measured on it, and on the modelled seek `78` rows fell (`0.83..0.998`). The steer decides the rest. The drive holds the engine's polls busy (`BattleDrive::steer`) until its depth
has come down to retail's (for a capture past `0x6F`, until the pass whose ramp
lands it: `0x6F` ramps before it polls, so retail's exit pass ramped too, and
released a pass late the engine cut every `0x70` shot one ramp step deeper -
`cort_evolved_final_crisis_mid_cast` TR z `26` short on the per-vsync cadence, `77` on
the battle-frame cadence; on that cadence the replay's fixed step can still land
its last ramp up to a pass short of retail's own mixed-step lattice, so the
depth is stood on retail's before arm 0 cuts on it), its accumulator has run as far through `0x6E` as
retail's (less what the `0x6F` frames still to come add), and the yaw counter
agrees. The counter is compared as the releasing pass will leave it: that
pass drifts it in the SM's prologue before its poll, so a hold released on
the counter's current value let `0x6E` out one drift late
(`battle_rugi_berserker_2_spore_gas_mid_cast` read counter `2076` against
retail's `2072`, its case-6 yaw endpoint `4` off and outside the glide
alignment, camera `.940`; released on the pass's value it reads `2072` and
`1.000`, and `battle_map01_gomboo_steal_mid_cast` `.986` to `1.000`). A `0x70`
capture's counter is stood back by its ticks inside the band, which already
counts that pass, and keeps the plain compare. The yaw matters under retail's ease-out camera: the three Delilas
specials (`che_delilas_megaton_press_mid_cast` and its two siblings) sit `34`
frames further into the wait than the accumulator shows, a fifth of a turn of
yaw. Held so, the engine lands where every such capture is framed - pitch `0`,
`TR y = 0x500`, focus on the caster's seat.

The accumulator can also be older than the action. Only a clip commit zeroes
it (`FUN_8004AD80`, `sw zero,0x87c` at `0x8004BF74`), and a monster's
capture-class cast commits none on its way into the band: the seed pass calls
`FUN_801EFE44` and the framing, neither of which stages a clip, and the cast
begin's capture route stores `0x6E` at once. Its accumulator then counts from
the caster's last idle commit or wrap, wherever the idle loop stood when the
action began. The counter does count from the seed's `0x800`, and gains at
least a unit a display frame where the accumulator gains exactly `8`, so a
capture whose accumulator has run more frames than its counter has units
since the seed is one of these (`accum_predates_seed`), and the counter alone
places its hold. `battle_korb2_mage_void_accessories_mid_cast` reads
accumulator `384` (`48` frames) against counter `0x820` (`32` units): gated
on both, the engine held `0x6E` until its own clip age, which leaves the
idle loop's natural-end wraps out, reached retail's reading of it; its counter ran `18` to `24` units
past retail's, and its camera had landed where retail's is still turning
(yaw `1117` against `1257`). The landed camera put the second monster
between the eye and the caster, drawn as the near-camera ghost
([`FUN_8004DC68`](../../subsystems/battle-actor-rendering.md#the-near-camera-ghost-pass-fun_8004dc68),
mode `3`): a large dark translucent body behind the caster. Retail ghosts
the same slot on that frame (`+0x8 = 0x83000000`), out of its shot.

A `0x70` capture inside a module arm's own shot (a director's `FUN_801D829C`
call, built once: `0x70` arms no framing) is aligned as a summon module's is
(`BattleCamera::align_module_shot`), on both the headless seed and the image
child, when that aligns more of the pose than the glide-origin align, which
compares a chase glide's endpoint and misses a module shot's. Its displayed
frame then walks the RAM's table back on the table's own increments, as a
`0x6F` capture's does, once retail's module has left arm 0 (`ctx[+0x279]`
past `0`) and the table still walks on its angles or focus
(`module_shot_walking`; a drift moves TR alone, so a table home on those has
finished). Walked back on the re-arm's share instead, the Koru captures
(PROT 0962) stood the displayed pose `64` yaw units round of the frame on
screen (`image` `.789` to `.579`).
`battle_map01_lippian_kiss_of_death_mid_cast` (PROT 0955 arm 1, the arm-0
shot one pass in) reads camera `.916` to `1.000`, image `.704` to `.886`;
`zeto_call_wave_mid_cast` (PROT 0946 arm 2, on arm 1's `0x100`-frame pan)
reads `.998` to `.996` on the table's walk.

An arm that builds its shot on **every** pass, ahead of its countdown gate,
is the exception: the table the RAM holds was built on the RAM's own pass, so
each pass before it stood the re-arm's wider share back, as a framing re-armed
every pass does (`capture_shot_rearms_every_pass`: Scythe Wind's arms 3 to 5,
Bloody Horns' 3 to 6, each with its `FUN_801D829C` call ahead of the hold;
[cast-module](../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0951-scythe-wind)).
`battle_dohaty_nova_v2_scythe_wind_mid_cast` sits in arm 4 at step `4`, TR z
`2940` with `80` to go at `10` a unit: two passes back on the table's own
increments it stands at `2860`, on the re-arm's share at `2840`, and the image
reads `.860` and `.982`. A scan of the displayed pose along the table puts
the best frame there (`.997` at ten units back, `.860` at eight). Grade
`disassembly` + `capture`.

A word the walk back finds on its endpoint is the one it cannot walk: the newer
pass may have landed it. `battle_tunnelb_nova_scythe_wind_mid_cast` holds arm 4's
focus x on the victim's pin (`-788`) with increment `0` on the RAM's pass, while the
task the pass before armed carries increment `1` toward it, so the word stood off its
endpoint when that pass armed, somewhere in `-784..-787`. Arm 4 itself names it: arm 3
framed the caster's pin (`0x801F89DC`, `-709`) and left with its countdown on zero,
adding `scalar << 7`; arm 4 drains `scalar * step` ahead of each re-arm, so the
countdown's `768` counts eight step-`4` passes, and the focus x walked
`ceil(gap / 0xC) * step` a pass from `-709` stands at `-785` two passes back
(`scythe_wind_arm4_focus_x`). The rest of the pose is the walker tasks' (yaw `350`,
TR z `3085`, focus z `-506`); `image` `.7379` to `.9998`. A sweep of the other
components had read `.8092` at TR z `3095`, focus z `-502`, each of them leaning
against the focus x the endpoint had moved.

`battle_map01_lippian_kiss_of_death_mid_cast` is the open case of the other
kind. Arm 0's twelve-frame shot (TR z `301` a unit, `3005` to go) was built
two units before the RAM, so the display, two passes back, predates the shot
and stands on the table `0x6F` armed before it; the walk back on the shot's
increments carries it six units (`image` `.903`). Scanned along the same line
the frame reads best four units back (`.945`, TR z `5812`, yaw `3670`), one
pass past the shot's origin. The RAM no longer holds the earlier table, and
the newest history entry (`0x2BC`, the clamp) cannot be the step of the pass
that walked two units, so the pass steps are a second unknown. A retail film
of the band's entry across arm 0 would place both.

The band has a third clock the hold does not reach: the backdrop pair's
depth-cue weight, the stage's darkening. `FUN_80050120` ramps the records'
`+0x78` by `step << 6` a pass while `ctx[+0x243]` is up, and the cast begin's
capture route raises it behind the `0x6E` store (`0x801E44FC`), so it counts
from the band's entry. Retail's cast begin waits several passes before that
store where the engine's leaves at once, so with the accumulator and the
counter held to retail's the engine's weight has run further
(`battle_noaru_gilium_lv2_thunder_storm_mid_cast`: retail `0x6C0`, the engine
on the indoor ceiling `0x800`). A capture-band phase stands the weight on the
capture's word (`RetailBattle::capture_band_backdrop_cue`,
`World::seat_battle_backdrop_cue`; `LEGAIA_BATTLE_BACKDROP_CUE` for the image
child). The image child takes the weight the displayed frame drew: `64` a
vsync of the display lag less, since the ramp runs every pass the latch is
up, unless the word sits on a ceiling (`RetailBattle::displayed_backdrop_cue`).
The Spirit / Item band past its pre-arm (`0x3D..=0x40`) seats the word the same way: `0x3C` raises the
latch and `0x3D` waits out the caster's idle, so the weight carries that idle's phase, which a replay does not
reach (`battle_deene_garnet_heal_mid_cast`: retail `0x500`, the replay on `0x800`, `image` `.77` to `.93`).
The yaw counter runs through the same wait with no store of its own, so the band takes retail's word on the seed's
`0x800` rung however far the replay's has drifted (`ActionSteer::rung`; `battle_bubu2_spoon_heal_mid_cast`: retail
`2064`, the replay `2136`, `image` `.70` to `.996`).
The pin holds through the wait `0x3D` too, not only in the capture's own state: the clip commit that ends the
wait zeroes the accumulator an `Age` gate counts, so the replay can meet its gate on the very pass that enters
the capture's state, and the drive stops before steering there (`battle_garmel_vera_v2_heal_mid_cast`: retail
`2060`, the replay's wait `36` passes longer, `camera` `.875` to `1.000`).
That capture's `image` reads `.414` to `.805` on the RAM's word and `.986` on
the displayed one.

A weight on its ceiling in that band may have got there inside the display
lag. The yaw counter dates it: it leaves the `0x800` rung beside the latch and
climbs `4 * step / 3` a pass, so walked back down the frame history's steps it
counts the vsyncs the latch has been up
(`RetailBattle::spirit_band_ceiling_backdrop_cue`).
`battle_taiku_topaz_hyper_heal_mid_cast` holds `0x800` under counter `2093`,
thirty-four vsyncs where the ceiling takes thirty-two, and the frame on
screen, seven vsyncs back, drew `1728` (`image` `.7657` to `.9980` exact).

A cast's exit leaves the weight falling `64` a vsync, and a capture a few
passes later holds `0` where the frame on screen still drew some. The ambient
base dates the exit: the summon and capture bands' exits write `0x21` a
channel as they clear the latch (`0x801E4E8C..0x801E4EA4`,
`0x801E5214..0x801E5248`) and the base climbs `2` a vsync from there, so an
odd base stands `(base - 0x21) / 2` vsyncs past it. The ceiling the weight
left is the one spent by the RAM's pass yet not by the displayed frame's
(`RetailBattle::cast_exit_backdrop_cue`). `zora_glare_petrify_post` holds
base `0x67` over weight `0` on two step-`3` passes of lag: thirty-five vsyncs
past the exit, the outdoor ceiling `0x800` spent at the thirty-second, `192`
on screen. Without it the backdrop reads a 5-bit step bright over the top of
the frame (`image` `.5675` exact, `.9612` with it; `.6299`, `.7600` and
`.7462` on `64`, `128` and `256`).

A monster's magic band seats the same word: the clip commit raises the latch
(`0x8004E2C0`), so the weight and the ambient base run from there, and a frame
the RAM holds after a clip's first passes drew both a display lag earlier
(`RetailBattle::displayed_ambient_base`, `LEGAIA_BATTLE_AMBIENT_BASE`). This is
what the ice stage's `battle_noaru_*` casts were reading darker than retail.

A monster's Spirit / Item band (a class-0 Heal routed to `0x3C`) seats the ambient
base the same way. State `0x3C` raises the latch (`0x801E3B68`) and `0x3D` holds
until the caster's idle reaches its natural end, so how far the base has dimmed
by the gate is the caster's idle phase at the seed, which the replay's own rounds
decide: a harness seat, not a ramp the engine runs wrong.
`battle_garmel_vera_v2_heal_mid_cast` holds base `0x38` (nine vsyncs of dim, its
backdrop weight `576` agreeing), where the replay, its wait `36` passes longer,
had sat on the floor `0x20` and drew the ground at half retail's brightness.

Every other action capture reads both off the same clocks. While the latch is up
`FUN_80050120` raises the weight `64` and lowers the base `8` a vsync from one
start (`0x80050600..0x80050714`), so a weight short of its ceiling counts the
vsyncs since, and the base must agree with it
(`RetailBattle::displayed_dim_vsyncs`). The displayed frame stood the display lag
less: `battle_jou_vera_v3_heal_mid_cast` holds weight `960` and base `0x20`, and
shows `0x38`. With the latch down the base climbs `2` a vsync
(`0x80050714..0x8005075C`), so the frame on screen was darker (`koru_pre_*`: `0x44`
in RAM, `0x38` on screen). Most of these are one 5-bit step over the ground, which
only the `exact` share sees.

A weight on a ceiling dates nothing, but it still bounds the base: a base on the
floor `0x20` under a weight of at least `64 * (12 + lag)` has sat there since
before the displayed frame, and is seated as read.
`battle_uru2_nurga_heal_mid_cast` holds weight `0x800` over base `0x20`, where the
replay's own dim, two vsyncs short of the floor, drew the ground at `0x30`.

A capture past the band's start read its counter that many ticks into `0x70`
too, so for a `0x70` gate the hold stands short of retail's counter by the
module ticks the band takes to reach the gate's arm and countdown
(`capture_band_ticks_to_arm`: the capture director's or countdown table's own
walk, run from a default state). Mystic Shield's arm-0 shot
(`cort_mystic_shield_mid_cast`, `34` vsyncs into its `0x40` frames) tweens the
yaw from where `0x6F` left it, so held to the capture's whole counter the
engine opened the shot `42` units further round (yaw `56` against retail's
`14`, camera `.986`); held short, it reads `22` (camera `1.000`, image `.993`
to `.999`). The eight units left are the counter rate, not the shot: the
capture's own tween table (pitch `288` of `0x200` at `8` a vsync, yaw `14`
at `2` a vsync onto `0`) puts retail's arm-0 shot `36` vsyncs in, opening
from yaw `86`. The replay opens from `94` because the hold stands the counter
`35` band ticks short, and retail's counter climbed `43` units over those
vsyncs. The counter gains `4 * step / 3` a pass, more per vsync at steps `3`
and `4` than at `2`, and the band ran part of that span at a higher step
than the replay's `2`.

A walk-in body that stores its own counter rung on arm 0 (PROT 0951 and 0952,
`capture_approach_yaw_base`) leaves no seed clock behind it: past that arm the
word counts the walk from `0x200`. Such a capture gates on neither the counter
nor its half-turn coin (`seed_plan::yaw_counter_reseeded_by`). Read as the seed's
clock, `battle_tunnelc_xain_bloody_horns_mid_cast`'s `514` held the replay's
`0x6E` for some `500` ticks and flipped the coin to `4`, so its band framed
`0x200 - 3000` where retail's framed about `0x800 - 3000`, half a turn round.

The engine's side of the accumulator test is its clip age
(`BattleCamera::clip_age`): the accumulator with a looping clip's natural-end
re-commits left out ([placing the phase](battle-phase.md#placing-the-phase) for the action
gates, which read the accumulator). A caster that idles through the band restarts
the accumulator at every wrap of its idle, on the engine's own clock, so read
raw the engine's could wrap just as its yaw counter came due:
`zora_glare_petrify_pre`'s `0x6E` waited out a whole idle cycle and reached the
capture fourteen counter units past retail's `0x848`, the yaw fourteen units
round. On the clip age the yaw counter places it to the unit.

A capture taken in `0x6F` also lands the engine's camera step on the tick its
ramp reaches retail's depth. Retail ramps `ctx[+0x6D0]` and arms case 6 on the
new depth in the same pass (`0x801E5014` / `0x801E501C`); the engine ramps a
vsync at a time and steps its camera every frame step on its own phase, so
its gate tick could frame the depth one ramp step behind
(`zora_glare_petrify_pre`: TR z `4633` against `4608`). The drive moves the
camera's step phase onto the landing tick (`BattleCamera::sync_step_phase`).

What a `0x70` capture still reads is the cast module's own shot (Cort's Ultra
Charge pulls out to `TR (0, 3072, 7315)`), which the body's camera director
arms ([cast-module](../../subsystems/cast-module.md)); a body with no director
holds the case-6 pose `0x6F` left. A `0x70` capture of a module whose countdown
the engine directs carries the module arm `ctx[+0x279]` and the countdown word;
the phase is held until the engine's module sits in that arm with its word run
down as far, which places the module's shot in flight.

On the battle-frame cadence that word drains `scalar * step` a pass, so the
replay's countdown stands on a lattice of whole passes from the arm's start,
and so does the caster's clip cursor, counted from the same pass. Retail's
frames run the step their own cost sets, and the paging and stream-in that open
the band run long, so a capture can sit half a pass off it:
`cort_guilty_cross_mid_cast` holds arm-1 word `456` and Cort's cursor `142` (rate
`4`), where the replay's step-`2` passes hold `464` / `448` and `140` / `144`.
On the arm's first pass the drive stretches one pass a step longer
(`World::stretch_battle_frame`, settled on the pass after), which moves both
clocks onto retail's; the gate then lands on retail's word, and the display-lag
retake two passes back on retail's displayed frame (`.952` to `.960`, the
per-vsync replay's `.961`).

**Ahead of the seed pass (`SpanGate::Landed`).** `0x00`, `0x0A` and `0x0B` run
before the seed pass copies the next actor into `ctx[+0x13]` from `ctx[+0x274]`
(`0x801E2C50..0x801E2C5C`). A capture there reads the previous actor in
`ctx[+0x13]` - at a round's start, the last ring member - so its seat is
`ctx[+0x274]` instead. `0x0A` waits on the CD (`FUN_8003F2B8(1)`) for as long as
the actor's data takes. A capture whose tween table (`ctx[+0x118C]`) reads every
stepped component at its endpoint has sat there long enough for the far framing
to land: the drive holds the engine's wait until its own glide lands, and the
yaw - which case 9 passes through and nothing in `0x0A` writes - is aligned as
an orbit clock. `evil_medallion_rage_battle` is one.

## Special captures

| Capture | What the RAM holds | What the drive does |
|---|---|---|
| Taken on the killing blow | a party action in flight whose target already reads `0` HP. Seeded so, the fight ends at the first `0x5A` wipe gate before the swing starts | When no seed reaches it with the HP as read, the search re-runs with each such victim at `1` HP (`RetailBattle::action_victims`); the victim's HP is then read at the phase. The other members commit Spirit (`BattleDrive::Action`'s `spare`), since any swing kills a `1`-HP victim |
| The killing blow's body | a `0`-HP victim is no target, so the auto-target picks the next standing monster | The phase is held only with the acting seat on that target (`ActionSteer::target`); otherwise the search moves on to the `1`-HP re-run |
| A party wipe | a monster's action past the end signal with every seated member at `0` HP; the sequencer frames that monster (`ctx[+0x13]`). Seeded so, the first member to act ends the fight on its own wipe gate, and the results frame the member | The search runs first with the party at `1` HP (`RetailBattle::party_wipe_victims`) and the party on Spirit (`spare`), so the monster's replayed action makes the wipe; the party's HP is read at the phase. A wipe picks no win pose, so the monster's `+0x1DB` is not compared as one. `battle_jou_party_wipe_hold_retail` `phase` `0` to `1`, `image` unscored to `.996` |
| An absorbed Seru | the Done band's banner hold `0x52` carries the absorbed Seru in `ctx[+0x269]`, and the grant already prepended spell `seru + 0x80` to the acting character's list | The drive takes the spell back off that list on its first battle tick (`absorbed`), so the replayed kill's absorb lookup stages the banner instead of leaving `0x51` for `0x5A` |
| A strike past the self-heal gate | a monster Attack on HP `<= max / 3` with the latch `DAT_801C8FE0[i + 4]` clear, which the picker (`0x801EAD38`) answers with a `0x52` heal for ids `0x47`, `0x48`, `0x68`..`0x6A`. A harvest probe cut the HP at the prompt, after the round's setup had picked; live play cannot stand here. | The bars raise the latch (`RetailBattle::heal_gate_passed`, `:v`). Left clear, `battle_map03_heavy_grude_strike` healed on all forty streams and the next strike killed its lone Vahn: `phase` `0` to `1`, `camera` `.604` to `1.0`, `image` `1.0` |
| A landed roll | the steal caption (HUD element `0x5B`) or an absorbed Seru: the outcome of a `rand() % 100` the replay's stream does not share | The drive seeds the outcome (`BattleState::forced_steal` / `forced_absorb`): the roll still draws, and lands. Searched for across streams instead, any change to the swing's own draws (a damage term) decided whether the phase was reachable (`player_steal_skeleton_banner`) |
| A counterattack's HUD | a timed message up (HUD element `0x66`, hold `0x801F6964` non-zero) carries its overlay string and the hold left; a target plaque whose content word is zero carries that too (the strike loop's counter swap clears it) | The drive reaches a counterer's strike loop through the member's own turn, so it raises both when it holds the state (`ActionSteer::message` / `plate_cleared`). The text is read off the engine's own PROT 0898 image (`battle_vahn_tri_somersault_super`) |

## Monster casts the drive relies on

- **Capture-class specials.** Retail casts a monster's capture-class special
  (Cort's, Zeto's, Dohati's, the Delilas duels') through the capture band
  `0x6E..=0x71`, routed on the spell table's class byte. Every monster pick
  builds that record off the disc table (`World::monster_cast_def`), the seed's
  forced cast included, which is how the Cort and Delilas captures reach `0x6F`
  / `0x70`. Three behaviours sit behind it: Dohati's Chaos Breath arm 3 spends
  the caster's `+0x170` gauge the pick is gated on
  ([cast module](../../subsystems/cast-module/routine-catalogue.md#the-twelve-bodies-the-trampoline-map-names));
  Mystic Circle and Doomsday report done so the band leaves `0x70`; and Cort's
  Mystic Shield halves the party's damage until he is at half HP and keeps his
  Evil Seru Magic shut until then
  ([cast module](../../subsystems/cast-module/routine-catalogue-bodies.md#the-fourteen-trampoline-arms-that-are-the-bands-other-tick-bodies)).
  Neither boss fight involved is a scripted loss: no story flag 0 latch precedes
  `dohaty` P2[10]'s `3E FF 0A` (Dohati, monster `0x8A`) or `chitei2` P2[13]'s
  `3E FF 0D` (Cort, `0xB4`).
- **Plain cast clips.** Retail stages a monster cast's clip as the tag-`0x23`
  archive entry its pick walked to (`FUN_801E9FD4`, `sb s2,0x1e0(s4)` at
  `0x801EA540`), not an entry tagged with the spell id. The engine walks the
  same entries, which gives Gimard's Tail Fire its `0x2A` / `0x2B` chain after
  `0x29`
  ([monster animation](../../formats/monster-animation.md#action-tags-and-the-0x1ef-reaction-map)).
- **The walk keeps going past its match.** The picker's stores fall through
  to the loop bottom (`0x801EA948`), so every later tag-`0x23` entry matches
  again and the clip is the last one from the `k`-th on
  ([monster animation](../../formats/monster-animation.md#a-magic-picks-cast-clip)).
  The Tower Guardian's Windhash (`k = 0`) therefore plays entry `0x0B`, as
  `battle_tower_guardian_windhash_mid_cast` holds (`34 0B 0E FF`), not the
  first entry `0x0A`, whose hit landed on Noa on the first `0x2B` pass while
  retail's frame still shows her unhurt.

## Open cases

- **Zeto's waves.** The forced cast is armed but never consumed inside the
  budget - the monster pick that would take it is not reached on Zeto's seat -
  so `0x70` is not reached. Why is open.
- **An Auto pick's queue.** `noa_levelup_fight_pre`'s Noa holds the
  committed queue `0D 0C 0F 0F` over a record band of `0F 0F 0F 0F`: no
  input confirm wrote it back (`FUN_801DA59C`, `0x801D22BC`), so the round
  start's Auto pool arm (`FUN_801F0450`) built it from weighted `rand()`
  picks. Landed on those bytes, the replay strikes three times before Gobu
  Gobu's knockdown (`9`, `19`, `31` accumulated) where retail's frame shows
  `2 HIT`, `TOTAL 19`, and both bodies stand further off retail's ground
  (`image` `.832` to `.759`), so the drive keeps the engine's own picks. Why
  retail's strike loop ends after the second hit is open.
- **A frame older than the surface.** `arts_input_start_gala_nail` sits in
  the arts entry `0x50` with all thirteen HUD glide records at `elapsed`
  `0` against a display lag of six vsyncs: the entry opened on the
  capture's own pass, and the frame on screen is the Auto / Command prompt
  `0x78`, with retail's member close-up already landed. Driven to the
  prompt instead, the engine frames the prompt's target (case `1` on the
  member's `+0x1DD`) rather than the close-up (`image` `.866` to `.255`),
  so the drive keeps the entry's frame until that framing is settled.
- **A stream that reaches on the wrong swing.** `battle_map01_frog_strike` holds
  the queue `06 06 06` at strike cursor `2`, on its first clip `0x06` at
  accumulator `16`. Nothing was spent: the pass after a commit reads the next
  byte, so a first swing past its commit pass reads `2`, and played forward
  under `autorun_melee_string_trace.lua` the state runs all three swings
  (reactions at vsyncs `36`, `108` and `179`). A replay that drew `07 06 ff`
  stops its cursor on `2` under the second swing and meets clip, age and cursor,
  drawn on Vahn's reaction with his HP down (`image` `.866`). The gate now also
  takes the queue under the cursor (`ActionSteer::played`), and a capture no
  stream reaches on those picks runs the strike-stream fallback at any
  accumulator: the frame reads `.946`, HP `178` and no spark.
  What remained was the Lippian left of the Frog, opaque on the displayed buffer
  and absent from the buffer after it. It is the near-camera ghost, not a dim:
  the ghost pass reads the pose one pass behind the one a frame draws under
  ([battle-actor-rendering](../../subsystems/battle-actor-rendering.md#the-near-camera-ghost-pass-fun_8004dc68)),
  so the displayed frame's bits come from one pass further back than its pose.
  The image child takes them there (`LEGAIA_BATTLE_GHOST_POSE`,
  `displayed_ghost_pose`), and the frame reads `.991`. In the capture band
  `0x6E..=0x71` the child runs the pass on that pose even when its camera took
  only part of retail's: there only the near-camera test sets a bit, and the
  test reads the pose it is handed. A magic-band frame keeps the replay's bits, which its row arm set. A strike on its first
  case-7 arm holds the shown pose instead: the arm's yaw sits `0x700` past its
  endpoint, and the pass before it belongs to the case-6 framing that had all
  but landed there.
  The hit count is not the cause: a
  [`--physical` recording](../cast-sequence-oracle.md#a-monsters-physical-attack) of
  the strike folds one HP drop on each side.
- **Seat and timing.** A pick no seed reproduces (a monster's plain strike on a
  given seat) can run out of budget or end the fight first.
- **A fading body retail does not draw.** `player_steal_skeleton_banner` holds
  the killed skeleton in its defeat fade - lanes `0xF0`, node colour
  `0x3C3C3C`, sunk `183` - and the frame's ordering table carries no packet
  for it. Its render node's `+0x42` reads `1`: the defeat sink raises it
  beside the height (`0x800504AC`), and the battle draw clips such a body at
  the stage floor ([renderer](../../subsystems/renderer/mesh-leaf.md#the-disc-does-ship-writers-of-0x42)),
  so a lying body `183` down is wholly under it. Both hosts clip it now; the
  engine's body had also been drawn **raised** by its sink, its height going
  into the placement unflipped.
