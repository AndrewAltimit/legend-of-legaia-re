# Divergence shapes: arrivals, tracks and cutscene captures

Part of the [retail comparison corpus](../retail-compare.md): differences on field states that
were captured during an arrival, a camera ease, a music change or a running cutscene. Use this
page when a `camera`, `bgm` or `image` score is low on a state that was not standing still.

In these states the engine's rule is usually right and the state was caught part-way through
something. The sections give the rule, how the seed or the image child reproduces the point of the
capture, and the states concerned. The *seed* is the loading of the save and the settle after it;
a *seat* is a captured value written over the engine's.

| Symptom | Section |
|---|---|
| Camera part-way along a glide; fog sheets too bright; HP readout over a running record | [Timing of glides and arrivals](#timing-of-glides-and-arrivals) |
| Focus or eye off on a player that stands still | [Focus after a position poke](#focus-after-a-position-poke) |
| Every channel but the scene label reads like the overworld | [Town arrival states](#town-arrival-states) |
| `bgm` marked `(held)` | [A held track](#a-held-track) |
| Camera or actors early against a cutscene | [Ending vignettes](#ending-vignettes), [Dance-hall state](#dance-hall-state) |
| A gated capture met too early | [End latch](#captures-waiting-on-an-end-latch), [walking placement](#captures-waiting-on-a-walking-placement) |
| A strike's camera on another endpoint | [Attack-face captures](#attack-face-captures) |

<a id="one-glide-frame-ahead-or-a-few-frames-into-an-arrival"></a>

## Timing of glides and arrivals

The three states below differ from retail only in timing that the seed does not replay.

### Camera mover in mid-glide

`kor5_post_436_organic` has its camera part-way through a glide. The state's mover
(`FUN_801DC0BC` on the actor lists) is `69` frames into an `80`-frame linear glide whose pair
block runs pitch `-100 -> 700`, yaw `-780 -> 0`, eye Z `2740 -> 8320`, `H` `448 -> 400`. Retail
reads `590 / -108 / 407` and eye Z `7552`, which are the pairs at `69 / 80`. The frame skips that
put retail's counter on `69` do not replay, so both sides stand the glide on retail's progress
([glide start pose](divergence-field.md#a-glides-start-pose-is-history)).

### Fog brightness ramp

`retona_field_card_boot` was caught a few frames into the card load's arrival. The op `4C 12` word
`0x8007BCB8..BA` reads `27`, part-way up its ramp, and the fog pool holds 27 particles whose ages
are all under half of the `0x400` brightness ramp. A particle's colour is
`grey * tint * brightness >> 15`, so retail's sheets are nearly black. The port, past its settle,
drew them at full strength over the cave's holes. The scene geometry is at full brightness in the
same frame, so the word does not multiply the whole field frame.

The image child seats the tint that the frame on screen lit its sheets with (`retail_fog_tint`,
`LEGAIA_SEAT_FOG_TINT`). Each byte ramps through its own slot of the ramp pool `0x801C66A0`, so a
byte still ramping is taken back the two frame steps between the newest frame and the screen:
`27 -> 38` on `retona`, and `105 -> 106` on `concnow_field_door_hop`, which ramps `0x80 -> 90`.

### HP readout over a running record

`keikoku_chest_open` shows the party HP readout over a chest whose record is already running. The
chest actor (`P1`, `+0x50 = 19`) is engaged (`+0x10 & 0x100`), stepping (`+0x9C = 0`) and
waiting on its lid's end latch, `2D 08` at `+0x2F`. The player object (`*0x8007C364`)
holds
`+0x10 = 0x090A0880`, with the engaged bit set (`keikoku_chest_pre` has `0x09020880`, clear).
The countdown `_DAT_801F348C` still reads `0`, where a rearm under Field HP Display Immediate
stores `0x28` (`0x801D0E24..0x801D0E2C`).

The cause is the order of the actor lists and not a display lag. `FUN_801D0D38` runs inside the
player's tick `FUN_801D1344` (`0x801D1660`). The player node sits on `_DAT_8007C34C`, the first
list that `FUN_80016444` walks (`0x800165A4`), ahead of `_DAT_8007C354`, whose `FUN_8003BC08`
steps the runner that raises the bit (`0x8003BD34`). On the frame where a record first engages the
player, the routine still sees the bit clear and draws.

Both hosts ask the rearm term one frame late (`FieldPartyHud::rearm_term`). The suppress kernel
does not hide the readout on a conversation or interaction record by itself; retail hides it only
through that rearm. The capture is script-gated, so the image child cannot align the countdown to
a tick (its `capture_tick` is only the gate's deadline). A gated capture whose retail countdown
reads `0` therefore pins the engine's at `0`.

<a id="a-poked-player-keeps-the-arrival-focus"></a>

## Focus after a position poke

### When retail writes the camera focus

Retail writes the focus `0x80089118` / `0x80089120` in two places: the snap, and the follow ease
`FUN_801DB510`, on a frame where the ease runs and the player moved. Two tests skip the ease:

- The ease's stationary test (`0x801DB578..0x801DB5A4`) compares the player's position with its
  previous-position pair `+0x1C` / `+0x20` and branches past the leg that writes the focus,
  `0x801DB820`.
- The player tick `FUN_801D1344` does not call the ease while the player is movement-locked
  (`+0x10 & 0x80000`, the branch at `0x801D17DC`; only the shake `FUN_801D9D30` runs), unless
  scratchpad `0x1F800394 & 0x10000` lets it through.

If the player's position changes without such a frame, the focus stays behind:

| State | What moved the player | Focus |
|---|---|---|
| `retock_innkeeper_talk_open`, `retock_inn_stay_prompt` | captured by warping into the inn at `(15168, 1280)` and then poking the player to `(14816, 1728)` (`LEGAIA_POKE_POS`), with position and previous pair equal | the arrival tile (`-15168`, `-1280` stored) |
| `kor5_post_43a_checkpoint` | poked onto `(32, 41)` | Z `11840` (tile `92`, near the room's south end, where the route started) |
| `baka_fighter_entry_pretransition` | the sit script carries the movement-locked player from X `2854` onto the chair at `2752` | X `2854` |
| `shop_*_retock_retail` | poked beside the merchant, under a menu | where the door left it |

### Seating the focus

The engine follows the same rule (`ZoneFollow`'s gate in `Camera::zone_follow_tick`), but the seat
is an arrival, and its snap writes the focus. The corpus therefore reads retail's focus pair
whenever it is not `-player` (`RetailObs::seat_focus`) and seats it with the position. The
headless seed arms it on the zone camera (`ZoneFollow::seat_focus_after_snap`) and the image child
takes it as `LEGAIA_SEAT_FOCUS`. In both, the snap applies it after its clamp, and the ease leaves
it until the player moves. The focus is history that the seat cannot replay, like the camera
parameter block; the channel still scores the pose that the engine composes around it.

### Eye and angles

The same two tests leave the rest of the pose part-way through its ease. The stationary test
covers the whole compose-and-ease, so a player that stops walking leaves the eye, pitch, yaw and
`H` wherever the last moving frame put them. The image child applies retail's eye and its three
angles after its snap as well (`RetailObs::seat_eye`, `LEGAIA_SEAT_EYE`,
`ZoneFollow::seat_eye_after_snap`; `RetailObs::seat_angles`, `LEGAIA_SEAT_ANGLES`,
`ZoneFollow::seat_angles_after_snap`), and the engine's ease carries on from them on the next
frame in which the player moves.

| State | Live pose | Composed pose |
|---|---|---|
| `town01_npc16_dialogue_first_page`, poked to `(3456, 3072)` and stepped 154 units down to Z `2918` before the talk locked the player | eye `(-87, 1117, 11202)` | eye `(-87, 1444, 11224)` at the same seat, pitch, yaw and `H` |
| `keikoku_chest_pre` and `_open`, at the chest | eye Y `673` | eye Y `732` |
| `rimelm_wall_press_left`, a mode-1 yaw sweep walked left into a wall | yaw `220` | yaw `233`, as the staging descriptor reads |

A PCSX-Redux run from `town01_npc16_dialogue_first_page` confirms the engine's target. While the
talk is open the globals do not move. Once it closes, a three-frame step eases eye Y
`1117 -> 1158 -> 1194 -> 1226`, each step about an eighth of a gap that closes near `1450`. With
the angles seated, `rimelm_wall_press_left`'s frame scores `1.000`. The `camera` channel's yaw
tolerance absorbs a 13-unit miss, so it had read `1.000` against a frame that did not match.

The headless `camera` channel keeps the snap's eye and scores it against the staging descriptor.

<a id="the-staging-descriptor"></a>

### Staging descriptor

The staging descriptor `0x801F3580` holds the pose that the ease is heading for. It shows which
side a remaining `camera` difference is on: the engine's seat composes the descriptor, and
retail's live pose stands off it.

| State | Descriptor (= engine) | Retail live |
|---|---|---|
| `kor_field_route_walk` | yaw `1605`, eye Y `768` | yaw `1702`, eye Y `681` |
| `kor3_field_route_walk` | yaw `621`, eye Y `1152` | yaw `511`, eye Y `1292` |
| `kor4_field_route_walk` | yaw `816`, eye Y `1152` | yaw `731`, eye Y `1163` |
| `tower_field_walk` | eye `(-135, 714, 17303)` | eye `(-135, 609, 17284)` |
| `deene_field_card_walk` | eye `(-76, -1894, 9770)` | eye `(-76, -1837, 9769)` |
| `retockin_field_route_walk` | eye `(-124, 2040, 15897)` | eye `(-124, 1999, 15895)` |
| `drake_castle_to_worldmap` | eye Z `16784` | eye Z `16687` |

`doman_arrival_from_korb2` (walked by tile pokes) has pitch `444` and eye `(-86, 495, 11061)` on
the descriptor against the live `474` / `(-86, 408, 11042)`. The engine composes the pitch, with
its eye `28` / `8` off the descriptor, where the live pose is `87` / `19` off it. In this state
and in `drake_castle_to_worldmap` both players hold their previous-position pair equal to the
position.

The `camera` channel therefore takes the nearer of retail's two poses
(`RetailObs::camera_staging`): the live globals, which a script's shot writes and the engine
reproduces, or the staging descriptor, which the follow camera computes. If the engine's
pose matches neither, the score shows the difference, and the detail says which pose was
used. The image child is set to the live pose, taken back two ease steps for a player who
moved on its last pass ([the seeding
model](seeding.md), `walk_rewind`).

## Frames of a walking player

The screen is two passes behind the RAM, so on a walking state the image child has to rebuild the
pose of two passes earlier. `kor_field_route_walk`, a stair walk, is the state on which the rewind
was worked out.

### Reading the other buffer

A PCSX-Redux state has both framebuffers. The one that is not on display is the pass between the
RAM and the frame on screen. Dump both with `pcsxr-state vram` and crop each at its own display
origin.

`kor_field_route_walk` displays the buffer at VRAM `y 240`. The one at `y 0`, scored the same way,
scores `.998` against the engine seated on the rewind's first step alone (yaw `1735`, eye
`(0, 652, 4768)`, the player on the previous-pass pair `(1656, 3730)`), and the displayed buffer
scores `.817` against it. So one step of the rewind is exact, and what the displayed frame misses
on a two-step seat (`.912`) is in the second step. One ease step past the first (`1769`, `622`)
does not reach the fit that the open thread names ([open
threads](../../reference/open-rev-eng-threads.md)).

<a id="the-walk-rewind-and-the-ordering-tables"></a>

### Ordering tables

The ordering tables do not reach the displayed frame. Of the two double-buffer records at
`0x8007BF30`, record `1` holds a full table (`771` packets) whose raster (`ot-raster.py`) is the
buffer at `y 4`, the pass between. Record `0`, which drew the displayed buffer, is already cleared
for the next pass (`16` packets).

Tile by tile, the displayed buffer stands `(8..12, -4..-10)` px from the `y 4` one, and the
vertical part grows toward the near floor at the lower left. That is parallax, so the camera moved
between the two passes as well as turned. Both later passes have eye Z `4768` and `H`
`256`, the
block's own constants (mode `4`, `B60A` `0`), so no follow-ease step on either side of the staging
pose reaches the fit's farther eye.

| Second step of the rewind | `image` |
|---|---|
| The previous pass's target recomposed on its footing | `.912` |
| Recomposed on the newest pass's floor | `.927` |
| Both steps against the staging pose | `.928` |

The walk continued from the state (`walk_film.csv`, pad held) shows the footing trailing the
floor: the staging eye Y sits on the floor's tier (`768`, `1024`, `1152`) from the first pass on
it, while the footing follows `24` a pass behind. Recomposing on the newest floor is not a general
answer, because it puts `kor3_field_route_walk` at `.916` against `.991`. Its footing descends
`32` a pass (`-192` to `-160`), and its frame matches the older target's eye Y `1280`,
which is computed from the footing.

The player's heading is two passes old on that frame too. The pad controller stores the heading
with the step it takes (`0x801D04C4..0x801D0548`), so the RAM's `0` is the newest pass's.
`kor3_field_route_walk`'s frame shows the diagonal `512` of the route walker's earlier press: of
the eight compass headings only that one fits (`.9995` over the follow-ease seat `435` / `1363`,
`.9945` on the RAM's). The node keeps one previous position and no previous heading, so no seat
read from the RAM reaches the frame. The [displayed frame's
sidecar](seeding.md#the-displayed-frames-sidecar) records the stored heading on each pass, and
`kor3_field_route_walk_displayed` puts the player on the displayed pass's.

From such a state on, the engine's ease is retail's. A 110-vsync film of `kor3_field_route_walk`
under a held Left ([walk film](../walk-film.md#what-it-has-settled)) starts on the state's live
words, yaw `511` and eye Y `1292` under targets `621` and `1152`, and holds retail's yaw, eye,
focus and player on every vsync through the stair rail's three turns.

<a id="the-walk-film-before-the-save"></a>

### Film of the passes before the save

The route that made the state is deterministic under PCSX-Redux: `korb2_field_card_boot` walked by
`autorun_walk_route.lua` (korb2's door-`0` tile, then kor toward the elevator, the random
fights played by the harvester) reaches the scene checkpoint on the same vsync `8557` with
the same RAM.
`LEGAIA_FILM_SCENE=kor` films every pass before it. The displayed frame has exactly the
pose that the RAM had two passes back: with that pass's row (player `(1680, -32, 3730)`
heading `1024`, yaw `1770`, eye `(0, 611, 4768)`) the image child scores `1.000`.

| Pass | Player `(X, footing, Z)` | Yaw / eye Y | Staging yaw / eye Y |
|---|---|---|---|
| displayed | `(1680, -32, 3730)` | `1770` / `611` | `1670` / `640` |
| between | `(1656, -56, 3730)` | `1736` / `651` | `1641` / `768` |
| RAM | `(1638, -64, 3748)` | `1702` / `681` | `1605` / `768` |

The film gives the two rules that the rewind follows.

#### Floor of the target

The previous pass's target is composed on the composer's floor and not on the footing.
`FUN_801DAB90` samples `FUN_80019278` through the MAN-header ladder
(`World::sample_field_floor_height_static`), and under the player of the pass between that floor
is already on the `768` tier while the footing still reads `-56`. The rewind takes that floor from
the engine's seat (`EngineObs::walk_floors`, `RetailObs::reseat_walk_rewind_on_floors`). It scores
`.923` on the state against `.913` without, and moves no other walking state.

#### The older step

The player stepped `(-18, +18)` on the RAM's pass after `(-24, 0)`. A constant step would stand
the displayed player at `(1674, 3712)`, `18` units off, and no copy of `(1680, 3730)` exists in
main RAM. The step can be computed, because the pad held one way throughout:

1. The player's tick remaps the held word in place (`jal 0x800467E8` on `&_DAT_8007B850` at
   `0x801D03E4`), runs it through the wall-slide resolver `FUN_80046494` at the player's own
   position (`0x801D03EC`), and steps and turns along the mask that it returns
   (`andi s3, s0, 0xF000` at `0x801D04B4`).
2. The state's held word reads `0x8000` (Left). The stair rail widened it to Left + Up on the
   RAM's pass only, a diagonal of the cardinal `24` less its quarter.
3. The older step is the one that the resolver answers at its own start
   (`WalkHistory::older_step`, over the engine's collision through `EngineObs::walk_older_step`).
   It is tried on the newest step's mask first and then on the held mask unwidened, at the
   controller's cardinal step, and only where the resolver reproduces the newest step at the
   previous pass's player.

On `kor_field_route_walk` it answers `(-24, 0)`, the seat stands on the film's `(1680, 3730)`, and
`image` scores `.997` (`.922`). No other walking capture in the corpus moves.

### Holding a seat through the settle window

The seat's snap is not the last one of the settle window. The entry script runs its first pass on
the ticks after the seat ([the region selector band and the entry
order](divergence-field.md#the-region-selector-band-and-the-entry-order)). In `town01` and
`town0c` the region selector's arm ends on `4C 39` (query, footing conform, snap and focus clamp),
two ticks after the seat composed the same pose on the same spot, which put the composed eye back
over the seated one. Retail ran that pass when the player arrived, before the walk that left the
eye where the state holds it.

The zone camera therefore keeps what a seat wrote, with the pose that its snap composed
(`SeatHold`), while the player stands on the seat, and writes it again on any later snap of the
same pose there. `town01_npc16_dialogue_first_page`, `v0_1_pre_battle_tetsu` and the two Mei house
doors read `1.000`. The card-boot states that snap again change by a few thousandths each.

The hold is keyed on the player's footing as well as the spot, and a seat puts the player before
the footing settles. When the footing settles under a player that has not moved, the hold moves to
the settled height and the pose composed there (in `ZoneFollow`'s snap epilogue). Example:
`deene_field_card_walk` is seated at `Y = -160` and stands on `512` a tick later. Its seat snap
composed at the first height (pitch `340`), and the region selector's `4C 39` snapped again at the
second (pitch `424`, eye `(-76, -1894, 9770)`, the state's own staging descriptor). A hold keyed
on `-160` would no longer match, and the frame would be drawn three pixels high, under the
composed eye and not retail's live `-1837`.

<a id="arrival-states-are-captured-before-the-town-runs"></a>

## Town arrival states

A state captured between the overworld and a town can carry the town's scene label and field mode
while everything else is still the overworld's. The loaded-scene define `0x80084540` tells the two
apart. The corpus scores such a state as the overworld ([the
corpus](../retail-compare.md#the-corpus)), where the music word, the fog gate and the camera
agree. Scored under the label, every one of those channels would compare the overworld against the
town.

`s2_rimelm_town01`, `doman_arrival_from_korb2` and `son_arrival_from_doman` are such states:

- `0x80084540` still reads `map01` (`85`) or `map03` (`391`).
- GTE `H = 368`, the value of every `world_map`-class state and of no other `field`-class state;
  BGM word `2000`; the fog gate raised; an overworld footing.
- `son`'s scripts write no fog gate at all, and `FUN_8003AEB0` clears the gate on every scene load
  that is not a warp return (`sw zero,-0x47ac(v0)` at `0x8003B690`, behind the
  `_DAT_8007B8B8 != 2` test at `0x8003B510`). A `son` whose loader had run could not hold it
  raised.

`s2_rimelm_town01` also holds none of `0x526..0x531`, the band that `map01`'s per-frame body
writes (each pass clears `0x527..0x52E` and sets `0x528` while the player stands in the map). Its
install slice clears the band (`+0x36..+0x44`), and the opening's walk record takes the player
before the body runs once (the system context is parked on `+0x13F`), so the band stays down for
the whole walk to the door. The seed starts that record at the install pass for the same reason
([records that take the player at the install
pass](mid-script.md#a-record-that-took-the-player-at-the-install-pass)).

## A held track

The `bgm` word says which track a script selected, and not whether it sounds. Retail's field slot
`0x8007052C` is attached and audible only while two words are set: the playing word `0x8007B708`
(set by the replay primitive `FUN_80026478`; cleared by the stop, pause and timed-release arms)
and the slot's `SsSeqSetVol` word `+0x6` (`FUN_8002657C`, zeroed by the same arms). For the
engine, the last control op of its music director after its last start decides this.

The `bgm` detail marks either side `(held)`. The score stays on the word, because every state that
is held on one side and sounding on the other differs in script progress that the seed cannot
resume:

| Cause | States |
|---|---|
| A timeline pause | `rim_elm_zoom_intro`, `rikuroa_pre_caruban` |
| A minigame's own stop | `minigame_dance_pcsx` |
| A swap in progress | `chapter2_garmel_pre_songi`, `chapter2_garmel_pre_zeto` |

### Swaps in progress

A swap in progress is the most common case of a misleading word. Op `0x35` sub-op `9` stores the
new id at once, but the old track keeps the slot until the script's sub-op `0xA` commit
([audio](../../subsystems/audio/bgm-swap.md#the-track-swap-handshake-fun_800243f0--op-0x35-sub-op-0xa)).
The two `garmel` states have `_DAT_8007B750 = 0x9` (start pending, load settled). The word names
`2033` / `2052` while the loaded barrier `0x8007BA9C` still names `2043` and the slot is silent.

The same limit covers a flag that the running script wrote after the entry read it. `koin1`'s
slot-machine record (`P1[56]`) raises `0x4B8` before its warp, and the entry parks the track
(`0x1000`) when that flag is up. A fresh entry over `minigame_slot_machine_pcsx`'s flags therefore
parks where retail's earlier entry started `2018`.

<a id="ending-vignettes-are-mid-script"></a>

## Ending vignettes

### Camera

`ending_vignette_rimelm_walkaway` is `map01` inside the credits. The seed enters `map01` and seats
the player, and the credits script starts from its beginning, so the engine's camera is early:
after the settle it reads pitch / yaw / eye depth `370 / 0 / 6400` against retail's
`416 / 75 / 10389`. One tick in, the script moves Vahn to the start of the path and snaps the eye
depth to `6400` (op `0x45`, slot 5 alone). About sixty ticks later a glide beat pulls the camera
back and round (slots 0, 1, 3..8). Traced per tick, the engine's globals reach `416 / 77 / 10477`
near tick 190 of that walk, within two angle units and a hundred depth units of the retail state.

### Retail's script position

Retail is waiting at the record's `B8 F8 82 08` rotate at `+0x97` with the player still
walking the
compass leg `C1 F8 03 C4` at `+0x93` (the player's `+0x94`), and the camera mover is 123 of 780
frames into its glide. This is how the compass-walk arm works: it seats the leg on the player and
returns past the op, and the `B8 F8` waits in the dispatcher prologue until the leg lands. In the
same way the `45 0B` glide after `+0x6E` starts with the `+0x6E` leg and not after it.

The engine plays the walk the same way. Its legs have to step on the game-frame grid
([cutscene](../../subsystems/cutscene/record-pacing.md)), which stands the gated state `8` units
from retail's player. Stepping one unit a vsync and freeing the next op on the vsync after a
landing put Vahn about a dozen vsyncs ahead of the glide over the record's five walks and turns.

### Centre of the overworld's scale

Retail's 6x overworld scale is carried by the rotation matrix and scales the world about the
camera focus. The credits walk holds the focus `(12091, 3449)` about a hundred units off the
player `(12194, 3550)`. Scaled about the player, the whole frame slides about 25 px sideways at
that depth while every camera word is right
([world-map](../../subsystems/world-map/walk-camera.md#walk-view-camera-retail-model-ram-pinned)).

### Rim Elm's landmark

The record also changes Rim Elm's landmark: `CC 08 50 20 00` puts record 8 on model `32`, the
village in the frame's foreground. The engine had run the op without drawing it, for two reasons: the swap was stored in a table
that the renderers did not read, and the landmark's context was on its key tile two tiles
north of the object, so the record's own `A3 08 60 17` was treated as a move. The frame showed the `.MAP`
slot's mesh instead
([world-map](../../subsystems/world-map/terrain-load.md#placed-actors-and-the-mesh-resolver)).

### The `credits_*_pcsx` rows

These rows are the same vignettes captured on PCSX-Redux, played on from the ending's Rim Elm. The
south gate band (`town0e` `P2[6]`) carries the hero out only after the player has paged the talk
of the Village Elder to its end. He stands in the gate opening (`P1[24]`, seated there by its
spawn prologue's `4C 51 97 AF`), and a walk onto the band before that stops at `(24, 47)` against
him.

<a id="the-dance-hall-state-is-inside-the-contest-entry-cutscene"></a>

## Dance-hall state

`minigame_dance_pcsx` is `koin3` with the qualifier request (story flag `0x134`) set,
captured
on the frame where the hall starts loading the dance. It is inside a cutscene, partition-2 record
6, and part-way into the load fade.

### Actor positions

The scene's actors stand where record 6 moves them. A run of cross-context `4C 51` ops (from MAN
offset `0x3ACF`) moves the player to tile `(46, 101)`, Gala to `(49, 101)`, the Disco King to
`(6144, 12672)` and Mary to `(5760, 13120)`, and these are the retail actors' positions. Four of
the floor dancers that the headers place are gone from the state's actor list.

A fresh scene entry draws the placement headers instead: the Disco King front and centre at
`(6144, 13248)`, and the four dancers present. The phase gate resumes record 6 and replays the
staging, which puts the camera on retail's shot and the player on retail's `(5952, 12992)`. An
engine that stepped the placements that the record pokes left the player at `(6208, 13120)`; no
poke engages a placement, so none runs.

### Latches of the record

Record 6 sets `0x59C` just before the wait on which the state is parked, and the entry script
reads that flag as the return from the dance floor. A card load over the captured flags would
spawn the judging record `P2[9]` ("Now for the judges' decision.") and hold its box over the
darkened scene, so the seed loads the save without the record's own latches ([mid-script
states](mid-script.md)).

The fade push is drawn under any box, which is the order that retail's ordering table gives a
kind-2/8 push (`FUN_80024EE4` links at bucket `a0`, the MES glyphs at bucket 1;
[cutscene](../../subsystems/cutscene.md)), and is framed at the displayed wait.

### Video wall

The back wall's three poster panels are a video wall. `koin3`'s motion streams on `P0[5..=8]`
cycle each panel's mesh with op `0x0E`
([motion-vm](../../subsystems/motion-vm.md#op-0x0e---the-model-swap)), and the state has the
centre panel on a model whose nine cells tile one large image of Mary. The engine runs those
streams, and the image child seeds each record's captured model (`retail_object_models`,
`LEGAIA_SEAT_OBJECT_MODELS`) on the frame it captures.

The seeded model is the displayed frame's and not the RAM's. The age of a swap follows from the
`0x05` wait after it:

- A swap runs without a yield, and the wait adds the frame step to its cursor `+0x8B` on the
  swap's own tick. A cursor that is used up, taken back over the recent steps, in two ticks or
  fewer belongs to a swap newer than the frame on screen, which still shows the model before it.
- A wait that runs out clears the cursor, steps over itself and yields ahead of the next swap
  (`0x800388AC..0x800388C0`). A cursor of `0` past a `0x05` therefore dates the swap by the whole
  wait.

Two of the panels swap every six vsyncs, two passes at step `3`, and are caught there on both
Disco King states: `koin3_disco_king_talk_open` and `koin3_disco_king_points_box` read `1.000`
with the walls' strobe. The hall's beams are placed objects on clip `2`, all on one cursor, and
stand on retail's frame. The dance floor's palette cells follow the strobe described in
the photosensitivity section ([field ambient
effects](../../subsystems/field-ambient-fx.md#photosensitivity-guard)) and change every
game tick.

### Load fade

The floor is drawn on both sides: every floor packet of the state's display list has an engine
triangle in the same family, place and colour. Record 6's colour tween pushes a full-screen
`POLY_F4` under ABR `2` (`B - F`), linked after every scene packet, and that darkens it.

The frame on screen is two game frames older than the RAM, measured off the tween. The walk-in
actor (`_DAT_8007B62C`) reads clock `+0xC8 = 21` of a `27`-vsync ramp on a step-`3` frame:

| Frame | Clock | Push |
|---|---|---|
| Built on the tick that the RAM holds | `18` | grey `170` |
| VRAM's draw buffer, the state's own display list | `15` | grey `141`, which takes the floor to black |
| Displayed buffer, floor still green | `12` | about `117..125` |

The engine needs two things to match it:

- **Frame step.** The hall has a minimum frame step of `2`, and retail runs it at `3`. With the engine's own
step the record's wait never has the displayed sum `15`, so the gate was met one vsync
late, on `16`. The seed gives the engine the capture's measured step ([the seeding
  model](seeding.md)), and the gate is met on `15` (`21` on the RAM's side).
- **First tick of the tween.** The tween is ticked in the frame in which its op ran; the state
  has its clock and the wait's sum on the same `21`. The engine's actor pass runs ahead of its
  script pass and first ticked it a frame later, which drew every scripted fade one frame light.

With both, the dancers' colours are within a few levels of retail's (`(26, 20, 7)` against
`(23, 18, 7)` over the centre pair). The late gate read them darker and the late tween eight
levels brighter.

### Remaining difference

The remaining difference is not in the fade. Under the same push the engine's floor is
black and retail's is still green, so the engine's cells are darker before the
subtraction. This is the phase of the strobe. Retail's own two
buffers, one game frame apart, agree on only `0.80` of the blocks, because of the floor's
palette strobe and the laser beams (the CLUT-cell cycler on `(32, 507)`), which are on in
the displayed frame and off in the drawn one. The beams' cycler is walked back to the displayed frame ([the seeding model](seeding.md),
`cycler_displayed_adds_flagged`). The floor's rows follow the leader, whose strobe the seed walks
only as far as the RAM's pass allows, so the rest is a limit of the capture.

<a id="a-capture-parked-on-an-end-latch-gates-on-the-clip-cursor"></a>

## Captures waiting on an end latch

A script that waits for a clip to end spins on `AD <target> 08`, and the PC of a capture parked
there does not say how far the clip has run. A gate on the PC alone is met on the first tick that
the engine's record stands on the `AD`, where the clip has only begun. The gate therefore also
has the clip:

| Wait | Gate | Met when |
|---|---|---|
| `AD F8 08`, the player's clip | the player's clip cursor `+0x68` (`ScriptGate::latch`) | the engine's player clip (`World::player_script_clip_cursor`) has run as far |
| `AD <t> 08`, a placement or an object | the target, its clip `+0x5C` and its cursor `+0x68` (`ScriptGate::clip_latch`) | the engine's clip on that target (`World::npc_clip_for_target`) is the same and has run as far |

The cursor is the RAM's, and a latch has no wait from which to take the display lag. The image
child therefore takes its frame the lag's ticks earlier (the battle drives' retake,
`LEGAIA_CAPTURE_DISPLAY_LAG`, counted from the tick on which the engine started replaying the
record). For another actor's latch the clip seat stands the cursor back on the displayed frame
once the gate holds, so the gate keeps the latch from the tick on which it is first reached while
the target stays on that clip. This also dates a bind that the record made inside the display lag
([the other framebuffer](divergence.md#the-other-framebuffer)).

| State | What it waits for | `image` |
|---|---|---|
| `minigame_baka_pcsx` | `koin1`, the talk to the Baka Fighter cabinet (flat `64`), parked on `AD F8 08` at `+0x41`: the sit-down clip poked just before (`B8 F8 84 17`, `B3 F8 0A`, `AC F8 08`) | `0.965` (from `0.961`) |
| `minigame_slot_machine_pcsx` | the player's clip | `0.993` (from `0.990`) |
| `urudre2_dark_floor` | another actor's clip | `.999` (from `.974`) |

In `minigame_baka_pcsx` the player holds clip `4`, fifteen frames at three cursor units a vsync,
on cursor `219` of `239`, seven vsyncs short of the latch. The frame on screen shows him seated
with his back to the camera; gated on the PC, the engine's frame showed him swinging a leg over
the stool. The remaining blocks are the floor emblem's palette cycle.

<a id="a-capture-held-behind-a-walking-placement-gates-on-the-leg"></a>

## Captures waiting on a walking placement

A compass walk on a placement (`B7` / `C1 <id> b0 b1`) does not park its record. The arm seats the
op on the target's `+0x94`, raises its `0x400` and returns past the op. The dispatcher prologue
(`0x801DE90C..0x801DE944`) then returns the record's next cross-context op on that actor at its
own PC until the walk kernel lands the leg. A capture parked on that op says nothing about the leg
through its PC; the target's spent units `+0x54` do.

A gate on a cross-context op whose target node has the halt bit with a compass walk seated
therefore has the target byte and that cursor (`ScriptGate::walk`, the `:w<id>.<units>` tail
of `LEGAIA_SCRIPT_GATE`). It is met once the engine's leg on the same placement
(`World::npc_compass_walk_accum`) has spent as many units, or has landed. A leg uses one
unit a vsync, so the image child's gate subtracts the display lag's vsyncs.

Example: `rim_elm_queen_bee_battle` is waiting at `town0c` `P1[21]`'s `C1 3B 02 41` with
flat 59
eight units into the `C1 3B 02 46` leg before it (`64` world units west of the leg's start). A
gate on the PC alone was met on the leg's first tick, with Nene still on her start tile.

### Turns hold the actor too

A turn (`B8 <id> <dir> <budget>`) raises the same `0x400` on its actor for the length of the turn,
so the op after it on that actor waits as well. The engine's timeline did this for a turn armed on
an earlier tick but not for one armed in the same slice. `edteien` `P2[1]`
(`ending_vignette_fullscreen`) runs `B8 0A 82 0C` then `C1 0A 02 CB`: the engine started flat 10's
walk with the turn, twelve vsyncs ahead of retail's, and in the state it was `28` units
further along. With the wait, every placement of that state is at retail's position.

<a id="an-attack-face-capture-frames-the-shot-the-state-before-it-armed"></a>

## Attack-face captures

The three `super_queue_replace_*` states are one base capture with an action queue injected into
RAM, so they carry the same camera words: `ctx[7]` is `0x14`, `ctx[+0xD] = 3`,
`DAT_8007BD71 = 0xFF`, eye `(0, 972, 2867)` at pitch `0x80`, yaw `3205`.

The seed state `0x0C` stores the `0x800` rung over the yaw counter (`0x801E2CF8`), arms case 6
(`jal 0x801D5854` with `a1 = 6` at `0x801E2D50`), and then stores state `0x14` (`0x801E2F18`) and
the `0x200` rung (`0x801E2F20`). The capture reads `0x14` with the counter still on `0x200`, so
`0x14`'s body has not run. The camera is the walker's pass after the seed state's arm, closing on
that arm's endpoint, yaw `4062` = `0x800 + 0x800 - actor[+0x46]` (the capture's tween table
`ctx[+0x118C]`).

Three rules put the engine on the same pass:

- **The seed state's own shot.** On the per-vsync state machine, the pass of state `0x0C` and the
  store of `0x14` fall on one tick. Framing the live state skipped the shot, and the engine glided
  toward `0x14`'s `0x200`-rung endpoint (`2561`). The camera frames that pass as the seed state's
  on both cadences (`World::battle_camera_state`).
- **The acting seat's heading.** The case-6 arm subtracts the attacker's `+0x46`, which `0x14`
  recomputes from the target bearing (`0x801E3078..0x801E3088`). Before that store the heading is
  the one that Vahn's last turn left (`34`), which the replayed prompt does not restore, so the
  seeding puts the seat on it (`RetailBattle::seeded_facing`). A Spirit turn (category `4`)
  writes no heading at all, so the acting seat's is kept through its band and its Done tail too
  (`nivora_duel_pre_megaton_press`: Gala at `3980`, which the Done band's case 6 subtracts from
  the yaw counter).
- **The turn order.** The capture is round `0` (`ctx[+0x28A] = 0`) with both initiative keys
  `+0x16C` spent, so Gobu Gobu had already acted. A replayed swing walks Gobu Gobu about `250`
  units on and pushes Vahn `164` back. The spent key is seeded ([combatants with a finished
  turn](battle-walks.md#combatants-that-had-already-acted)), so the monster sits the round out and
  both stand on retail's ground.

With all three the endpoints agree (`4063` against `4062`), the glide origin is aligned ([ease-out
cameras](battle-camera-ease.md)), and the `camera` channel reads `1.0`. The remaining
difference in the frame is the pose of the injected swing and the stage.
