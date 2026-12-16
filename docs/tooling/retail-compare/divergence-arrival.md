# Divergence shapes: arrivals, tracks and cutscene captures

Part of the [retail comparison corpus](../retail-compare.md): field divergences from glide timing, arrival focus, held tracks and mid-cutscene captures.

<a id="one-glide-frame-ahead-or-a-few-frames-into-an-arrival"></a>

## Timing of glides and arrivals

These field states miss retail for timing the seed does not replay, not for
a compose the port gets wrong:

- `kor5_post_436_organic` holds its camera mid-glide: the state's mover
  (`FUN_801DC0BC` on the actor lists) is `69` frames into an `80`-frame
  linear glide whose pair block runs pitch `-100 -> 700`, yaw `-780 -> 0`,
  eye Z `2740 -> 8320`, `H` `448 -> 400`. Retail reads `590 / -108 / 407`,
  eye Z `7552` - exactly the pairs at `69 / 80`. The frame-skip history that
  put retail's counter on `69` does not replay, so both sides stand the glide
  on retail's progress ([a glide's start pose is history](divergence-field.md#a-glides-start-pose-is-history)).
- `retona_field_card_boot` was caught a few frames into the card load's
  arrival: the op `4C 12` word `0x8007BCB8..BA` reads `27` (mid-ramp), and
  the fog pool holds 27 particles whose ages are all under half of the
  `0x400` brightness ramp. The particles' colour is
  `grey * tint * brightness >> 15`, so retail's sheets are nearly black; the
  port, past its settle, drew them at full strength over the cave's holes.
  The same frame shows the scene geometry at full brightness while the word
  reads `27`, so the word is not a multiply on the whole field frame there.
  The image child seats the tint the frame on screen lit its sheets with
  (`retail_fog_tint`, `LEGAIA_SEAT_FOG_TINT`): each byte ramps through its
  own slot of the ramp pool `0x801C66A0`, so a byte still ramping is taken
  back the two frame steps between the newest frame and the screen
  (`retona` `27 -> 38`; `concnow_field_door_hop`, ramping
  `0x80 -> 90`, `105 -> 106`).
- `keikoku_chest_open` shows the party HP readout over a chest whose record
  is already running: the chest actor (`P1`, `+0x50 = 19`) is engaged
  (`+0x10 & 0x100`), stepping (`+0x9C = 0`) and parked on its lid's end-latch
  wait `2D 08` at `+0x2F`. The player object (`*0x8007C364`) holds `+0x10 =
  0x090A0880`, the engaged bit set (`keikoku_chest_pre` holds
  `0x09020880`, clear), while the countdown `_DAT_801F348C` still reads `0`,
  where a rearm under Field HP Display Immediate stores `0x28`
  (`0x801D0E24..0x801D0E2C`). The order of the actor lists explains it, not a
  display lag: `FUN_801D0D38` runs inside the player's tick `FUN_801D1344`
  (`0x801D1660`), and the player node sits on `_DAT_8007C34C`, the first list
  `FUN_80016444` walks (`0x800165A4`), ahead of `_DAT_8007C354`, whose
  `FUN_8003BC08` steps the runner that raises the bit (`0x8003BD34`). On the
  frame a record first engages the player the routine still sees the bit
  clear and draws. Both hosts ask the rearm term one frame late
  (`FieldPartyHud::rearm_term`), and the suppress kernel does not hide the
  readout on a conversation or interaction record by itself - retail hides it
  under one only through that rearm. The capture is script-gated, so the
  image child cannot phase-align the countdown to a tick (its `capture_tick`
  is only the gate's deadline); a gated capture whose retail countdown reads
  `0` pins the engine's at `0` instead.

<a id="a-poked-player-keeps-the-arrival-focus"></a>

## Focus after a position poke

Retail writes the camera focus `0x80089118` / `0x80089120` on two legs only:
the snap, and the follow ease `FUN_801DB510` on a frame it runs and the
player moved. The ease's stationary test (`0x801DB578..0x801DB5A4`) compares
the player's position with its previous-position pair `+0x1C` / `+0x20` and
branches past the pin leg `0x801DB820`; and the player tick `FUN_801D1344`
does not call the ease at all while the player is movement-locked
(`+0x10 & 0x80000`, the branch at `0x801D17DC` - only the shake
`FUN_801D9D30` runs), unless scratchpad `0x1F800394 & 0x10000` lets it
through. A player that moves without an eased frame leaves the focus
behind:

- `retock_innkeeper_talk_open` and `retock_inn_stay_prompt` were captured by
  warping into the inn at `(15168, 1280)` and then poking the player to
  `(14816, 1728)` (`LEGAIA_POKE_POS`); the states hold the position and its
  previous pair equal, so the focus stays at the arrival tile (`-15168`,
  `-1280` stored).
- `kor5_post_43a_checkpoint` was poked onto `(32, 41)`; the focus Z reads
  `11840` (tile `92`, near the room's south end the route started from).
- `baka_fighter_entry_pretransition` is the organic shape: the sit script
  carries the movement-locked player from X `2854` onto the chair at `2752`,
  and the focus X stays `2854`.

The engine follows the same rule (`ZoneFollow`'s gate in
`Camera::zone_follow_tick`), but the seat is an arrival and its snap pins the
focus on the seat. So the corpus reads retail's focus pair whenever it is not
`-player` (`RetailObs::seat_focus`) and seats it with the position: the
headless seed arms it on the zone camera (`ZoneFollow::seat_focus_after_snap`)
and the image child takes it as `LEGAIA_SEAT_FOCUS`, and in both the snap
lands it after its clamp. The ease then leaves it until the player moves, so
the `camera` channel and the frame both look where retail's looked. A menu over
a field carries the same history: the Retock `shop_*_retock_retail` captures poke
the player beside the merchant, so their focus stays where the door left it. It is
history the seat cannot replay, exactly as the camera parameter block is -
what the channel still scores is the pose the engine composes around it.

The same gate leaves the rest of the pose half-eased.
`town01_npc16_dialogue_first_page` was poked to `(3456, 3072)` and stepped
154 units down to Z `2918` before the talk locked the player, so its follow ease ran
for only those frames: the state holds eye `(-87, 1117, 11202)` where the
engine's snap composes `(-87, 1444, 11224)` at the same seat, pitch, yaw and
`H`. A PCSX-Redux run from the state confirms the engine's target: with the
talk open the globals never move (the lock), and once it closes a three-frame
step eases eye Y `1117 -> 1158 -> 1194 -> 1226`, each step about an eighth of
a gap that closes near `1450`. The eye is ease history like the focus, not a
compose the engine got wrong.

The ease's stationary test (`0x801DB578..0x801DB5A4`) covers the whole
compose-and-ease, not only the focus pin, so a player that stops walking
leaves the eye wherever the last moving frame put it. `keikoku_chest_pre` and
`_open` stand at the chest with eye Y `673` against the `732` the seat's snap
composes. The image child therefore lands retail's eye translation after its
snap too (`RetailObs::seat_eye`, `LEGAIA_SEAT_EYE`,
`ZoneFollow::seat_eye_after_snap`), and the engine's ease carries on from it
the next frame the player moves. The headless `camera` channel keeps the snap's eye and
scores it against the staging descriptor ([below](#the-staging-descriptor)).

Pitch, yaw and `H` sit on the same descriptor list and the same moved-frame
legs, so they freeze with the eye. `rimelm_wall_press_left` walked a mode-1
yaw sweep left into a wall: its staging descriptor reads yaw `233`, which the
engine composes to the unit, and the live yaw `220`, where the last moving
frame left it. The image child lands retail's three angles after its snap as
well (`RetailObs::seat_angles`, `LEGAIA_SEAT_ANGLES`,
`ZoneFollow::seat_angles_after_snap`); the frame reads `1.000`.
The `camera` channel's yaw tolerance absorbs a 13-unit miss, which is why it
read `1.000` against a frame that did not.

<a id="the-staging-descriptor"></a>

The staging descriptor `0x801F3580` holds the pose the ease is heading for,
and it settles which side a remaining `camera` miss is on. In
`drake_castle_to_worldmap` it reads eye Z `16784` against the live `16687`,
and in `doman_arrival_from_korb2` (walked by tile pokes) pitch `444` and eye
`(-86, 495, 11061)` against the live `474` / `(-86, 408, 11042)`; both players
hold their previous-position pair equal to the position. The engine composes
`drake_castle_to_worldmap`'s descriptor to the unit and `doman_arrival_from_korb2`'s
pitch exactly, with its eye `28` / `8` off the descriptor where the live pose
is `87` / `19` off it, so the bulk of both misses is the frozen ease, not the
compose.

The walking captures settle the same way, all of their residue on the ease
side. The engine's seat composes the descriptor to the unit in every one:

| State | Descriptor (= engine) | Retail live |
|---|---|---|
| `kor_field_route_walk` | yaw `1605`, eye Y `768` | yaw `1702`, eye Y `681` |
| `kor3_field_route_walk` | yaw `621`, eye Y `1152` | yaw `511`, eye Y `1292` |
| `kor4_field_route_walk` | yaw `816`, eye Y `1152` | yaw `731`, eye Y `1163` |
| `tower_field_walk` | eye `(-135, 714, 17303)` | eye `(-135, 609, 17284)` |
| `deene_field_card_walk` | eye `(-76, -1894, 9770)` | eye `(-76, -1837, 9769)` |
| `retockin_field_route_walk` | eye `(-124, 2040, 15897)` | eye `(-124, 1999, 15895)` |

The live pose is history no seat replays, and scoring the seat's compose
against it would read as a camera defect that is not there. So the `camera`
channel takes the nearer of retail's two poses (`RetailObs::camera_staging`):
the live globals, which a script's shot owns and the engine lands on, or the
staging descriptor, which the follow compose answers for. A pose that misses
both still scores its miss, and the detail names the pose it was scored on. The
image child seats the live pose, taken back two ease steps for a player who
moved on its last pass ([the seeding model](seeding.md),
`walk_rewind`).



A PCSX-Redux state holds both framebuffers, and the one not on display is the
pass between the RAM and the frame on screen. `kor_field_route_walk` displays
the buffer at VRAM `y 240`; the one at `y 0`, scored the same way, reads `.998`
against the engine seated on the rewind's first step alone - yaw `1735`,
eye `(0, 652, 4768)`, the player on the previous-pass pair `(1656, 3730)` - where
the displayed buffer reads `.817` against it. So the one-step law holds to the
unit on a stair walk, and what the displayed frame still misses (`.912` on the
two-step seat) sits in the second step: a pose one ease step past the first
(`1769`, `622`) does not reach the fit the open thread names
([open threads](../../reference/open-rev-eng-threads.md)). Dump both buffers with
`pcsxr-state vram` and crop each at its own display origin.

<a id="the-walk-rewind-and-the-ordering-tables"></a>

The ordering tables do not reach the displayed frame either. Of the two
double-buffer records at `0x8007BF30`, record `1` holds a full table (`771`
packets) whose raster (`ot-raster.py`) is the buffer at `y 4`, the pass
between, and record `0` - the one that drew the displayed buffer - is already
cleared for the next pass (`16` packets). What the frames do show is the
shape of the miss. Tile by tile, the displayed buffer stands `(8..12, -4..-10)`
px from the `y 4` one, the vertical part growing toward the near floor at
the lower left: parallax, so the camera moved between the two passes, not
only turned. Both later passes hold eye Z `4768` and `H` `256`, the block's
own constants (mode `4`, `B60A` `0`), so no follow-ease step on either side
of the staging pose reaches the fit's farther eye. The rewind's candidates
score `.912` (the previous pass's target recomposed on its footing), `.927`
(recomposed on the newest pass's floor) and `.928` (both steps against the
staging pose). The walk continued from the state (`walk_film.csv`, pad held)
shows the footing trailing the floor: the staging eye Y sits on the floor's
tier (`768`, `1024`, `1152`) from the first pass on it, while the footing
conforms `24` a pass behind. But recomposing on the newest floor puts `kor3_field_route_walk` at `.916`, against `.991`: its footing descends `32` a
pass (`-192` to `-160`), and its frame stands on the older target's eye Y
`1280`, which the footing gives.

The player's heading is two passes old on that frame too. The pad controller
stores the heading with the step it takes (`0x801D04C4..0x801D0548`), so the
RAM's `0` is the newest pass's, and `kor3_field_route_walk`'s frame shows the
diagonal `512` the route walker's earlier press walked: of the eight compass
headings only that one fits (`.9995` over the follow-ease seat `435` / `1363`,
`.9945` on the RAM's). The node keeps one previous position and no previous
heading, so the seat stands the player on the RAM's
([pixel reasons](../pixel-reasons.md), `walk-displayed-heading-pad-history`).

The engine's own ease is retail's from such a state on. A 110-vsync film of
`kor3_field_route_walk` under a held Left
([walk film](../walk-film.md#what-it-has-settled)) starts on the state's live
words, yaw `511` and eye Y `1292` under targets `621` and `1152`, and holds
retail's yaw, eye, focus and player on every vsync through the stair rail's
three turns. What the state does not hold is the ease's past, not its law.

<a id="the-walk-film-before-the-save"></a>

A film of the passes before the save settles it. The route that made the
state is deterministic under PCSX-Redux: `korb2_field_card_boot` walked by
`autorun_walk_route.lua` (korb2's door-`0` tile, then kor toward the
elevator, the random fights on the harvester's hand) reaches the scene
checkpoint on the same vsync `8557` with the same RAM, and
`LEGAIA_FILM_SCENE=kor` films every pass before it. The displayed frame is
the RAM's pose of the pass two back, exactly: the image child seated on that
pass's row - player `(1680, -32, 3730)` heading `1024`, yaw `1770`, eye
`(0, 611, 4768)` - reads `1.000`.

| Pass | Player `(X, footing, Z)` | Yaw / eye Y | Staging yaw / eye Y |
|---|---|---|---|
| displayed | `(1680, -32, 3730)` | `1770` / `611` | `1670` / `640` |
| between | `(1656, -56, 3730)` | `1736` / `651` | `1641` / `768` |
| RAM | `(1638, -64, 3748)` | `1702` / `681` | `1605` / `768` |

Two inferences of the rewind miss it. The previous pass's target is composed
on the composer's floor, not on the footing: `FUN_801DAB90` samples
`FUN_80019278` through the MAN-header ladder
(`World::sample_field_floor_height_static`), and under the pass-between player
that floor is already on the `768` tier while the footing still reads `-56`.
The rewind takes that floor from the engine's seat (`EngineObs::walk_floors`, `RetailObs::reseat_walk_rewind_on_floors`),
which reads `.923` on the state against `.913` without and moves no other walking state. The rest is
the seat: the player stepped `(-18, +18)` on the RAM's pass after `(-24, 0)`,
so a constant step stands the displayed player at `(1674, 3712)`, `18` units
off. No copy of `(1680, 3730)` exists anywhere in main RAM, but the step is
not history: the pad held one way all along. The player's tick remaps the
held word in place (`jal 0x800467E8` on `&_DAT_8007B850` at `0x801D03E4`),
runs it through the wall-slide resolver `FUN_80046494` at the player's own
position (`0x801D03EC`) and steps and turns along the mask it returns
(`andi s3, s0, 0xF000` at `0x801D04B4`). The state's held word reads `0x8000`
(Left); the stair rail widened it to Left + Up on the RAM's pass only, a
diagonal of the cardinal `24` less its quarter. So the older step is the one
the resolver answers at its own start (`WalkHistory::older_step`, over the
engine's collision through `EngineObs::walk_older_step`): tried on the newest
step's mask first, then on the held mask unwidened, at the controller's
cardinal step, and only where the resolver reproduces the newest step at the
previous pass's player. On `kor_field_route_walk` it answers `(-24, 0)`, the
seat lands on the film's `(1680, 3730)` and `image` reads `.997` (`.922`); no
other walking capture in the corpus moves.

A seat is not the last snap of the settle window. The entry script runs its
first pass on the ticks after the seat
([the region selector band and the entry order](divergence-field.md#the-region-selector-band-and-the-entry-order)), and in `town01` and
`town0c` the region selector's arm ends on `4C 39` (query, footing conform,
snap and focus clamp), two ticks after the seat composed the same pose on the
same spot - which put the composed eye back over the one the seat had landed.
Retail ran that pass when the player arrived, before the walk that left the
eye where the state holds it. So the zone camera
keeps what a seat landed, with the pose its snap composed (`SeatHold`), while
the player stands on the seat, and re-lands it on any later snap of the same
pose there. `town01_npc16_dialogue_first_page` read `1.000`,
`v0_1_pre_battle_tetsu` `1.000`, and the two Mei house doors `1.000`; the card-boot states that snap again move a few
thousandths each.

The hold keys on the player's footing as well as the spot, and a seat stands
the player before the footing conforms. `deene_field_card_walk` is seated at
`Y = -160` and stands on `512` a tick later; its seat snap composed at the
first height (pitch `340`), the region selector's `4C 39` re-snapped at the
second (pitch `424`, eye `(-76, -1894, 9770)`, the state's own staging
descriptor), and a hold keyed on `-160` would no longer match, drawing the frame under the composed eye rather than retail's live `-1837`: three pixels high. The footing settling under an unmoved player moves the hold
to the settled height and the pose composed there (`SeatHold`, in
`ZoneFollow`'s snap epilogue), so the re-snap re-lands the seat.

<a id="arrival-states-are-captured-before-the-town-runs"></a>

## Town arrival states

`s2_rimelm_town01`, `doman_arrival_from_korb2` and `son_arrival_from_doman`
carry the town's scene label and field mode, but every other observable is
still the overworld's: GTE `H = 368` (the value every `world_map`-class state
holds, and no other `field`-class state), BGM word `2000`, the fog gate raised,
and an overworld footing. `son`'s scripts write no fog gate at all, and
`FUN_8003AEB0` clears the gate on every scene load that is not a warp return
(`sw zero,-0x47ac(v0)` at `0x8003B690`, behind the `_DAT_8007B8B8 != 2` test
at `0x8003B510`), so a `son` whose loader had run could not hold it raised.
The loaded-scene define settles it: `0x80084540` still reads `map01` (`85`)
or `map03` (`391`) in all three. The corpus therefore scores them as the
overworld ([the corpus](../retail-compare.md#the-corpus)), where the word, the gate and the camera
agree. Scored under the label, every one of those channels would compare the
overworld against the town.

`s2_rimelm_town01` also holds none of `0x526..0x531`, the band `map01`'s
per-frame body owns (each pass clears `0x527..0x52E` and sets `0x528` while
the player stands in the map). Its install slice clears the band
(`+0x36..+0x44`) and the opening's walk record takes the player before the
body runs once - the system context is parked on `+0x13F` - so the band stays
down for the whole walk to the door. The seed starts that record at the
install pass for the same reason
([a record that took the player at the install pass](mid-script.md#a-record-that-took-the-player-at-the-install-pass)).

## A held track

The word says which track a script selected, not whether it sounds. Retail's
field slot `0x8007052C` is attached and audible only while the playing word
`0x8007B708` is raised (the replay primitive `FUN_80026478` sets it; the stop,
pause and timed-release arms clear it) and the slot's `SsSeqSetVol` word
`+0x6` is non-zero (`FUN_8002657C`, zeroed by the same arms). The engine's
side is its director's last control op after its last start. The `bgm`
detail marks either side `(held)`; the score stays on the word, because
every held-versus-sounding split in the corpus is script progress - a
timeline pause (`rim_elm_zoom_intro`, `rikuroa_pre_caruban`), a minigame's
own stop (`minigame_dance_pcsx`), a swap in flight - which the seed cannot
resume.

A swap in flight is the shape the word misreads most. Op `0x35` sub-op `9`
stores the new id at once, but the old track keeps the slot until the script's
sub-op `0xA` commit ([audio](../../subsystems/audio/bgm-swap.md#the-track-swap-handshake-fun_800243f0--op-0x35-sub-op-0xa)):
`chapter2_garmel_pre_songi` and `_pre_zeto` hold `_DAT_8007B750 = 0x9`
(start pending, load settled), the word naming `2033` / `2052` while the
loaded barrier `0x8007BA9C` still names `2043` and the slot is silent. The
same limit covers a flag the running script wrote after the entry read it:
`koin1`'s slot-machine record (`P1[56]`) raises `0x4B8` before its warp, and
the entry parks the track (`0x1000`) when that flag is up, so a fresh entry
over `minigame_slot_machine_pcsx`'s flags parks where retail's earlier entry
started `2018`.

<a id="ending-vignettes-are-mid-script"></a>

## Ending vignettes

`ending_vignette_rimelm_walkaway` is `map01` inside the credits: retail reads
pitch / yaw / eye depth `416 / 75 / 10389`, the engine `370 / 0 / 6400` after
the settle. The engine's camera is not wrong, it is early. The seed enters
`map01` and seats the player, and the credits script starts over: one tick in
it moves Vahn to the start of the path and snaps the eye depth to `6400`
(op `0x45`, slot 5 alone); about sixty ticks later a glide beat pulls the
camera back and round (slots 0, 1, 3..8). Traced per tick, the engine's
globals reach `416 / 77 / 10477` near tick 190 of that walk - within two
angle units and a hundred depth units of the retail state.

Retail is parked on the record's `B8 F8 82 08` rotate at `+0x97` with the
player still walking the compass leg `C1 F8 03 C4` at `+0x93` (the player's
`+0x94`), and the camera mover 123 of 780 frames into its glide. That is
the compass-walk arm's own shape: it seats the leg on the player and returns
past the op, and the `B8 F8` waits in the dispatcher prologue until the leg
lands. The `45 0B` glide after `+0x6E` likewise starts with the `+0x6E` leg,
not after it. The engine plays the walk the same way. Its legs once
stepped one unit a vsync and freed the next op on the vsync after a landing,
which put Vahn about a dozen vsyncs ahead of the glide over the record's five
walks and turns; on the game-frame grid
([cutscene](../../subsystems/cutscene/record-pacing.md))
the gated state stands `8` units from retail's player.

The frame matches once the overworld scales about the right point. The
credits walk holds the focus `(12091, 3449)` about a hundred units off the
player `(12194, 3550)`, and retail's 6x overworld scale, carried by the
rotation matrix, scales the world about the focus; the port scaled it about
the player, which slid the whole frame about 25 px sideways at that depth
with every camera word on retail's
([world-map](../../subsystems/world-map/walk-camera.md#walk-view-camera-retail-model-ram-pinned)).

The same record re-skins Rim Elm's landmark: `CC 08 50 20 00` puts record 8
on model `32`, the village the frame's foreground shows. The engine had run
the op without drawing it - the swap landed on no table a host read, and the
landmark's context sat on its key tile two tiles north of the object, so the
record's own `A3 08 60 17` read as a move - and drew the `.MAP` slot's mesh
in its place ([world-map](../../subsystems/world-map/terrain-load.md#placed-actors-and-the-mesh-resolver)).

The `credits_*_pcsx` rows are the same vignettes captured on PCSX-Redux,
played on from the ending's Rim Elm. Its south gate band (`town0e` `P2[6]`)
carries the hero out only once the Village Elder, who stands in the gate
opening (`P1[24]`, seated there by its spawn prologue's `4C 51 97 AF`),
has had his talk paged to its end; a walk onto the band before
that stops at `(24, 47)` against him.

<a id="the-dance-hall-state-is-inside-the-contest-entry-cutscene"></a>

## Dance-hall state

`minigame_dance_pcsx` is `koin3` with the qualifier request (story flag
`0x134`) raised, captured on the frame the hall starts loading the dance. Its
NPCs stand where `koin3`'s partition-2 record 6 walks them: a run of
cross-context `4C 51` NPC-run ops (from MAN offset `0x3ACF`) moves the player
to tile `(46, 101)`, Gala to `(49, 101)`, the Disco King to `(6144, 12672)` and
Mary to `(5760, 13120)` - every one of those positions is the retail
actor's own - and four of the floor dancers the headers place are gone from
the state's actor list. The engine seeds a fresh
scene entry, so it draws the placement headers (the Disco King front and
centre at `(6144, 13248)`, the four dancers present) and the frame reads as
"dancers placed wrong". It is script progress, not placement; the retail
frame is also partway into the load fade.

Record 6 sets `0x59C` just before the wait the state is parked on, and the
entry script reads that flag as the return from the dance floor. A card load
over the captured flags would spawn the judging record `P2[9]` ("Now for the
judges' decision.") and hold its box over the darkened scene, so the seed
lands the save without the record's own latches
([mid-script states](mid-script.md)). The push itself is drawn
under any box, the order retail's ordering table gives a kind-2/8 push
(`FUN_80024EE4` links at bucket `a0`, the MES glyphs at bucket 1 -
[cutscene](../../subsystems/cutscene.md)), and is framed at the displayed wait.

What still parts the frames is the stage. The back wall's three poster
panels are a video wall: `koin3`'s motion streams on `P0[5..=8]` cycle each
panel's mesh with op `0x0E` ([motion-vm](../../subsystems/motion-vm.md#op-0x0e---the-model-swap)),
and the state holds the centre panel on a model whose nine cells tile one
large image of Mary. The engine runs those streams, and the image child seeds
each record's captured model (`retail_object_models`,
`LEGAIA_SEAT_OBJECT_MODELS`) on the frame it captures - the displayed frame's
model, not the RAM's. A swap runs without a yield and the `0x05` wait after it
adds the frame step to its cursor `+0x8B` on the swap's own tick, so a cursor
spent back over the recent steps in two ticks or fewer dates a swap newer than
the frame on screen, which still shows the swap before it. A wait that runs
out clears the cursor, steps over itself and yields ahead of the next swap
(`0x800388AC..0x800388C0`), so a cursor of `0` past a `0x05` dates the swap by
the whole wait. Two of the panels swap every six vsyncs, two passes at step `3`,
so they are caught there on both Disco King states: `koin3_disco_king_talk_open` and
`koin3_disco_king_points_box` read `1.000` with the
walls' strobe above. The hall's beams are not part of it: they are placed
objects on clip `2`, all on one cursor, and stand on retail's frame. The dance floor's
palette cells are on the strobe the photosensitivity section describes
([field-ambient-fx](../../subsystems/field-ambient-fx.md#photosensitivity-guard)),
re-keyed every game tick.

The floor itself is drawn on both sides - every floor packet of the state's
display list has an engine triangle in the same family, place and colour. What
blacks it out in the port is the load fade: record 6's colour tween pushes a
full-screen `POLY_F4` under ABR `2` (`B - F`), and the push in the state's own
display list is grey `141`, linked after every scene packet. That list is the
one the GPU drew into the back buffer: VRAM's draw buffer holds a frame
whose floor the subtract has taken to black, while the displayed buffer is an
older frame under a lighter push, with the floor still green. The lag is the
usual two game frames, measured off the tween itself: the walk-in actor
(`_DAT_8007B62C`) reads clock `+0xC8 = 21` of a `27`-vsync ramp on a step-`3`
frame, so the tick the RAM holds built a push of clock `18` (grey `170`); the
draw buffer's list is the frame before (clock `15`, grey `141`), and the
displayed buffer's floor, read against the draw buffer's, sits under a push
of about `117..125` - clock `12`, one more frame back.

The engine draws that push too, and two things had to hold for it. The hall
sits on a frame-step floor of `2` and retail runs it at `3`, so on the engine's
own cadence the displayed wait of `15` is not a sum the record ever holds: it
gated a vsync late, on `16`. The seed hands the engine the capture's measured
step ([the seeding model](seeding.md)), and the gate is met on `15` (`21` on the
RAM's side). And the tween is ticked in the frame its op ran - the state holds
its clock and the wait's sum on the same `21` - where the engine's actor pass,
which runs ahead of its script pass, first ticked it a frame later and drew
every scripted fade one frame light. With both, the dancers' colours sit within
a few levels of retail's (`(26, 20, 7)` against `(23, 18, 7)` over the centre
pair) where the late gate read them darker and the late tween eight levels
brighter.

What still parts the frames is not the fade. The engine's floor is black under
a push retail's floor is still green under, so its cells are darker before the
subtract: the strobe's phase.
Retail's own two buffers - one game frame apart - agree on only `0.80` of
the blocks: the floor's palette strobe and the laser beams (the CLUT-cell
cycler on `(32, 507)`) that are on in the displayed frame and off in the
drawn one. The beams' cycler is walked back to the displayed frame
([the seeding model](seeding.md), `cycler_displayed_adds_flagged`). The floor's
rows follow the leader, whose strobe the seed walks only as far as the RAM's
pass allows, and what is left is that frame-to-frame strobe, a capture
limit.

The phase gate resumes record 6 and replays that staging, which puts the
camera exactly on retail's shot and the player on retail's `(5952, 12992)`.
An engine that stepped the placements the record pokes left the player at
`(6208, 13120)`; no poke engages a placement, so none runs.

<a id="a-capture-parked-on-an-end-latch-gates-on-the-clip-cursor"></a>

## Captures waiting on an end latch

`minigame_baka_pcsx` is `koin1` with the player's talk to the Baka Fighter
cabinet (flat `64`) parked on `AD F8 08` at `+0x41`, the spin on the end latch
of the sit-down clip the record poked just before (`B8 F8 84 17`, `B3 F8 0A`,
`AC F8 08`). The state says how far that clip has run: the player holds clip
`4`, fifteen frames at three cursor units a vsync, on cursor `219` of `239` -
seven vsyncs short of the latch - and the frame on screen shows him seated
with his back to the camera.

A gate on the PC alone is met on the first tick the engine's record stands
on the `AD`, where the clip has only begun, and the engine frame caught Vahn
swinging a leg over the stool. So a gate parked on `AD F8 08` carries the
player's clip cursor `+0x68` (`ScriptGate::latch`) and is met once the
engine's player clip (`World::player_script_clip_cursor`) has run as far.
That is the RAM's cursor, and a latch has no wait to take the display lag
off, so the image child takes its frame the lag's ticks earlier (the battle
drives' retake, `LEGAIA_CAPTURE_DISPLAY_LAG`, counted from the tick the
engine started replaying the record). `minigame_baka_pcsx` reads `0.965`
and `minigame_slot_machine_pcsx` `0.993` (from `0.961` / `0.990`); the
remaining blocks are the floor emblem's palette cycle.

A spin on another actor's end latch (`AD <t> 08`, `t` a placement or an
object) gates the same way: the gate carries the target, its clip `+0x5C` and
its cursor `+0x68` (`ScriptGate::clip_latch`), and is met once the engine's
clip on that target (`World::npc_clip_for_target`) is the same and has run
as far. The clip seat stands the cursor back on the displayed frame once the
gate holds, so the gate keeps the latch from the tick it is first reached
while the target stays on that clip. This is what dates a bind the record
made inside the display lag ([the other framebuffer](divergence.md#the-other-framebuffer)):
`urudre2_dark_floor` reads `.999` (from `.974`).

<a id="a-capture-held-behind-a-walking-placement-gates-on-the-leg"></a>

## Captures waiting on a walking placement

A compass walk on a placement (`B7` / `C1 <id> b0 b1`) does not park its
record: the arm seats the op on the target's `+0x94`, raises its `0x400` and
returns past the op, and the dispatcher prologue (`0x801DE90C..0x801DE944`)
then returns the record's next cross-context op on that actor at its own PC
until the walk kernel lands the leg. A capture parked on that op says
nothing about the leg through its PC; the target's spent units `+0x54` do.
`rim_elm_queen_bee_battle` is parked on `town0c` `P1[21]`'s `C1 3B 02 41`
with flat 59 eight units into the `C1 3B 02 46` leg before it (`64` world
units west of the leg's start), and a gate on the PC alone met it on the
leg's first tick, with Nene still on her start tile.

So a gate on a cross-context op whose target node carries the halt bit with
a compass walk seated carries the target byte and that cursor
(`ScriptGate::walk`, the `:w<id>.<units>` tail of `LEGAIA_SCRIPT_GATE`), and
is met once the engine's leg on the same placement
(`World::npc_compass_walk_accum`) has spent as many - or has landed. A leg
spends one unit a vsync, so the image child's gate takes the display lag's
vsyncs off.

The same capture shape exposed an engine defect on the frame grid's other
side. A turn (`B8 <id> <dir> <budget>`) raises the same `0x400` on its NPC
for the ramp, so the op after it on that actor waits too; the timeline
honoured that for a turn armed on an earlier tick but not for one armed in
the same slice. `edteien` `P2[1]` (`ending_vignette_fullscreen`) runs
`B8 0A 82 0C` then `C1 0A 02 CB`: the engine started flat 10's walk with the
turn, twelve vsyncs ahead of retail's, and the state caught it `28` units
further along. With the hold, every placement of that state stands on
retail's position.

<a id="an-attack-face-capture-frames-the-shot-the-state-before-it-armed"></a>

## Attack-face captures

The three `super_queue_replace_*` states are one base capture with a
RAM-injected action queue, so they carry the same camera words: `ctx[7]` is
`0x14`, `ctx[+0xD] = 3`, `DAT_8007BD71 = 0xFF`, eye `(0, 972, 2867)` at pitch
`0x80`, yaw `3205`. The seed `0x0C` stores the `0x800` rung over the yaw
counter (`0x801E2CF8`), arms case 6 (`jal 0x801D5854` with `a1 = 6` at
`0x801E2D50`), and only then stores state `0x14` (`0x801E2F18`) and the
`0x200` rung (`0x801E2F20`). The capture reads `0x14` with the counter still
on `0x200`, so `0x14`'s body has not run: the camera is the walker's pass
after the seed's arm, closing on that arm's endpoint, yaw `4062` =
`0x800 + 0x800 - actor[+0x46]` (the capture's tween table `ctx[+0x118C]`).

Three things put the engine on the same pass:

- **The seed's own shot.** On the per-vsync SM the seed's pass and the
  `0x14` store land on one tick, and the camera framed the live state. So the
  seed's shot never reached the camera, and the engine glided toward
  `0x14`'s `0x200`-rung endpoint (`2561`). The camera now frames the seed's
  pass as the seed's on both cadences (`World::battle_camera_state`).
- **The acting seat's heading.** The case-6 arm subtracts the attacker's
  `+0x46`, which `0x14` recomputes from the target bearing
  (`0x801E3078..0x801E3088`). Before that store, the heading is the one
  Vahn's last turn left (`34`), which the replayed prompt does not restore,
  so the seed stands the seat on it (`RetailBattle::seeded_facing`). A
  Spirit turn (category `4`) writes no heading at all, so the seed keeps the
  acting seat's through its band and its Done tail too
  (`nivora_duel_pre_megaton_press`: Gala at `3980`, which the Done band's
  case 6 subtracts from the yaw counter).
- **The turn order.** The capture is round `0` (`ctx[+0x28A] = 0`) with
  both initiative keys `+0x16C` spent, so Gobu Gobu had already dispatched.
  A replayed swing walks Gobu Gobu about `250` units on and pushes Vahn `164`
  back, so the spent key is seeded
  ([combatants that had already acted](battle-walks.md#combatants-that-had-already-acted)): the monster sits the round
  out and both stand on retail's ground.

With all three the endpoints agree (`4063` against `4062`), the glide origin
is aligned ([an ease-out camera carries its history](battle-camera-ease.md)), and the
`camera` channel reads `1.0`. The frame's residual is the pose of the
injected swing and the stage.
