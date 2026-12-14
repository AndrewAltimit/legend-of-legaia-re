# Battle states: placing the phase

Part of the [retail comparison corpus](../retail-compare.md): the seed plans keyed on the command-flow byte, and the battle-only channels.

## Placing the phase

The capture's command-flow byte `ctx[+0x06]` picks one of five plans
(`SeedPlan`):

| Retail `ctx[+0x06]` | Plan | What the engine runs |
|---|---|---|
| `0xFD`, `0x00`, `0x0A`, `0x0B`, `0x0C`, `0x14` | opening | nothing past the battle-mode flip; sampled there |
| `0x1E` | prompt | the opening to the first round prompt, then a fixed settle |
| a selection state above `0x1E` | menu | the pad path from the prompt to that surface, on the member cursor `ctx[+0x13]` ([driving to the phase](battle-drive.md)) |
| `0xFF`, summon band | cast | the capture's cast replayed ([replayed casts](battle-casts.md#replayed-casts)) |
| `0xFF`, anything else | action | the pad path through rounds until the action SM holds `ctx[+0x07]` on seat `ctx[+0x13]` |

**The entry band** is everything below the round prompt
([battle](../../subsystems/battle.md#the-battle-open-flow---ctx0x06-from-the-intro-timer-to-the-first-swing)):

| `ctx[+0x06]` | Meaning |
|---|---|
| `0xFD` | SCUS battle init's own store (`FUN_80055B6C`, `sb v0,0x6(v1)` at `0x80055FA8`), before the overlay's init writes `0x00` |
| `0x0A` / `0x0B` | the intro timer |
| `0x0C` | the boss stage module's baton |
| `0x14` | the one-frame turn setup |

Every value decodes to the engine's `Idle`, so an opening capture is compared
with the engine before its own opening has run, and its frame is taken there
too (`BattleDrive::Opening`): the first battle frame whose monsters are bound,
and for a capture past the intro timer (`0x0C` / `0x14`) the first one whose
enemy-name labels have cleared.

The engine holds every surface of the opening as retail does
([the open's timeline](../../subsystems/battle-command-flow.md#the-opens-timeline)):
no round start, prompt or pad until the sweep and the name hold are over, so an
opening capture's flow word reads no prompt either. The sparring fight's caption
hangs off the same round start, and the evolved Cort's arrival holds flow `0x0C`.
The seed waits the hold out before it counts ticks to a capture past the prompt.

**The entry sweep.** An opening capture's `camera` reads the
[battle-entry sweep](../../subsystems/battle.md#the-battle-entry-sweep) the SCUS
frame driver runs before the battle tick. The driver's entry counter `gp+0x330`
says how far in each capture is:

| State | `ctx[+0x06]` | `gp+0x330` | Pitch | `TR` |
|---|---|---|---|---|
| `v0_1_battle_loading_tetsu` | `0xFD` | `0x84` | `60` | `(0, 1472, 6912)` |
| `s5_tetsu_battle` | `0x00` | `0xAF` | `16` | `(0, 2010, 3552)` |
| `gaza2_card_battle_init`, `cort_evolved_card_battle_init` | `0x00` | `0x97` | `60` | `(0, 2384, 5696)` |

An opening capture is taken once the engine's own sweep has run as far
(`entry_sweep_reached`; the counter rides the drive as
`opening,<swept>,<counter>`), and a counter of `0xFF` - the sweep over - waits
for the engine's to end. "As far" is the engine pass whose counter lies
nearest retail's, the earlier on a tie: the counter advances by the frame step,
retail's step varies with load, and `s5_tetsu_battle` reads an odd `0xAF` on a
step of `2` that the engine's even counter steps over. Its case-2 glide has run
six passes there (eye Y and Z a third of the way from where the drift left
them, `(10/12)^6`), the engine's pass at `0xAE`. Every other battle capture was taken after the sweep,
since retail's battle tick opens no prompt under it. So the seed waits the
engine's sweep out before it counts the first prompt, the in-flight cast seed
dispatches only at that prompt, past the name hold, and the image child's pad
drive holds until then.

**A round prompt's camera can still be on its far framing's arm.** The
prompt's first frames walk the case-9 table the round's opening armed, from
the close-up the entry sweep (or the arrival module) left: the menu SM leaves
before its state arm, which is what re-arms case 9, while the chips unfold
([battle-hud](../../subsystems/battle-hud/round-glides.md#the-round-prompt-opens-on-a-glide)).
That table is linear - `FUN_801D829C` gives each component `ceil(|gap| /
0xE)` a frame, once - so `gap / inc` on any component still short of its
endpoint is the frames it had left. `gaza2_card_first_menu` reads TR z `6750`
on `7800` at `353` a frame (three frames left) and `cort_evolved_card_first_menu`
TR z `7294` at `255` (two); the displayed frame is the display lag earlier
(`RetailBattle::menu_glide_left`). The engine's own arm stands as far along on
the captured frame (`LEGAIA_SEAT_MENU_GLIDE_LEFT`,
`BattleCamera::align_menu_glide_frames_left`), its yaw left to the orbit. On
the fixed settle tick the engine's arm had landed long before, framing the
whole formation where retail's frame is still behind the leader's back:
`gaza2_card_first_menu` `0.634` to `0.921`, `cort_evolved_card_first_menu`
`0.338` to `0.930`. The headless `camera` channel takes the same seat at the
RAM's own instant, with no display lag (`RetailBattle::menu_glide_left_live`),
since it reads the live pose rather than the frame on screen.

The engine's arm sets out from the pose its own sweep left, so its increments
miss retail's by a few percent (`gaza2_card_first_menu`: TR z `344` a frame
against `353`), and at hundreds of units a frame that is a body's width on a
close-up. The image child therefore stands on retail's own table
(`LEGAIA_SEAT_MENU_GLIDE_POSE`, `displayed_menu_glide_pose`): each walking
component's live word less the lag's increments. A component the table has
landed keeps the engine's walk: pitch reaches `32` at `3` a frame well ahead of
the translation, and the table no longer says when.

The evolved-Cort prompt's residual does not move with its cycler or scroller
seats: removing `LEGAIA_SEAT_CLUT_FX` or `LEGAIA_SEAT_VRAM_RECTS`, or moving the
hue add anywhere through `0..128`, leaves the frame's score and error as they
were, so the flesh shell's palette is not on that close-up. Nor does the
leader's idle (the frame's party all hold clip `0`; their displayed cursors
are the seated ones, and a keyframe either way scores lower). What is left is
geometry: the arrival column's lower ring a few rows off on the left, and the
floor edge at the lower right three or four rows low, with the camera pose
itself on its optimum (a quarter of one frame's increment in any component scores
lower).

**The arrival's columns date a prompt capture.** A round-prompt capture of the
evolved-Cort fight stands somewhere in the life of PROT 0968's crystal columns
([battle-command-flow](../../subsystems/battle-command-flow.md#what-the-two-boss-stage-modules-do-overlays-968--969)),
which outlive the hand-back by their own program. The fixed settle tick cannot
place it: `cort_evolved_card_first_menu` holds the first column early in its
fade, ten vsyncs into the prompt, and `cort_evolved_battle_first_menu` none.
The seed reads the column's depth-cue level `+0x78` less the display lag's
ramp (`+0x90 >> 3` a vsync), or that it has gone (`RetailBattle::arrival_cue`),
and the child takes the frame on the engine's own column at that level, or
once none is live (`LEGAIA_CAPTURE_ARRIVAL=cue:<level>|gone`,
`legaia_engine_capture::arrival_gate::ArrivalGate`).

The gate opens on the first engine frame at or past the level, and that frame
need not stand on it. The columns ramp `37` a vsync
(`+0x90 = 296`), retail's prompt frames under them run three vsyncs
(`148`, `259`, `370`) and the engine's run two (`148`, `222`, `296`), so the
frame the gate takes for `cort_evolved_card_first_menu`'s `259` holds `296`.
The cue pulls the columns' packet colours toward black, so that one vsync of
ramp drew the two columns' 200 blended quads two units of a byte dark
(`0xEC` for `0xEE` on the brightest row), a 5-bit step down on about a seventh
of the frame. The child stands the columns on the capture's own level on the
gate's frame (`World::seat_arrival_cue`), `0.549` to `0.700` exact;
`LEGAIA_DIAG_ARRIVAL_CUE_UNSEATED=1` leaves the engine's.

The capture's own packets say so. The state's displayed buffer is the one
whose table the CPU is rebuilding, but the rebuild had not yet reached the
columns' packets in that buffer's pool: 36 of the additive layer's 40
`POLY_GT4`s and the subtractive layer's stand there unlinked, with the
displayed frame's corners and colours
([reading a retired table](../pixel-reasons.md#packets-a-rebuild-has-not-reached)).
Those packets also place the columns: retail's corners sit `0.73%` farther
from the screen's centre than the engine's on both axes, a similarity fit over
292 corners with a residue of a third of a pixel, and the camera's depth is
not it (the pose stepped `0.73%` in reads `.689`). The columns stand where the
boss stood when the drop seated them. The capture's column node holds
`(0, 0, 800)` at `+0x14`, the formation seat, while the boss's live pair
`+0x34` reads `813` by the prompt; the replay seeds the boss from the
capture's RAM and then runs the arrival, so its columns stand on `813`,
thirteen units deep of some eighteen hundred to the eye. The seed reads the
node's position (`RetailBattle::arrival_pos`) and the child stands its columns
there beside the cue (`LEGAIA_SEAT_ARRIVAL_POS=x,y,z`,
`World::seat_arrival_position`), `0.700` to `0.995` exact with every pixel
inside one 5-bit step. A harness seat: it undoes the replay's history, not a
rule of the engine's.

A drive capture of the same fight stands rounds past the columns, while the
replay reaches its first strike inside their life, so their dimmed shells wash
the frame (`battle_jou_cort_181_strike`, `.504` to `.863`). A drive whose RAM holds no
column retires the replay's on the capture frame (`LEGAIA_SEAT_ARRIVAL_GONE`,
`World::retire_arrival_spawns`).

The frame under the sweep is the one two passes older than the RAM, as
everywhere ([a drive's frame](displayed-frame.md)),
and the counter is part of what moved: the frame driver adds the frame step
to it every pass. The image child takes an opening at the RAM's counter less
the double buffer's own lag (`displayed_lag_vsyncs`, `RetailBattle::image_drive`):
two passes for the PCSX-Redux boss openings, one for `s5_tetsu_battle`, saved
after the flip. The headless channels read the RAM's own counter. The two
differ most in the
[battle-entry fade](../../subsystems/battle-stage-camera/camera-opening.md#the-battle-entry-fade),
which falls `0xFF / 0x14` a vsync: the two PCSX-Redux boss openings hold its
block at `25` and show `102` (step `3`) and `76` (step `2`). The opening
also waits for a monster body only while it is drawable or hidden
(`World::battle_body_hidden`): the stage loader blanks the evolved Cort until
his arrival.

A battle state whose RAM does not describe a seedable fight (the context
pointer not yet resident, counts out of range, an empty cell) is kept with a
`battle not seedable:` reason and counted as a classified limit, not as a
seed failure.

A capture-band capture whose whole frame history ran the default step stands on it
(`RetailBattle::frame_step_seed`): the [arm step table](../../subsystems/battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is)
is one fight's reading, and `zeto_big_wave_mid_cast` ran arm 5 at `2` where the table reads `4`.

That history is the capture arm's own: sixteen entries are the newest sixteen passes,
and a `0x70` capture its module countdown places (`RetailBattle::arm_counted_capture`)
can sit dozens of passes into its arm. The step it names holds from that arm on
(`LEGAIA_BATTLE_FRAME_STEP_PHASE`, `BattleState::frame_step_seed_phase`), and the
band's opening passes run on the engine's priced step, the party's census left on
(`RetailBattle::replay_prices_party_step`). Retail runs them dear: the CD holds `0x6E` /
`0x6F` read the disc under the whole party's draw, and the arms ahead of the capture's
open on those frames' ring. `kor_shade_pre_fatal_decision`'s recording, whose frame at
the word `424` is `battle_kor_shade_fatal_decision_mid_cast`'s display to the pixel,
costs `503..627` hblanks a frame from `0x6E` to arm 1's fourth pass and runs step `3`
through arm 1's nineteenth; its arm 1 drains the word `512` to `-8` and arm 2 opens on
`1016`. Held to step `2` from `0x70`'s first pass, the replay's camera met the countdown
(a module shot is tweened on it) while its bodies and the backdrop record, ticked on
the frame step from arm 0, stood a pass behind: the still's display matched the replay
one pass nearer the gate (`exact` `.4869`, `.9838` with the gate moved a pass on). On the
recording's own steps the gate is retail's and the still reads `.9838`; on the engine's
priced band it reads the same, and `zeto_call_wave_mid_cast` `.4953` to `.9916`, while
`zeto_big_wave_mid_cast`, whose frame is the camera alone, holds `1.0`.

The seed speaks for the capture arm alone. The child names that arm
(`LEGAIA_DIAG_FRAME_STEP_SEED_ARM`, `BattleState::frame_step_seed_until`), and once the
module leaves it the band's arm tables and the ring price the passes again, while the
state's exit still hands the frame back to the ordinary step. Held over the whole band, a
cast channel that runs on from the gate ran every later arm on the capture arm's step:
`cort_mystic_circle_mid_cast`'s seed is arm 1's `4`, its recording runs arm 3 on step `3`,
and pinned to `4` the replay opened arm 4 two vsyncs early, so every ray cue keyed early
(`cast_core` `.9674`, `.9770` released).

## Battle channels

| Channel | Score |
|---|---|
| `enemies` | fraction of retail monster seats whose id the engine seated in the same order |
| `enemy_hp` / `battle_party` | fraction of equal HP, max HP, MP and max MP fields over the retail combatants; max MP is each seat's own `+0x152` on both sides |
| `phase` | 1 when the engine's command-flow state equals retail's `ctx[+0x06]` decoded to the engine's band - and, for a replayed or driven action, the same action-SM state on the same seat; for a driven menu, the same member |
| `bgm` | retail's track word against the field track the engine will resume ([the track word in battle](battle-casts.md#the-track-word-in-battle)) |

`scene`, `mode` (engine `Battle`), `camera`, `flags`, `inventory` and `image`
keep their field meaning. HP / MP current values are seeded, so their misses
are what the settle window changed; the max values are the real check
(record-derived on the party, archive-derived on the monsters).

Two kinds of state carry fields the battle channels leave **unscored**, with
both values listed in the detail:

- **`resident_patch` states** were made on a patched disc and replay that
  build's executable; their `enemy_hp` / `battle_party` details say so. One
  patch effect is recognised rather than flagged: under a `shiny-seru` resident
  patch, a monster maximum that reads exactly the boost's `x135/100` (truncated)
  over the engine's disc value is the patch's write at battle init. The three
  `shiny_refactor_gimard_*` states hold `133` over the disc's `99` HP and `27`
  over `20` MP. Any other difference on those states still scores.
- **`ram_injected` fields** (`p0.mp_max`) name what a capture probe wrote into a
  combatant **after** battle init. Battle init copies each party record's maxima
  into its actor once (`FUN_80053CB8`), so a record poked later carries the
  probe's value while the actor keeps the copy: `evolved_0x90_midcast` /
  `_0x91_midcast` (`autorun_evolved_cast.lua`) grant `999` MP into Vahn's record
  (`+0x108` / `+0x10A` / `+0x11E`) over an actor whose `+0x152` still reads `27`,
  and the engine, seeded from the record, reads `999`.
- **A party seat's maximum MP off its record** is the fight's own: battle init
  copies the record's `+0x108` into `+0x152` once, and Lapis Wave (`0x801F6D1C`)
  or Fatal Decision moves the seat's alone. A replay seeded past such a cast
  never runs it, so the seed stands the seat on the capture's word
  (`RetailBattle::party_seat_mp_max_off_record`, the bar seed's `mp_max`):
  `battle_deene_lapis_strike` holds `0` on every seat over records of `602`,
  `509` and `660`.
