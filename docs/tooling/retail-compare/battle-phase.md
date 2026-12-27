# Battle states: placing the phase

Part of the [retail comparison corpus](../retail-compare.md): how the seed decides where in the
fight the capture was saved, and the channels that only battle states have.

## Placing the phase

The capture's command-flow byte `ctx[+0x06]` picks one of five plans
(`SeedPlan`):

| Retail `ctx[+0x06]` | Plan | What the engine runs |
|---|---|---|
| `0xFD`, `0x00`, `0x0A`, `0x0B`, `0x0C`, `0x14` | opening | nothing past the battle-mode flip; sampled there |
| `0x1E` | prompt | the opening to the first round prompt, then a fixed settle |
| a selection state above `0x1E` | menu | the pad path from the prompt to that surface, on the member cursor `ctx[+0x13]` ([driving to the phase](battle-drive.md)) |
| `0xFF`, summon band | cast | the capture's cast replayed ([replayed casts](battle-casts.md#replayed-casts)) |
| `0xFF`, anything else | action | the pad path through rounds until the action SM is in state `ctx[+0x07]` on seat `ctx[+0x13]` |

### Opening states

Everything below the round prompt belongs to the [battle-open
flow](../../subsystems/battle.md#the-battle-open-flow---ctx0x06-from-the-intro-timer-to-the-first-swing):

| `ctx[+0x06]` | Meaning |
|---|---|
| `0xFD` | SCUS battle init's own store (`FUN_80055B6C`, `sb v0,0x6(v1)` at `0x80055FA8`), before the overlay's init writes `0x00` |
| `0x0A` / `0x0B` | the intro timer |
| `0x0C` | control is with the boss stage module |
| `0x14` | the one-frame turn setup |

Every value decodes to the engine's `Idle`. An opening capture is compared with the engine before
its own opening has run, and its frame is taken there too (`BattleDrive::Opening`): the first
battle frame whose monsters are bound or, for a capture past the intro timer (`0x0C` / `0x14`),
the first one whose enemy-name labels have cleared.

The opening waits for a monster body only while the body is drawable or hidden
(`World::battle_body_hidden`), because the stage loader blanks the evolved Cort until his arrival.

The engine delays the menus of the opening as retail does ([the open's
timeline](../../subsystems/battle-command-flow.md#the-opens-timeline)): there is no round
start, prompt or pad input until the camera sweep and the name display are over. The
sparring fight's caption is raised at the same
round start, and the evolved Cort's arrival holds flow `0x0C`. The seed waits for the hold to end
before it counts ticks to a capture past the prompt.

### Entry sweep

The SCUS frame driver runs the [battle-entry
sweep](../../subsystems/battle.md#the-battle-entry-sweep) of the camera before the battle tick,
and an opening capture's `camera` channel reads it. The driver's entry counter `gp+0x330` shows
how far in each capture is:

| State | `ctx[+0x06]` | `gp+0x330` | Pitch | `TR` |
|---|---|---|---|---|
| `v0_1_battle_loading_tetsu` | `0xFD` | `0x84` | `60` | `(0, 1472, 6912)` |
| `s5_tetsu_battle` | `0x00` | `0xAF` | `16` | `(0, 2010, 3552)` |
| `gaza2_card_battle_init`, `cort_evolved_card_battle_init` | `0x00` | `0x97` | `60` | `(0, 2384, 5696)` |

An opening capture is taken once the engine's own sweep has run as far (`entry_sweep_reached`; the
counter is passed on the drive as `opening,<swept>,<counter>`). A counter of `0xFF` means that the
sweep is over and waits for the engine's to end.

The frame is taken on the engine pass whose counter is nearest to retail's, or on the
earlier of two equally near passes. The counter advances by the frame step, and retail's
step varies with load. For example, `s5_tetsu_battle` reads an odd `0xAF` on a step of `2`,
which the engine's even counter skips. Its case-2 glide has run six passes there (eye Y and
Z a third of the way from where the drift left them, `(10/12)^6`), which matches the
engine's pass at `0xAE`.

Every other battle capture was taken after the sweep, because retail's battle tick opens no prompt
under it. The seed therefore waits for the engine's sweep to end before it counts the first
prompt. The seed of a cast in progress is dispatched only at that prompt, after the name
display, and the image child's pad drive also waits until then.

The frame under the sweep is two passes older than the RAM ([a drive's
frame](displayed-frame.md)), and the counter moved in those passes. The image child therefore
takes an opening at the RAM's counter less the double buffer's lag (`displayed_lag_vsyncs`,
`RetailBattle::image_drive`): two passes for the PCSX-Redux boss openings, one for
`s5_tetsu_battle`, saved after the flip. The headless channels read the RAM's own counter. The two
differ most in the [battle-entry
fade](../../subsystems/battle-stage-camera/camera-opening.md#the-battle-entry-fade), which falls
`0xFF / 0x14` a vsync. In the two PCSX-Redux boss openings the fade's value is `25` in the
RAM and `102` (step `3`) and `76` (step `2`) on screen.

### Camera of a round prompt

A round prompt's camera can still be moving to its far framing. In the prompt's first
frames the camera follows the case-9 table that the round's opening armed, starting from
the close-up that the entry sweep (or the arrival module) left. While the menu buttons
unfold, the menu SM exits before the code that would arm case 9 again
([battle-hud](../../subsystems/battle-hud/round-glides.md#the-round-prompt-opens-on-a-glide)).

That table is linear. `FUN_801D829C` gives each component `ceil(|gap| / 0xE)` a frame, once, so
`gap / inc` on any component still short of its endpoint is the number of frames left.
`gaza2_card_first_menu` reads TR z `6750` on `7800` at `353` a frame (three frames left) and
`cort_evolved_card_first_menu` TR z `7294` at `255` (two). The displayed frame is the display lag
earlier (`RetailBattle::menu_glide_left`).

The engine's arm is put as far along on the captured frame (`LEGAIA_SEAT_MENU_GLIDE_LEFT`,
`BattleCamera::align_menu_glide_frames_left`), with its yaw left to the orbit. On the fixed settle
tick it had finished long before and framed the whole formation, where retail's frame is still
behind the leader's back. With this adjustment both states score `1.000`. The headless
`camera` channel uses the same adjustment at the RAM's own moment, with no display lag
(`RetailBattle::menu_glide_left_live`), because it reads the live pose.

The engine's arm starts from the pose that its own sweep left, so its increments differ from
retail's by a few percent (`gaza2_card_first_menu`: TR z `344` a frame against `353`), which is a
body's width on a close-up. The image child therefore uses retail's own table
(`LEGAIA_SEAT_MENU_GLIDE_POSE`, `displayed_menu_glide_pose`): each moving component's live word
less the lag's increments. A component that the table has finished keeps the engine's walk: pitch
reaches `32` at `3` a frame well before the translation ends, and the table no longer says when.

#### Remaining difference at the evolved-Cort prompt

It does not depend on the copied palette-cycling and texture-scrolling values. Removing
`LEGAIA_SEAT_CLUT_FX` or
`LEGAIA_SEAT_VRAM_RECTS`, or moving the hue add anywhere through `0..128`, leaves the frame's
score and error unchanged, so the flesh shell's palette is not on that close-up. It does
not depend on the leader's idle animation either (all party members are in clip `0` on
their displayed cursors, and one keyframe earlier or later scores lower). The geometry
differs: the arrival column's lower
ring is a few rows off on the left, and the floor edge at the lower right three or four rows low.
The camera pose itself is at its optimum (a quarter of one frame's increment in any component
scores lower).

### Arrival columns of the evolved Cort

A round-prompt capture of the evolved-Cort fight can fall at any point in the life of PROT
0968's crystal columns
([battle-command-flow](../../subsystems/battle-command-flow.md#what-the-two-boss-stage-modules-do-overlays-968--969)).
The columns run their own program and stay after the module has returned control. The fixed
settle tick cannot place it:
`cort_evolved_card_first_menu` has the first column early in its fade, ten vsyncs into the
prompt, and `cort_evolved_battle_first_menu` none.

**Time.** The seed reads the column's depth-cue level `+0x78` less the display lag's ramp
(`+0x90 >> 3` a vsync), or that the column has gone (`RetailBattle::arrival_cue`). The child takes
the frame on the engine's own column at that level, or once none is live
(`LEGAIA_CAPTURE_ARRIVAL=cue:<level>|gone`, `legaia_engine_capture::arrival_gate::ArrivalGate`).

**Level.** The first engine frame at or past the level need not be exactly on it. The columns ramp
`37` a vsync (`+0x90 = 296`). Retail's prompt frames under them run three vsyncs (`148`, `259`,
`370`) and the engine's two (`148`, `222`, `296`), so the frame taken for
`cort_evolved_card_first_menu`'s `259` holds `296`. The cue pulls the columns' packet
colours toward black, so that one vsync made the two columns' 200 blended quads two byte
units too dark
(`0xEC` for `0xEE` on the brightest row), a 5-bit step down on about a seventh of the frame. The
child sets the columns to the capture's own level on that frame
(`World::seat_arrival_cue`), which adds `0.151` to the `exact` score.
`LEGAIA_DIAG_ARRIVAL_CUE_UNSEATED=1` keeps the engine's level.

**Position.** The capture's own packets show the columns. The state's displayed buffer is the one
whose table the CPU is rebuilding, and the rebuild had not yet reached the columns' packets: 36 of
the additive layer's 40 `POLY_GT4`s and the subtractive layer's are there unlinked, with the
displayed frame's corners and colours ([reading a retired
table](../pixel-reasons.md#packets-that-remain-after-a-partial-rebuild)). Retail's corners are `0.73%`
farther from the screen's centre than the engine's on both axes (a similarity fit over 292 corners
with a residue of a third of a pixel). The camera's depth is not the cause: the pose stepped
`0.73%` in scores `.689`.

The columns stay where the boss was when they were created. The capture's column node has
`(0, 0, 800)` at `+0x14`, the formation position, while the boss's live pair `+0x34` reads
`813` by the prompt. The replay seeds the boss from the capture's RAM and then runs the
arrival, so its columns were at `813`. That is thirteen units too deep, at a distance of
some eighteen hundred from the eye. The seed reads the
node's position (`RetailBattle::arrival_pos`), and the child puts its columns there beside the cue
(`LEGAIA_SEAT_ARRIVAL_POS=x,y,z`, `World::seat_arrival_position`): `0.995` exact with every pixel
inside one 5-bit step. This only corrects the replay's history. No rule of the engine
changes.

**Later rounds.** A drive capture of the same fight was saved rounds after the columns, 
while the replay reaches its first strike while they are still there, so their dimmed
shells covered the frame (`battle_jou_cort_181_strike`, `.989`). A drive whose RAM has no
column removes the replay's on
the capture frame (`LEGAIA_SEAT_ARRIVAL_GONE`, `World::retire_arrival_spawns`).

### States that cannot be seeded

A battle state whose RAM does not describe a fight that can be seeded (the context pointer not yet
resident, counts out of range, an empty cell) stays in the report with a `battle not
seedable:` reason. It counts as a known limit and not as a seed failure.

## Frame step of a capture-band state

A capture-band capture whose whole frame history ran the default step uses it
(`RetailBattle::frame_step_seed`), because the [arm step
table](../../subsystems/battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is)
was measured on a single fight: `zeto_big_wave_mid_cast` ran arm 5 at `2` where the table
reads `4`.

**From which arm.** The history's sixteen entries are the newest sixteen passes, and a `0x70`
capture that its module countdown places (`RetailBattle::arm_counted_capture`) can be dozens of
passes into its arm. The step therefore applies from that arm on
(`LEGAIA_BATTLE_FRAME_STEP_PHASE`, `BattleState::frame_step_seed_phase`), and the band's opening
passes run on the engine's priced step, with the party's polygon count included
(`RetailBattle::replay_prices_party_step`). Those passes are slow in retail, because the CD
waits `0x6E` / `0x6F` read the disc while the whole party is drawn, and the module arms
before the capture's start with those frames in the ring.

**Example.** `kor_shade_pre_fatal_decision`'s recording, whose frame at the word `424` is
`battle_kor_shade_fatal_decision_mid_cast`'s display to the pixel, costs `503..627` hblanks a
frame from `0x6E` to arm 1's fourth pass and runs step `3` through arm 1's nineteenth. Its arm 1
drains the word `512` to `-8`, and arm 2 opens on `1016`. When step `2` was used from the
first pass of `0x70`, the replay's camera matched, because a module shot is tweened on the
countdown. Its bodies and the backdrop record are ticked with the frame step from arm 0,
and they were one pass behind. The still's display matched the replay one pass nearer the
gate (`exact` `.4869`, `.9838` with the gate moved a pass
on). On the recording's own steps the gate is retail's and the still scores `.9838`. On the
engine's priced band it reads the same, `zeto_call_wave_mid_cast` scores `.9998`, and
`zeto_big_wave_mid_cast`, whose frame is the camera alone, stays at `1.0`.

**The pass that enters the arm.** For a capture-band seed the step applies from the first pass
that enters the capture's arm, not from the pass that stores the arm's phase
(`LEGAIA_DIAG_FRAME_STEP_PHASE_ENTRY`, `BattleState::frame_step_seed_phase_on_entry`). That pass
runs the arm before it, and a recording keys each frame on the phase the frame opened with
([frame step of a track
line](../cast-sequence-oracle/camera.md#a-frames-step-belongs-to-its-own-pass)). The same holds
for a capture whose ring ran one step other than the default all along
(`RetailBattle::capture_band_image_seed`): its seed is the capture arm's step, and the passes
ahead of it are priced. `battle_teien_berserker_stone_circle_mid_cast` seeds arm 1's `4`. Its
recording (`teien_berserker_pre_stone_circle__B9`) runs `0x6E`, `0x6F` and arm 0 on step `3`, and
arm 0's pass seats the charge record `0x801F8218`, whose spin (`+0x82 = 64`, `rate * delta >> 6`
a pass) takes `24` there. Each mist column the charge seats later (`0x801F8238`, one every six
passes) keeps the charge's yaw of its seat pass. Held at `4` from `0x70`'s first pass, the charge
turned `32` on that pass, and every column stood `8` units round from the state's
(`2776` against `2768`): `8223` pixels differed, all of them `+-1` steps of the translucent wall.
On the priced arm 0 one pixel differs.

**The band's opening on the census.** The image child's lead-in prices its passes on the
action-state table until the capture's gate (`LEGAIA_LEADIN_TABLE_COST`), and for a capture-band
seed it gives over to the census where the drive's acting seat enters the band
(`LEGAIA_DIAG_LEADIN_BAND`, the pager `0x6E`). The table has no row for the CD holds `0x6E` /
`0x6F`, and the default full-party row (`595`, a PCSX-Redux reading) over Mednafen's poll share
priced each pass at `647`, step `3`. `cort_evolved_final_crisis_mid_cast`'s Mednafen ring holds
the late `0x6F` passes, arm 0 and arm 1 at `333..390`, all step `2`, and the census prices the
same passes at `378..391`. On the census `cort_mystic_circle_mid_cast` runs arm 0 on step `2`
and differs from its state by `13` pixels (`5374` held at step `4` from `0x70`'s first pass,
`2637` on the table). `cort_evolved_ultra_charge_mid_cast`'s camera scores `.998` (eye z `7283`
against `7315`, the same pixel count): its ring is arm 1's clamps alone, and the arm-0 step the
census gives it is not the one retail ran. Most of the still's loss is that pose: moved by
`still-camera-fit.py`'s best nudge (TR y `-2`, TR z `+6`, focus y `-1`, focus z `-6`), it
differs from retail in `2852` pixels where it differs in `15682` as seated. Cort's clip cursor
does not move it. The register files the pose as the cause
(`ultra-charge-shot-arm0-step`). A PCSX-Redux capture-band still reads the same either
way; a PCSX-Redux capture seeded on the default step keeps the table.

**The `0x6E` passes the census sees are the drive's hold, not a read.** On the census
`battle_kor_shade_fatal_decision_mid_cast` prices its `0x6E` passes at `622`, `619`, `554`,
`465`, then `330` or so, and the still differs by `35995` pixels (`2` on the table). The first
four track the recording (`kor_shade_pre_fatal_decision__5F`: `514`, `627`, `603`, `611`, `503`),
and the film of that recording prices the same passes at `504..651` on the census. The cheap
passes are ones retail never runs: the recording holds `0x6E` for six passes, and the child's
battle drive holds it for about forty more (`sound_bank_ready` down,
`legaia_engine_capture::battle_drive`) until the capture's camera accumulator and yaw counter reach the
state's. No CD-read term is missing from the census: the PCSX-Redux enemy films that hold `0x6E`
eight or nine passes on a cheap scene (`nilboa_koru_pre_*`, `nivora_duel_pre_megaton_press__7A`,
`kor_ghost_knight_pre_v_windhash__57`) price them flat at `355..386`, the same as their `0x6F`
and first `0x70` passes, while the module read is in flight. The hold's price is the open
question for these stills, not the pager.

**Until which arm.** The child names the capture arm (`LEGAIA_DIAG_FRAME_STEP_SEED_ARM`,
`BattleState::frame_step_seed_until`). Once the module leaves that arm, the band's arm
tables and the ring set the step of each pass again, and when the state ends the ordinary
step returns. Without this limit, a cast channel that continues past the gate ran every
later arm with the capture arm's step. The seed of `cort_mystic_circle_mid_cast` is arm 1's
`4`, and its recording runs arm 3 with step `3`. With `4` throughout, the replay started
arm 4 two vsyncs early, and every ray sound played early
(`cast_core` `.9674`, `.9770` with the limit).

## Battle channels

| Channel | Score |
|---|---|
| `enemies` | fraction of retail monster seats that have the same monster id in the engine |
| `enemy_hp` / `battle_party` | fraction of equal HP, max HP, MP and max MP fields over the retail combatants; max MP is each seat's own `+0x152` on both sides |
| `phase` | 1 when the engine's command-flow state equals retail's `ctx[+0x06]` decoded to the engine's band - and, for a replayed or driven action, the same action-SM state on the same seat; for a driven menu, the same member |
| `bgm` | retail's track word against the field track the engine will resume ([the track word in battle](battle-casts.md#the-track-word-in-battle)) |

`scene`, `mode` (engine `Battle`), `camera`, `flags`, `inventory` and `image`
keep their field meaning. Current HP and MP are seeded, so a miss there is something that
the settle window changed. The maximum values are the real check, because the engine
computes them from the character records and the monster archive.

Some states contain values that the battle channels do not score. The detail lists both
values:

- **`resident_patch` states** were made on a patched disc and replay that build's executable;
  their `enemy_hp` / `battle_party` details say so. One patch effect is recognised and not
  flagged: under a `shiny-seru` resident patch, a monster maximum that reads exactly the boost's
  `x135/100` (truncated) over the engine's disc value is the patch's write at battle init. The
  three `shiny_refactor_gimard_*` states have `133` over the disc's `99` HP and `27` over `20` MP.
  Any other difference on those states still scores.
- **`ram_injected` fields** (`p0.mp_max`) are values that a capture probe wrote into a
  combatant after battle init. Battle init copies each party record's maxima
  into its actor once (`FUN_80053CB8`), so if the probe writes the record later, the record
  has the probe's value and the actor keeps the old copy: `evolved_0x90_midcast` /
  `_0x91_midcast` (`autorun_evolved_cast.lua`) grant `999` MP into Vahn's record
  (`+0x108` / `+0x10A` / `+0x11E`) over an actor whose `+0x152` still reads `27`,
  and the engine, seeded from the record, reads `999`.
- **A party seat's maximum MP off its record.** Battle init copies the record's `+0x108` 
  into `+0x152` once, and Lapis Wave (`0x801F6D1C`) or Fatal Decision later changes only
  the seat's value. A replay seeded past such a cast never runs it, so the seed sets the
  seat to the capture's word
  (`RetailBattle::party_seat_mp_max_off_record`, the bar seed's `mp_max`):
  `battle_deene_lapis_strike` has `0` on every seat over records of `602`, `509` and `660`.
