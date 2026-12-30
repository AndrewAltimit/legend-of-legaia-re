# Seeding: timing and phase alignment

Part of the [retail comparison corpus](../retail-compare.md): the clocks and phases that the seed
copies from a state's RAM, so that both halves of the comparison score the same moment.

Retail's frame shows one moment, and the engine's frame is taken a fixed number of ticks after it
enters the scene. Everything that depends on the time since the entry therefore has another phase
on the engine's side: palettes, fog, drifting parts, clip cursors, tweens. The harness reads these
phases from the state's RAM, passes them to the image child in `LEGAIA_SEAT_*` variables, and
writes them over the engine's values on the frame it captures.

## Display lag

The frame on screen is older than the RAM by the display lag, two game frames
(`display_lag_vsyncs`). The pacer `FUN_80016B6C` puts the display on the page that the previous
`DrawOTag` drew and then draws the frame's table into the other (`PutDispEnv` at `0x80017230`,
`DrawOTag` at `0x80017288`). Almost every value below is therefore taken back by two game
frames, using its own rate, before it is written.

Three rules apply to all of them:

- The seat replaces only the value. The engine's own spawn, script or program still has to create
  the object, unless the table says otherwise.
- A program that ran inside the lag has to be undone step by step, not by its current rate.
- An object that was created inside the lag is left out, because the displayed frame had not drawn
  it.

## List of seats

| What | Read by | Variable | Written by |
|---|---|---|---|
| [Script counters](#script-counters-and-random-seed) | `hold_slot_table` | `LEGAIA_SEAT_SLOT_TABLE` | before every tick |
| [HUD idle countdown](#hud-idle-countdown) | `_DAT_801F348C` | `LEGAIA_HUD_COUNTDOWN` | `world_map_panel_host::hud_phase_hold` |
| [CLUT-cell cyclers](#clut-cell-cyclers) | `retail_cell_fx` | `LEGAIA_SEAT_CLUT_FX` | `AmbientFxState::cell_fx_seed` |
| [Fog records](#the-fog-pool) and the eased offset | `retail_fog` | `LEGAIA_SEAT_FOG`, `LEGAIA_SEAT_FOG_DT`, `LEGAIA_SEAT_FOG_OFFSET` | `BootSession::seat_field_fog` |
| [Sheets, rings and walls](#sprite-arm-sheets) | `retail_sprite_arms` | `LEGAIA_SEAT_SPRITE_ARMS` | `World::install_sprite_arm_snapshot` |
| [Turning parts](#turning-ambient-parts-text-balloons-and-notices) | `retail_turning_parts` | `LEGAIA_SEAT_TURNING_PARTS` | `World::seat_ambient_part_banks` |
| Text balloon | `retail_balloon` | `LEGAIA_SEAT_BALLOON` | on the capture frame |
| Incense notice | entry context `_DAT_8007B450` | `LEGAIA_SEAT_INCENSE_NOTICE` | at seeding |
| [Scrollers, flipbooks, CLUT walk](#vram-scrollers-and-flipbooks) | `retail_scroll_rects`, `retail_flipbook_rects`, `retail_clut_walk_rects` | `LEGAIA_SEAT_VRAM_RECTS` | `AmbientFxState::vram_rect_seed` |
| [VRAM left by the scenes before](#vram-left-by-the-scenes-before) | the state's whole VRAM | `LEGAIA_SEAT_ENTRY_VRAM` | `apply_entry_vram_seed`, at the launch |
| [Vertex morphs](#vertex-morph-envelopes) | `retail_morphs`, `retail_morph_weights` | `LEGAIA_SEAT_MORPHS`, `LEGAIA_SEAT_MORPH_WEIGHTS` | `World::seed_field_morph` |
| [Walkers](#walkers-the-player-and-placed-objects-clips) | `retail_walkers` | `LEGAIA_SEAT_WALKERS` | `World::seed_ambient_walker` |
| Other moving placements | `retail_displayed_movers` | `LEGAIA_SEAT_PLACEMENTS` | with the scripted seats |
| [Turned heads](#turned-heads-and-ended-tweens) | `retail_looks` | `LEGAIA_SEAT_LOOKS` | `World::seed_placement_look` |
| Overworld bodies on a stream | `retail_overworld_movers` | `LEGAIA_SEAT_PLACEMENTS`, `LEGAIA_SEAT_OBJECT_CLIPS` | with the scripted seats |
| A player moved by a script | `retail_carried_player_seat` | `LEGAIA_SEAT_CARRIED_PLAYER` | `World::seed_carried_player_seat` |
| Player's clip | `retail_player_clip` | `LEGAIA_SEAT_PLAYER_CLIP` | `World::seed_player_clip` |
| Placed objects' clips | `retail_object_clips` | `LEGAIA_SEAT_OBJECT_CLIPS` | `World::seed_object_prop_clip` |
| [Photo panel](#ending-vignettes-and-the-credit-crawl) | `retail_panel` | `LEGAIA_SEAT_PANEL` | on the capture frame |
| Credit lines | `retail_sprite_seats` | `LEGAIA_SEAT_SPRITES`, `LEGAIA_SEAT_SPRITE_WAIT` | on the capture frame |
| [Scene grade](#grades-attached-lights-and-rolled-parts) | `retail_scene_grade` | `LEGAIA_SEAT_GRADE` | `World::seat_held_scene_grade` |
| Attached lights | `retail_attached_lights` | `LEGAIA_SEAT_LIGHTS` | `World::seat_attached_light` |
| [Actor tints](#placement-tints) | `retail_actor_tints` | `LEGAIA_SEAT_TINTS` | `World::seed_actor_tint` |
| Placed objects' headings | `retail_object_headings` | `LEGAIA_SEAT_OBJECT_HEADINGS` | `World::seed_object_heading` |
| Placed objects' scales | `retail_object_scales` | `LEGAIA_SEAT_OBJECT_SCALES` | `World::seed_actor_scale` |
| Rolled mesh parts | `retail_mesh_parts` | `LEGAIA_SEAT_MESH_PARTS` | `World::install_mesh_part_snapshot` |
| [Clear colour](#clear-colour-curvature-and-the-screens-timers) | `retail_clear_rgb` | `LEGAIA_SEAT_CLEAR` | on the capture frame |
| Overworld curvature offset | `retail_curve_bias` | `LEGAIA_SEAT_CURVE_BIAS` | on the capture frame |
| Dialogue page mark | `retail_page_mark` | `LEGAIA_SEAT_PAGE_MARK` | `World::seat_page_mark_frame` |
| Hand and triangle bob | `retail_cursor_timers` | `LEGAIA_SEAT_CURSOR_TIMERS` | `World::seat_pause_cursor_timers` |
| Play counter | `retail_play_counter` | `LEGAIA_SEAT_PLAY_CLOCK` | `World::seat_play_clock` |

<a id="script-counters-the-random-seed-and-the-hud-countdown"></a>

## Script counters and random seed

Two values are kept constant through the settle window:

- the field VM's script-counter table (`0x801C6460`, `hold_slot_table`);
- on field and overworld states, the BIOS `rand()` seed `0x80009010` (`hold_rand_seed`), so that
  every settle tick draws the value that retail's next draw would.

The image child holds the counter table in the same way. The seed passes it as
`LEGAIA_SEAT_SLOT_TABLE` (`field_seeds::slot_table_env`), and the window writes it back before
every tick up to its capture, so a timer that the frame's scripts count towards is at retail's
value in both halves.

Example: `map03`'s cart clock (`P1[0]` `+0x248`) rolls `rand() & 0xFF` against `1` every frame
once its counter holds `240`, and `minigame_fishing_pcsx` was captured with the counter there.
With a free-running stream, the draw succeeded during the settle window, spawned `P2[18]`
and flew the cart back (`0x5A3`, `0x467` set, `0x466` clear), which had not happened yet in
retail.

## HUD idle countdown

The field party HUD appears after the player has been idle for a time (`_DAT_801F348C`,
`FUN_801D0D38`). The settle window is longer than the `0x28`-frame near idle, while a card-load
state is usually saved two or three frames into it, so without a seat a stationary player shows a
readout that retail's frame does not have yet. The countdown is read from the state
(`LEGAIA_HUD_COUNTDOWN`), and the window arms the HUD again until the countdown reaches that value
at the capture tick (`world_map_panel_host::hud_phase_hold`). A state whose countdown has expired
(`0`) shows the readout on both sides.

A countdown still running in RAM belongs to a pass newer than the frame on screen. The image child
is aligned on the value two passes back (`displayed_countdown`: `DAT_1F800393` a pass, no higher
than the idle). `koin1_coin_counter_open_retail` has `1` under a step of `3`: its screen has no
readout yet, and the next pass draws one.

The overworld runs the same HUD on its far idle (`0xA0` frames), which is longer than the run
before the capture. There the running countdown is also limited to the value that it can
still have (`hud_countdown_cap`). Without the limit no overworld capture drew the readout
that retail's frame
shows.

## CLUT-cell cyclers

A CLUT-cell cycler is a move-VM part (`FUN_80021DF4`, render mode `+0x5A = 3`) that recolours one
rectangle of palette entries. `FUN_80019D50` rewrites its captured rect from only its adds
`+0x90/92/94`, its mode `+0x9E` and its white amount `+0x68`
([field-ambient-fx](../../subsystems/field-ambient-fx.md)). The state's live parts are read off
the actor lists (`retail_cell_fx`) and written over the values of the matching rects
(`LEGAIA_SEAT_CLUT_FX`, `AmbientFxState::cell_fx_seed`). The parts' move programs still run, and
only the written cell is the captured one. `jouine`'s flesh walls cycle their hue through
green. Before these values were copied, the score of `cort_evolved_pre_battle`'s walls
depended on the phase that they happened to have.

A battle state passes its cyclers in the same way. The battle VRAM pass writes a seed over the
matching rect of a part that the engine already runs (`World::apply_battle_vram_moves`), and never
before it exists, because a seed written before the part's first armed tick would be captured as
its source. The evolved-Cort arena's flesh palette is one (record `0x80078760` on CLUT
`(32, 479)`, placed by PROT 0968's hand-back). Without the seat the flesh was near black where the
capture's is dark red.

### Adds of the displayed frame

The adds in RAM are the newest frame's, or the next one's where the move program changes them
after the upload. A strobe record changes them every frame or two. The displayed frame is
two frames older and its own uploads have been overwritten, so the seed computes its phase
from the part
(`cell_fx_displayed_phase`). The part tick has a fixed order: reduce the wait `+0x54` by
`frame step * 8`; integrate `(velocity * frame step * 8) >> 6` into each add; upload; then enter
the move VM while the wait is below zero. The state therefore has enough information to go
back two ticks:

- **The step of the lag's ticks.** The two ticks walked back ran on the two passes the displayed
  frame lags by, so the walk uses the step of those passes where the state confirms it,
  as for the scroller's rolls (`scroll_lag_step`). If the two newest entries of a
  battle history are clamps, both passes ran at step `4`, although the history gives
  `3`. `cort_evolved_card_doomsday_mid_cast`'s flesh cycler
  set its hue and value rate `+4` on the RAM's tick. Two step-`4` ticks back its adds
  are `36`. Two step-`3` ticks give `28`, and the flesh was then a 5-bit step off at
  `2434` pixels.
- **Ticks since the last run.** A program waiting on a `WAIT_SET v` has `v << 3` on the
  tick it ran and `frame step * 8` less on each tick after (`cell_fx_idle_ticks`). A run
  that ends on
  `WAIT_SET v` follows the one before by `(v << 3) / (frame step * 8) + 1` ticks.
- **No run inside the lag.** Each add moved by its velocity alone (`cell_fx_displayed`), so the
  value is the RAM's less two integrations. The white amount `+0x68` steps back by its own rate
  unless it is on its `0x100` clamp.
- **Runs inside the lag.** A loop body made only of the cycler ops (`0x2B` absolute adds, `0x2D`
  add, `0x2E` velocities, `0x09` waits, inside a never-ending `0x18` / `0x1A` loop) is undone run
  by run (`cycler_displayed_adds`). An add is subtracted; a velocity or an absolute set is
  restored from the program's previous op of the kind; and each tick's integration is undone with
  the velocity in force on it. The value that a set overwrote is found by replaying the
  adds and velocity ticks since the previous set onto that set's value. Example: the
  dance hall's lamp cell
  `(96, 506, 64, 1)` ramps its V from `-96` by `36` a tick and then sets it to `0`. On
  the tick of that set the ramp was at `+12`. VRAM has that value, and the frame on
  screen is at `-60`.
- **Extension ops** (`cycler_displayed_adds_flagged`). `0x2F 0x1E`, which adds to one of the
  program's own later operands, is undone on a copy of the program words, so a set restores the
  operand that its last run read. `0x2F 0x13` / `0x14`, the system-flag branches, do nothing when
  the state's flag (`0x80085758`, `FUN_8003CE64`) falls through. Example: `koin3`'s laser cell
  `(32, 507, 48, 1)` runs `2F 1E 1 0x60, 2B h 0 0, 09 1, 2B 0 0 -256, 09 1, 2F 13 0x4F3 -6`, so
  the hue steps `0x60` a pass and the cell goes black between. The RAM and the older buffer
  both have a black tick, while the displayed frame is lit at the hue one step below the
  record's.
- **Counted loops.** A program with `0x18 n .. 0x19` inside the never-ending `0x1A`, whose counts
  or waits `2F 05` draws from `rand()`, is walked back along the path it executed
  (`cycler_traced_adds`). The part's loop registers (`+0x88` / `+0x8C`, `+0x8A` / `+0x8E`, the
  open's PC and the count left) show whether a body start was reached from its close or its open.
  A word that `2F 05` wrote is unknown only before the op that wrote it.
  `koin1b_field_route_walk`'s lamp cells `(144..176, 507)` read that way (`4128` pixels off on the
  older buffer's cells, `29` walked back).

- **A cycler that follows another** is computed from its leader (`slot_cell_displayed`).
  The leader
  saves its adds into an actor slot on every run (`2F 27 slot`, `0x801D42A8`), and a follower's
  loop loads them back with its own S and V scales (`2F 28 slot sy sz`, `0x801D42D8`), an optional
  `2D` and a `09 0` wait. The follower copies the leader's run of the same pass if it ticks after
  the leader, and the run before if it ticks first. `koin3`'s hall walls `(128, 508)` have
  a quarter of the leader `(16, 507)`'s strobe: V `-13` in the RAM of
  `koin3_disco_king_points_box`,
  `-50` on its screen.

### Fallback: the older buffer's cells

A cycler that none of these rules covers (any other `0x2F` op, a branch that its flag
takes) uses the closest data that is still available: the cells as the frame after the
displayed one uploaded them
(`retail_older_buffer_cell_rects`, in the `LEGAIA_SEAT_VRAM_RECTS` file, written after the
engine's cycler output). `FUN_80019D50` builds each repacked row as a `[x, y, w, h]` block at the
packet cursor `*(0x1F8003A0)` (`0x80019DA0..0x80019DD4`) and `LoadImage`s it from there
(`0x8001A004..0x8001A030`). Each of the two frames that a state has therefore keeps its uploads
in its own packet buffer: `DAT_8007B728[gp+0x434]` for the newest, which VRAM matches, and the
other for the one before. The fallback is therefore always one frame off.

`LEGAIA_RC_CELL_PHASE=off` uses the RAM's adds and that record for every cycler, for comparison.
With VRAM's newest upload as the fallback, `kor3_field_route_walk` and
`minigame_dance_retail_dancing` scored lower, and using VRAM's cells for every cycler
lowered the
dance hall states by thousands of pixels.

### Why the phase is derived per cycler

Neither buffer is right for every cycler. `koin1`'s spotlight cones (`casino_ticket_counter*`,
cell `(16, 507)`) follow a triangle wave two ticks a side
([field-ambient-fx](../../subsystems/field-ambient-fx.md#the-clut-cell-hsv-cycler-the-pulsating-flesh)).
The newest upload is `v = -12`, the older buffer's `-18`, and the displayed framebuffer, two ticks
back, is at `-12` again: the walk undoes tick `N` (`+6`), the `+2` velocity run, and tick `N - 1`
(`-6`). Using VRAM's newest cells for every cycler raised the casino but lowered `minigame_dance_pcsx` (by `0.020`, `0.834` to `0.814`), whose strobes and fades are on other phases.

| State, phase derived per cycler | Image |
|---|---|
| casino | `1.000` |
| dance hall | `0.942` |
| `baka_fighter_entry_pretransition` (its hue rows wait for long periods) | `1.000` |
| `rugi_field_card_boot` (retail) | `1.000` |

No field state with a cycler scores lower. The casino, dance and Baka states run on a
patched disc, so they confirm only the harness rule and say nothing about the engine.

`minigame_dance_pcsx` shows three phases in one state. Its newest buffer holds the fade push at
grey `170` and the older one at `141` with the cycler rows right behind it. The displayed
framebuffer is `28` greys (one `3`-vsync step of the fade) brighter than the other framebuffer,
which the older buffer's ordering table draws, so the push on screen is `113`. The newest frame's
cells are black at the spotlight cones' CLUT `(32, 507)` where the older frame's are lit. Of its
21 cyclers, 13 reproduce the newest upload from the RAM's adds through the engine's kernel.
For the other eight, the result matches neither buffer. The cause is either a change after
the upload or a difference in the kernel, and this measurement cannot separate the two.

## The fog pool

The positions and ages of the fog sheets depend on the `rand()` stream since the entry,
which no seed reproduces. The image child installs the state's own live records (pool
`_DAT_8007B7E0`,
`retail_fog`, `LEGAIA_SEAT_FOG`) on the frame it captures
(`FogPool::install_snapshot`), and the frame's render step ages, moves and draws them
as retail's did. The tick has already stepped the
engine's own pool by then, so the frame's fog draw installs the records and runs that step again
over them (`BootSession::seat_field_fog`), through the shot the frame is drawn with. That shot has the
capture's own seats on it: a frame saved while the screen shook stands on the eye the displayed
pass recorded, which the camera's globals do not hold
(`conc3_ceremony_mist_monsters_displayed`: `.9943`, and `.9175` with the sheets on the globals). With the records installed, the overworld mist of
`field_walled_collision_pin` matches retail's frame to within the metric's noise, so the sheet
renderer is right. The headless half keeps its own pool, because its spawns draw the stream that
the battle half aligns on.

### Passes to take back

Age and drift are taken back by the passes between the state's pool and the displayed frame. The
number depends on whether the state was saved before or after its frame's fog walk. The table that
the CPU is building (scratchpad `0x1F8003F4`, `retail_frame_table`) shows which: if it holds fog
sheets, the walk has run and the screen is three passes back; if it holds none, two
(`retail_fog_displayed`).

The older table still in the RAM is one pass behind the pool on a PCSX-Redux state and two on a
Mednafen one (`FOG_TABLE_PASSES`). Rolled back by that much, the integer fog kernel reproduces
that table's packets corner for corner, and no other number comes close
(`fog_table_passes_capture_disc`). The displayed frame is the table before it. A fixed three
passes was one too many on a PCSX-Redux state saved before its walk.

- `nilboa2_field_door_hop` was saved after its walk. Its RAM has both tables, which
  match the pool rolled back one and two passes. Its back page shows the second, and
  its displayed page shows the pool three passes back. It scores `.999` (from `.997`).
  Its newest table draws a sheet over a cliff
  triangle and the screen does not. The cause is this lag and not the draw order.
- `concnow_field_door_hop` scores `1.000`.

**The step of each pass.** Every pass is taken back by its own step and not by the newest
one (`fog_pass_steps`). The pacer `FUN_80016B6C` keeps the pass's step at `0x1F800393` and
the step of the current wait at `0x1F800392`. If the two bytes differ, the state was saved
inside that wait, and its pass ran with the older step. The displayed pass's own step also
goes to the child
(`LEGAIA_SEAT_FOG_DT`), because the walk sizes a sheet by the age it has just advanced
(`0x8003F71C..0x8003F748`). `field_walled_collision_pin` ran its last passes at `4` while the next
step was already `3`: `.9995` from `.9756`.

**A state saved inside the walk.** `FUN_8003F348` zeroes the live count `0x8007BCA8` and adds each
record as it passes it. If the count is less than the number of live records and the table
already has fog, the count shows how far the walk had come: the records after it have not
made the frame's step, so they go back one pass fewer (`fog_walk_cursor`). `vell_fog_field`
has `24` records under a count of `14`: `.9997`
from `.9681`.

### A raised gate over an empty pool

The child installs only live records. If the fog gate is raised and a region is enabled, the child also fills its own pool from its own `rand()` stream, and its sheets are then in places where retail has none. A field or world-map state with the gate raised and no live record therefore passes `LEGAIA_SEAT_FOG=none`, which installs an empty pool as in retail. An empty pool under a raised gate is a real retail state: a shot that frames a
small part of the visible-tile window culls most new sheets on their first walk
([the pool's cull](../../subsystems/field-ambient-fx.md#a-raised-gate-can-hold-an-empty-pool)).

Example: the RAM of `urudre2_dark_floor` has the gate raised, the scene's one region
enabled and no live record, and neither of its two ordering tables has a sheet (CLUT
`0x7640`). The child
drew four half-sheets of its own pool across the top right of the floor, and the subtractive
purple grade left them as a brighter patch, two 5-bit steps up on every channel, over rows
`0..31`. When the shake is also corrected (with the displayed pass's eye from the
[sidecar](seeding.md#the-displayed-frames-sidecar)), the empty pool raises the still
from `.9510` to `.9998`. Without that correction it raises it from `.4005` to `.4237`.
`urudre2_dark_floor_displayed` scores `.9998`.

### Vertical offset

A sheet is drawn against the camera's eased vertical offset `_DAT_8007BCAC` (`FUN_8003F3FC` at
`0x8003F448`), which depends on the ground the player has walked. The child sets it together with
the records (`LEGAIA_SEAT_FOG_OFFSET`). `concnow_field_door_hop`'s word is `163`, and the
engine's was `233`, so every sheet was about `70` units too high. With the offset set the
frame scores `.996` (from `.887`).

The RAM's word belongs to the newest pass, and the ease continues during the lag, so
the displayed sheets used an older value. A state with the [displayed frame's
sidecar](seeding.md#the-displayed-frames-sidecar) uses the offset that its displayed
pass's fog walk read: `concnow_field_door_hop_displayed` has `157` there, the RAM
`163`. It scores `.9963`; with the RAM's word `concnow_field_door_hop` scores `.7968`.

### Sheets near the player

A record near the player ages faster, so more than its normal rate has to be taken back
there. Inside
the player's box (`+-0x180` in `x`, `+-0x80` in `y` and `z` round the player actor `0x8007C364`'s
`+0x14..+0x18`) a pass ages a record at twice its rate, and at five times with a D-pad bit
of the held word `0x8007B850` set (`0x8003F64C..0x8003F710`). The test reads the record's
position before
that pass's drift, so the rewind takes the drift off first. The player and the pad are the
state's, assumed constant through the passes.

When only the normal rate was taken back, each sheet round the player was a pass or two
older than retail's, and an older sheet is brighter and wider while it fades in.
`ending_vignette_rimelm_walkaway` drew the
mist band round Vahn one 5-bit step high on every channel. With the box rule it scores `.9936`,
`stone_field_route_walk` `.9998` and `teien_field_run` `.9999`.

## Sprite-arm sheets

A sprite-arm sheet is an ambient part with draw kind 4 (`+0x56 == 4`) and the sprite-arm bit
`+0x9E & 0x4000`, ticked by `FUN_80021DF4`. Its emitter moves to a random point and yaw before
each spawn (`garmel`'s cave mist,
[field-ambient-fx](../../subsystems/field-ambient-fx.md#a-spawned-sheet-drifts-along-its-spawners-yaw)),
so the number of sheets matches retail's, but their positions never do.

The image child takes the state's live sheets (`retail_sprite_arms`, keyed by their stager record
`+0x48` less the bundle base `_DAT_8007B8D0`) and copies their values to the engine's
sheets of the same record (`LEGAIA_SEAT_SPRITE_ARMS`,
`World::install_sprite_arm_snapshot`). The copied values
are position, rotation banks, render scale, far colour and depth-cue level. For a
keyframe-pose node
(`+0x5A == 6`, `map01`'s ridge bank) it also covers the packed clip entries of its `+0x4C` block,
written as both keyframes of every part so that the mode-6 tail packs them back unchanged.

- **More sheets in retail.** An emitter picks each sheet's record at random, so the engine
  may have no sheet of a record that is live in retail. One is then spawned from its stager
  record
  with its first slice run (`World::spawn_sprite_arm_sheet`) and placed like the others. `kor`'s
  steam emitter (stager record `0xEEC`) moves every 96 frames and spawns one of eight sheet
  records, and the state's two drawn sheets (`0x12F4`, `0x124E`) were often not live in the child.
- **No sheets in retail.** On every field and overworld state without a sheet the variable
  is `none`, and every sheet in the child is removed. `bubu2`'s entry loop adds `2`
  to slot `1` a frame and, past `30`, subtracts `80` and drops stager record `2` at the player
  (`4C CB 01 02 00`, `4E 00 60 1E ..`, `4C CC 01 50 00`, `B4 F8 30 01`): two breath-puff sheets
  (record `8`) that live about `60` vsyncs. `bubu2_field_door_hop` has slot `1` at `20` and
  no part at all, and the child drew a pale disc in front of Vahn.

With the seat `kor_field_route_walk` scores `.909` (`.862` before), and the two other Sol Tower
stair walks `kor3_field_route_walk` / `kor4_field_route_walk` `.988` / `.984` (`.954` / `.953`).

### Level and pose of a sheet

Each sheet is taken back by the lag: its position along its heading and speed, and its depth-cue
level `+0x78` along its rate `+0x90` (the part tick's motion block moves a sheet's level as it
moves a ring's, `FUN_80021DF4` `0x80022B4C..0x80022B7C`). A keyframe-pose node's packed entries
are blended again from the block's keyframe records at the cursor `+0x22` less `+0xD0` a vsync
(`displayed_pose_entries`). With no lag this reproduces the block's own entries on every pose node
of `map01_tree_revival_cutscene`.

Example: `garmel`'s cave mist fades in at `-26` a vsync. The RAM's level `3939` packs colour `4`,
and the displayed frame, six vsyncs back at `4095`, draws `0`. With the RAM's level each dithered
additive sheet lit the high dither cells a step brighter than retail's frame
(`garmel_zeto_appears_taunt`), and the revival's puff sheets over `map01`'s ridge were a pass too
bright.

### Rings, walls and crowns

The other draw-kind-4 parts (no sprite-arm bit) use the same seat for their placement, and also
for their growing channels: the radii `+0xB4` / `+0xB6`, the heights `+0xB8` / `+0xBA`, the length
`+0xC8` and the level `+0x78`, each taken back along its own rate (`+0xC0..+0xCA`, `+0x90`). Their
render scale `+0x72` is taken back on its rate `+0x92` (`displayed_part_scale`). The engine's
colour word stays. The number of columns that the builder divides the ring into
(`+0x9C`) is copied as well, because a stager op may draw it at random.

- `garmel_zeto_appears_rising` has eight arcs of `64..95` columns. The child's random
  draws gave other counts, so a beam started at another column's corner, a pixel off.
  The child's count depended on the order in which finished parts leave the pool, so a
  correct change to that engine rule could change the still.
- `juui1_vortex_exit_flash`'s two flash discs grow `11` a vsync, `594` in the RAM and `528` on the
  displayed frame six vsyncs back. With the RAM's scale they were a tenth wider than retail's.
- `map01`'s Genesis Tree revival grows a ring of `32` columns round each of four points every `81`
  vsyncs at a steady step. Retail's step varies on busy frames, and its spacing is `84` to
  `104` vsyncs, so the ring through the camera was two passes ahead of retail's while the
  far ones were behind. With the copied values the ring bands match retail's packets, as
  the ridge's puff sheets do.
- `vozz_ozma_hatching_crawl`'s sparkles round Ozma's egg are placed by `rand()` like the mist, and
  the two that the engine had put beside Gala leave the frame.
- `garmel_zeto_appears_rising`'s light bars are where retail's are. With the RAM's level the floor
  ring was brighter than the frame shows.

## Turning ambient parts, text balloons and notices

### Turning parts

The part tick adds a mesh part's bank rates `+0x80..+0x84` to its render banks every pass, so its
angle depends on the time since the scene entry. Every live part with a non-zero rate outside
render modes `3` / `5` and the sprite-arm sheets (`retail_turning_parts`) is passed with its banks
taken back by the lag (the battle half's `displayed_part_halfword`), and they are written over the
engine's part of the same record (`LEGAIA_SEAT_TURNING_PARTS`, `World::seat_ambient_part_banks`).
The program and its rates remain the engine's own.

The world map display's pointer turns in the same way from the moment the display
opens. It is not on an actor list: its node is the word at `0x801CF788` that the
display's tick reads (`retail_map_pointer`). It is passed in the same variable.

Example: `noaru`'s ice-floor bowl (stager record 40, rate `-8`, `-1` a vsync about Y) reads
`+0x26 = -241` in `noaru_field_card_walk`. The child's settle window had turned it half as far,
and the floor's texture was rotated round the focus under the pillars (`image` `.629`). The rest
of that state's difference was the bowl's six screen-sized `POLY_FT4`s (corners up to `216` px off
screen), whose corners depend on the GTE's saturated `IR` and `SZ` and do not follow a
pinhole projection
([renderer](../../subsystems/renderer/limits.md#the-gtes-register-limits)). Its texture
page and CLUT rows are byte-identical to retail's. With the limits applied under PSX mode the
state scores `.907` (`.822` before).

### Text balloon

A text balloon (`4C E1`) and the place-name banner, which the MAN loader raises through the same
handler `FUN_801DA7F0`, last under two seconds. A capture shortly after a door still shows the
banner, but a card load never raises it, because the loader's flag `2` is already clear in the
save.

The seed reads the balloon that the displayed frame drew (`retail_balloon`): the live node's timer
`+0x54`, taken back by three handler increments (two passes, and the displayed pass's own, because
the handler draws with the timer before it adds the frame step). If the newest balloon was still
in its one-pass startup there, the displayed one is the predecessor that its first pass killed.
That node has been unlinked, so it is found by its handler word in the actor pool, and taken only
if there is a single killed node of the same script bank with a timer short of its total.
`kor4_field_route_walk` has `Elevator 7F` at `5` and shows the killed `Sol Dayschool` at `75`.

The balloon replaces the field's on the capture frame (`LEGAIA_SEAT_BALLOON`, `none` for a frame
that drew none). It is measured there as the spawner measures before the first draw, because an
unmeasured balloon draws its window without its line. The window is widget record `3`, the class-0
marble frame, not the dialog box's gradient ([place-names](../../formats/place-names.md)). With it
`kor3_field_route_walk`, which had no `Sol Broadway`, scores `.988` and `kor4_field_route_walk`
`.984`.

### Incense notice

A field state whose armed entry context `_DAT_8007B450` is the field overlay's notice record
`0x801F2278` passes `LEGAIA_SEAT_INCENSE_NOTICE=1`, which raises the Incense wear-off notice at
seeding, because the walk tick that raised it ran before the capture. Its window is also style
`3`, the class-0 frame.

## VRAM scrollers and flipbooks

### Scrollers

A mode-4 VRAM scroller rotates the rows or columns of a texture rect, and its position depends on
the time since the entry. The state's live scroller rects (`+0x5A = 4`, rect `+0xD0..+0xD6`,
`retail_scroll_rects`) are passed with the texels that retail's VRAM holds there, through a
`LEGAIA_SEAT_VRAM_RECTS` file, and written over the engine's after every field VRAM pass
(`AmbientFxState::vram_rect_seed`). `korout`'s cloud sea under `sol_to_karisto_worldmap` is an
example.

A scroller's countdown `+0xC6` falls by `step` a tick and reloads to its period `+0xC4`, so it
fires every `period / step + 1` ticks. The rotations that it fired over the last two game frames
are undone (`scroll_fires_within`, `unrotate_rect`). `jouine`'s two flesh columns, period `2` on a
step-`3` frame, fire every tick.

The step used is the one that the two displayed passes ran at (`scroll_lag_step`) and
not the one derived from the history. A history of clamped entries (`0x2BC` in all
sixteen) gives step `3` from its largest entry, but each pass behind a clamp ran at
step `4` (`pass_steps`, confirmed by the older table's floor or the
pacer's step bytes, `display_pass_steps`). Burning Attack's fire tunnel, PROT 0903's row scroller
on `(504, 112, 8, 128)` at `dy 1`, therefore goes back eight rows and not six:
`gimard_burning_attack` scores `.9998`, against `.7002` with the history's step, and the scrollers of
`cort_mystic_circle_mid_cast` (the shield sphere), Big Wave, Doomsday and Genocidal
Cannon lose part of their difference the same way. If the two passes had different
steps, the history's step is used.

Three cases need more care:

- **Two parts on one rect.** Each part rolls the rect, so every part's rolls are undone
  (`keikoku`'s mist has two on `(576, 0, 32, 256)`).
- **Queued rolls.** A roll that the GPU has not drawn is not in the VRAM. A scroller's
  `StoreImage`, `MoveImage` and `LoadImage` wait in libgpu's queue behind the table being drawn: a
  ring of 64 `0x60`-byte entries at `0x801C9590`, written at `0x80078E58` and drained from
  `0x80078E5C` (`FUN_8005A1C0`). `queued_scroll` reads them. `keikoku_chest_open` has both
  parts' six commands there, and `keikoku_chest_pre`, a pass later in the same period,
  none. Each state's own ordering table, drawn with the mist at that phase, agrees with
  its still on `.999` of the pixels.

- **A change of rate inside the lag.** The frame before the change rolled at the old rates. The
  dance hall's top drum, the scroller on `(640, 0, 8, 256)`, alternates `dy 2` and `dy 0` two
  ticks each (op `0x1E` then a `09 4` wait, `32` units at `24` a tick), and the scroll rolls on
  the tick its op runs. A state taken on the tick of the change (the wait `+0x54` still at its set
  value) has one lag tick at the new rates and one at the other pair (`scroll_ticks_before_set`,
  `scroll_previous_rates`, which walks the program from the wait round to it again and keeps the
  rates of the wait before). `koin3`'s drum runs the same loop with each change behind a branch on
  flag `0x4F3` (`2F 14` / `2F 13`). With the flag down the loop only sets its wait again, at
  `dy 2`, so both lag ticks rolled. The marquee of the points-box still was six rows
  off as long as the dance hall's other rate was used for it. With the current rates
  used for both ticks, the drum was one roll off on four of the five retail dance
  states. With the correction, `minigame_dance_retail_ready` scores `.991` (from
  `.981`), `_judged` `.988` (from `.971`) and `_go_in` `.993` (from `.992`). No other state
  in the library has such a program on such a tick.

### Flipbooks

A flipbook is a part that runs a loop of `MoveImage` copies (op `0x40`) and waits. Its target
rect is passed in the same file (`retail_flipbook_rects`). The displayed frame sampled the last
copy that its own pass made, two ticks before the RAM's, and that copy's source is still in VRAM.
`koin3` turns six frames onto `(704, 256)`, one a pass.

### Flipbook sheets

A torch or a brazier is a sprite-arm sheet whose record changes its texture cell
(`+0xA8..+0xAE`) with op `0x24` between waits, in an endless loop. `dolk2`'s torches
advance one cell a pass along two rows of eight. The sprite-arm seat
(`LEGAIA_SEAT_SPRITE_ARMS`) has the cell the
displayed pass drew: `sheet_cell` replays the record on the engine's move VM until it
reaches the state of the RAM's program (the PC `+0x70`, the loop registers
`+0x88..+0x8E` and the cell), then goes back two passes. `dolk2_room_93_81`, with five
torches in view, scores
`.9999` from `.9883`. A record that draws a random number is not replayed; its sheet keeps the engine's cell.

### The CLUT walk

The water and shimmer palettes are copied 16x1 by the CLUT-walk actors (`FUN_8001ADA4` case
`0xB`, [world-map ground
texturing](../../subsystems/world-map/ground-texturing.md#water-and-clut-animation)).
Which strip frame a cell shows depends on the time since the scene's entry. The same
file passes each
cell as the displayed frame sampled it (`retail_clut_walk_rects`): the actor's accumulator
`+0x68` and next frame `+0x6E` are run back two ticks by the walker's own rule (a tick that left
the accumulator at zero fired and stepped the frame; any other took one frame step off it), and
the frame that state had copied last is read from its source strip.
`map02_field_door_hop`'s ocean cell `(0, 506)` has frame `3` in the RAM and frame `2`
on screen. The still scores `.9950` with the seat and `.9480` without.

### VRAM left by the scenes before

The GPU's memory is not cleared by a scene load, and a scene may use data in it that is
not in its own files. The ending's `town0e` paints two ground cells through a
palette at `(0, 502)` that `jouind` loaded. In play the port carries those words
over (`Vram::carry_unwritten`, `WorldToggles::field_vram_carry`), but the image
child's scene is its first, over the title's VRAM alone. It therefore takes the state's own VRAM as the
memory it enters over (`LEGAIA_SEAT_ENTRY_VRAM`, applied by
`apply_entry_vram_seed`), under the same rule as in play: a rect that the scene's files
name keeps the port's upload, so a missing or wrong upload still shows.

## Vertex-morph envelopes

### Envelopes armed by op `0x4B`

A VDF vertex-morph envelope blends a mesh between shapes over time
([field-ambient-fx](../../subsystems/field-ambient-fx.md#the-vdf-vertex-morph-chain)). Every
field-actor-ticked node with its envelope bit set (`+0x10 & 0x1000`) and armed lanes
(`+0x6C`) is
passed as `LEGAIA_SEAT_MORPHS`: lane weights `+0xA0 + i*2`, done mask `+0x7C`, control word
`+0x62` (`retail_morphs`). It is written over the matching morph that the engine armed itself
(`World::seed_field_morph`, matched by flat index). Each lane goes with its VDF sub-entry and its
two velocities, so an envelope whose record has already finished is armed from the state's own
words rather than left out.

Each lane's weight is taken back along its own ramp (`rewind_morph_weights`): the `+0xB8`
up-velocity while it has not peaked, the `+0xC8` down-velocity while it falls, times the frame
step.

- `town01`'s shoreline objects (`P0[7]` and its siblings, `4B 03 ..`) run a tide whose
  lanes move the sea up the beach and back. `town01_tetsu_topic_prompt` shows sand
  where the engine, after its settle window, had the surf.
- `jouine`'s flesh wall (`cort_evolved_pre_battle`) rises `51` / `81` per vsync. With the RAM's
  weights it was drawn six vsyncs more swollen than the displayed frame.

### Morph-weight actors (`4C D8`)

These are taken back one step further (`retail_morph_weights`, `LEGAIA_SEAT_MORPH_WEIGHTS`). Their
handler `FUN_8002174C` blends the mesh at `+0x6E` (`lh a3,0x6e(s4)` at `0x80021838`) before it
steps the ramp (`0x80021880..0x8002190C`), so the mesh that a frame draws is one step behind the
live word, and the displayed frame is three steps behind the RAM's weight. The engine uses
the same order in the desktop and browser versions: the blend reads the weight that the
last tick started from
(`MorphWeightActor::posed`). Without both, `jagaroom_field_door_hop`'s six flesh-wall actors drew
the walls one step swollen; with them the still is `51` pixels off retail's.

## Walkers, the player and placed objects' clips

### Ambient walkers

An ambient walker is a placement that the [facing channel](channels.md#the-facing-channel) counts
as `ambient`. Its position and heading come from its `rand()` picks since the entry, so the
state's are copied (heading `+0x26`, `retail_walkers`, `LEGAIA_SEAT_WALKERS`,
`World::seed_ambient_walker`), with the motion channel.

The tick iterator `FUN_8002519C` copies `+0x14` to `+0x1C` and `+0x18` to `+0x20` before each
node's tick (`0x800251D4..0x800251F0`), so that pair is the walker's position when the RAM's tick
began. The displayed position is two game frames older than `+0x14` / `+0x18`, so the seat steps
back twice by that one tick's move (`walker_displayed_seat`); a still walker keeps its place.
`rikuroa_pre_caruban`'s Caruban walks `+32` Z a tick: at the RAM's `9792` it was drawn about eight
pixels right of retail's frame, which shows `9728`.

A walker that is turning with op `0x04` turns a step every tick, so its heading is taken back too
(`displayed_ramp_heading`). The ramp's step `arc / remaining` truncates, and two headings a unit
apart can step onto the same one, so the steps cannot be undone from `+0x26`. The seat
replays the turn from its start instead. The op before it is also a turn, whose last
tick stores its compass entry unchanged, and the cursor `+0x8B` counts the steps since.
If the displayed pass is older than the current turn, it is that many steps before the
end of the previous one. The replay of the current turn has to end on the RAM's
`+0x26`; otherwise the seat keeps the RAM's word. The `actor` rows of a sidecar are
used instead of this calculation when they exist
([the sidecar](seeding.md#the-displayed-frames-sidecar)); on the recaptured
`conc3_ceremony_mist_monsters_displayed` the two agree. The seat also covers the stream
of a placed object, whose heading the case-5 draw composes ([motion
VM](../../subsystems/motion-vm.md#placed-objects-turn-on-their-streams)).

An op-`0x18` wander that was turning at the capture is taken back the same way
(`displayed_wander_heading`): it
turns `0x1000 >> (bits + 2)` a tick along the shorter arc to the cardinal in `+0x86` bits `12..13`.
`izumi_hunters_field`'s hunter has `3968` on his way to `0`, and the frame shows him at `3712`.

Example: `conc3`'s Mist ring (record `18`) runs `04 04 0C` / `04 00 0C`, and
`conc3_ceremony_mist_monsters_displayed` has it four steps from `0x800` toward `0`, at
`2728`. The displayed pass drew `2388`. With the RAM's word the ring's eight faces were
one face over, and its mist texture moved with them.

A walker's clip also depends on this earlier play. Its stream requests the walk move at the
head of a leg and
the stand move at its end (`FUN_80038158` writes `+0x5C`, the consumer `FUN_800204F8` binds it),
so the image child's own stream can be in the middle of a leg while retail's waits. The
[clip
seat](#clips) does not change a clip that the engine chose. For a walker this kept the
engine's walk clip where retail's figure was standing: `izumi_arrival_revisit`'s
hunters (flats `7` and `11`)
have the stand clip `1` in the RAM and were drawn with the walk clip `2`. A placement whose
motion stream walks therefore gets the state's clip before the cursor is set
(`World::seed_ambient_walker_clip`, bound from the slot's bank in the same way as when a cue changes the clip;
`LEGAIA_DIAG_NO_WALKER_CLIP=1` keeps the engine's). `izumi_arrival_revisit` scores `.9994`
from `.9893`, `izumi_hunters_field` `.9944` from `.9891` and `doman_field_card_boot` `.9998`
from `.9954`.

If a script keeps a placement facing a walker, the placement's heading is copied as
well (`walker_watchers`), because it also depends on the walker's `rand()` history.
`geremi` runs `CC 35 85 00 00 37` on every pass,
which turns the woman with the plant pot (flat `53`) toward the neighbour who wanders beside her
(flat `55`). Her node keeps the op's pointer at `+0x94`. The value is copied only while
the RAM's `+0x26` equals that bearing.

The headless half places the same walkers, including ones with the player engaged, at the resume
tick before a talk starts, because the talk turns a placement to the bearing from its own
position. `town01_npc16_dialogue_first_page`'s `P1[16]` had wandered off its `4C 51` tile before
the press.

### Other moving actors

- **Placements in motion.** Any other placement that is moving in the RAM (`+0x14` /
  `+0x18` off
  `+0x1C` / `+0x20`) takes the same step back in the image child, through `LEGAIA_SEAT_PLACEMENTS`
  after the scripted seats (`retail_displayed_movers`). `credits_edstati3_fullscreen_pcsx`'s
  departing train moves `-8` X a frame and was drawn a pixel left of the capture.
- **Overworld bodies on a stream.** Zora's Floating Castle and the Karisto cart are
  moved by a motion stream at a height set by a script (`+0x10 & 0x20000080`). Their
  position depends on the time since the scene was entered, and a load does not replay
  that time. `retail_overworld_movers` lists them on a kingdom map, both while they
  move and while they rest between steps, and the image child copies their positions
  and clip cursors. The seat also writes the height (`World::seed_placement_seat`): the
  height arm skips a body outside the cull box, and the copied position can bring one
  inside it on the frame that is drawn. Every other overworld body keeps the engine's
  own position.
- **A player moved by a script** is also taken back (`retail_carried_player_seat`,
  `LEGAIA_SEAT_CARRIED_PLAYER`, `World::seed_carried_player_seat`). This applies when
  its node is engaged (`+0x10 & 0x80000`) and has moved since the start of the tick, on
  a field map or a kingdom map. A displayed-frame sidecar gives the position and the
  clip that the pass itself read. A player walked with the pad is not engaged and has
  [its
  own rewind](seeding.md#a-walking-player). `rugi_p2_72_flyin_crossing` flies Vahn `32` a
  frame through a slab at which he is clipped while his `+0x42` is set. In the RAM he is
  `64` past its edge and completely visible. On the displayed frame he is at the edge with
  only his head through.

### Clips

**The player.** The seed puts the player on idle, but a capture with the pad held has the run clip
mid-stride (`+0x5C = 3`). The player's node ticks through its own handler, so the object list
below does not include it. Its party-bank clip word and cursor (`retail_player_clip`, with the
`+0x10` bit `0x01000000` naming the bank) are taken back by the lag and set on the capture frame
(`LEGAIA_SEAT_PLAYER_CLIP`, `World::seed_player_clip`). `dohaty_field_card_walk`,
`jou_field_card_walk` and `kor4_field_route_walk` then read `1.000`.

**Placed objects.** The frame of a door's swing depends on when it was touched:
`door_warp_rim_elm_to_mei_house` and `mei_house_door_pcsx` are in a doorway that the player has
just pushed open, and a seeded player never touched the door. Every field-actor-ticked node with a
clip bound passes its record `+0x50`, clip `+0x5C`, cursor `+0x68`, control word `+0x62` and step
`+0x6A` (`retail_object_clips`, `LEGAIA_SEAT_OBJECT_CLIPS`), and they are written over the
matching prop's own (`World::seed_object_prop_clip`). A prop that is on another clip in the
engine is not changed, so the seed never changes a clip that the engine's own spawn or
script chose. A
placement's actor takes the same word on the per-slot cursor that its record's `A2 <id> <clip>`
bound (the channel whose script id is the record).

**Taking a cursor back.** The lag is `clip step * frame step * 2` (`clip_display_lag_units`),
because the anim tick `FUN_800204F8` multiplies its step by `DAT_1F800393` before adding it
(`mult a0,v0` at `0x80020660` / `0x80020680`). `rewind_clip_cursor` wraps a loop and clamps a
one-shot. In `nivora_cutscene_delilas_intro` Noa loops clip `45` while her line is up, from the
scene bank's record `44` (byte-identical to the clip that retail's `+0x4C` points at),
and the state has cursor `48` on a step-`2` frame. The clip has the blend gate with
divisor `4`, a
step of `4`, so the displayed cursor is `48 - 4 * 2 * 2 = 32`, where her arms hang
down. Taken back by the step alone (`40`) they were half raised and the frame scored
`0.973`; at `32` it scores `0.995`.

**A finished one-shot** is not taken back: its cursor is on the limit (`frames * 16 - 1`, or `0`
reversed) with the end latch `0x100` up. The tick clears the latch and sets it again on
every pass that finds the cursor there, so the state does not show how long ago the swing
ended, and a one-shot stays at that limit on every later tick. `mei_house_door_pcsx`'s door
(`town01` record 1,
clip 1, `479` of a 30-frame clip) shows the door in its end pose; with the cursor taken
back it was drawn four frames short.

## Ending vignettes and the credit crawl

### Photo panel

A vignette record grabs the drawn frame into `(512, 0)` (`43 12`) and shows it through the image
panel (`43 13`, shrunk to a corner by `43 14`). A capture is usually taken in the credits
record that runs after it (`ending_panel_corner` is in record 13), so the seed, which
resumes the running
record, never spawns the panel. The state's live panel widget (`retail_panel`, handler
`FUN_801F849C`) is therefore installed on the capture frame (`LEGAIA_SEAT_PANEL`), and the texels
it samples are passed in the `LEGAIA_SEAT_VRAM_RECTS` file beside the scroller rects.

- **Tween.** The clock `+0x9C` gains the frame step each frame and the five channels are linear
  (`FUN_801DE4C8` mode `1`, `0x801F84EC..0x801F8650`), so the lag is taken off the clock, and a
  clock below `0` gives the start rect (`rewind_panel`). A PCSX-Redux film of `edson` `P2[0]`'s
  shrink (`43 14 A4 00 70 00 00 07 40 00`, step `3`) puts the displayed left edge on the RAM clock
  less `6` at every frame. `credits_edson_fullscreen_pcsx` has clock `6`, while the
  display still shows the whole grab. With the RAM's clock the panel was `15` px too
  far in.
- **Second page.** Its rect runs to the far edge that its quad reaches, not the image's. The
  handler starts that quad at `u + 0x100 + 0xE` and ends it at `u + w0 + 0x10`
  (`0x801F8838..0x801F88B0`), sixteen texels past the `320`-wide grab, and the `43 12` split
  copies source `+0xF0` for `0x60` columns to cover them. When the seed was cut at the
  image's width, the panel's right edge showed old engine data.

### Credit lines

The crawl's lines, the credit names beside a vignette's panel, are the sprite widget
`FUN_801F7A9C` (`43 10`). A state that has one passes every live widget's fields
(`retail_sprite_seats`, `LEGAIA_SEAT_SPRITES`): position `+0x14 / +0x16`, tween start
`+0x3C / +0x3E`, clock `+0x9C`, colours. A tween in flight has its clock taken back by the lag,
and the engine's widget computes its place from it (`displayed_sprite_seats`).
`credits_edlast_casting_pcsx`'s `Casting` line has `+0x16 = 100` at clock `432` of its
`832`-frame climb from `208`, and on the frame its glyphs are a row lower, where the climb was at clock `428`.
If the two sides have different numbers of live widgets, the child advances its own by the
record's RAM wait less its context's (`LEGAIA_SEAT_SPRITE_WAIT`).

A `SPRT` samples texel `u + i` at pixel `x + i`, so the widget's quad ends on `u + w`, and a
`256`-wide crawl line ends on texel `255` with that column drawn as its own quad
(`screen_fx::frame`, `sprt_spans`). When the quad ended on `u + w - 1`, every name was
a pixel too far right and down from the second column and row on. The crawl had also
run two frames past the displayed one, and on `edlast` that hid the error. With both
fixed the vignette panels' credit names score `1`
(`credits_edson_panel_pcsx` from `.971`, `credits_edstati3_panel_pcsx` `.988`,
`credits_edteien_panel_pcsx` `.991`).

## Grades, attached lights and rolled parts

### Scene grade

A grade set by op `0x34` depends on the record that ran it. `urudre1`'s entry script grades
`(48, 48, 0)` or `(0, 16, 24)` on `0x146` / `0x22E` and spawns the dream opening `P2[0]` only
while `0x3F5` is set, clearing it; `P2[0]` grades `(0, 16, 24)` over it. A state taken after
`P2[0]` ended would reload into the entry script's grade.

The live tween that `_DAT_8007B62C` names is passed as `LEGAIA_SEAT_GRADE` (`FUN_801DDC20`'s
fields: `from` `+0xB8`, `to` `+0xBE`, delay `+0xC4`, hold `+0xC6`, clock `+0xC8`, duration
`+0xD4`, blend `+0xD2`, kind `+0xD6`), with its clock taken back by the lag. It is set on the
capture frame where the engine's held target differs (`retail_scene_grade`,
`World::seat_held_scene_grade`; `urudre1_house_free` image `.996`). A grade that the replay
set itself keeps its own clock. When the clock was overwritten too, four states whose tween
had just finished scored lower
(`minigame_dance_pcsx` by `.044`).

### Attached lights

An op `34 1x` light (`FUN_801E4470`,
[script-vm](../../subsystems/script-vm/opcodes-effects-music.md#0x34-sub-1-is-an-attached-light))
steps its keyframe script by the frame step once a drawn frame, so its phase depends on the
time since the op `34 1x` / `34 2x` that started it. The replay advances its dialogue
more quickly than the player in the retail recording did: `dream`'s cutscene record
restarts the light on flat `8` before a box of
text, and at the gate the engine's keyframe clock was `20` and `dream_noa_lights`' was
`42`.

Each live light is passed as `LEGAIA_SEAT_LIGHTS` (`retail_attached_lights`): its parent's flat
index, offset `+0x16`, extents `+0x3C` / `+0x3E`, colours `+0x74` / `+0x88`, blend `+0x5A`, the
script that `+0x94` points at, the cursor `+0x9E` and clock `+0x9C`, and the from-values that
`FUN_801E3E00` takes on a keyframe's first frame. It is set on the engine's light of the same
parent and interpolated the lag back (`World::seat_attached_light`). A light that the engine never
spawned stays missing.

If the lag ends on the keyframe's first frame, or on the snap the frame before it, the light takes
its from-values, because that frame captured them and drew the light unchanged.
`juui1_vortex_tunnel`'s glow over Noa fades from green `0x49` to nothing over `67` frames, clock
`9` at step `3`, so the RAM's `0x43` is two passes newer than the displayed frame,
which still draws `0x49`. With the seat `dream_noa_lights`, `dream_noa_name_dialog` and
`dream_noa_desperate_dialog` read `1.000`.

### Placement tints

Field-VM `4C 81` fades a placement's draw tint, the far colour `+0x74` and its `IR0` `+0x78`,
on a ramp-pool slot (`FUN_8003C5F0`, kind `3` for the colour and `2` for the blend).
The fade's phase depends on the time since the op, and the replay reaches the op at
another time. The tick subtracts the frame step from the slot's `remaining` and stores
the lerp of its endpoints. The displayed pass's word is therefore the same lerp `lag *
step` further from the end, limited to the slot's `start`; `retail_object_tilts` uses
the same rule. Every actor is passed with both words (`retail_actor_tints`,
`LEGAIA_SEAT_TINTS`). A tint that no slot is changing is passed as it is in the RAM.
The words are set on the capture frame (`World::seed_actor_tint`) and the engine's
tween is dropped. The replay does not reproduce a tint left by a record that has
already ended: `conc3_mist_night_free_displayed`'s figure keeps one.

Example: `conc3_ceremony_mist_pillar_displayed`'s figure in the basin (flat `64`) fades out of a
white cue, `0x400 -> 0` over `60` with `8` left. The RAM has `136`; the displayed pass drew
`273` on the state's step-`4` passes. Without the seat the figure was drawn a 5-bit
step darker than retail's on most of its pixels.

A motion stream's op `0x0C` fades the blend on a slot of kind `4`. Where a looping stream installs
its next fade inside the lag, the new fade takes the old one's slot, so the fade before it is read
from the stream (`stream_fade_before`). `bubu1`'s window light pulses `0 -> 0x300 -> 0`, `6` vsyncs
each way: a state saved on the pass where the fade reverses has `768`, and its frame drew `256`.

### Turned heads and ended tweens

Op `4C 45` turns one object of a posed actor, usually the head, by the angles `+0x94 / +0x96 /
+0x98` of its model list (`FUN_8001B964`, `0x8001BB40..0x8001BB88`), each through a slot of the ramp
pool `0x801C66A0`. An angle still turning is taken back on its slot's own line
(`displayed_ramp_word`). Two cases need more than the live slot:

- **A ramp that replaced another.** A slot installed inside the lag started from the value
  the older
  ramp had reached, and the older slot's words are still in the pool. The screen shows the older
  ramp (`replaced_ramp_word`; `koin3_disco_king_talk_open`, `0` to `300` over `14`, cut at `258`).
- **A ramp that has run out.** A freed slot keeps its endpoints but not the time at which
  it ended. For a motion stream's tween (ops `0x15` / `0x16`) that time follows from the
  `0x05` wait after it, whose count `+0x8B` started on
  the install's pass (`ended_stream_tween`; `juui1_vortex_noa_close`'s rolls drew `66` and `132`,
  the RAM has `60` and `120`). A head's turn has no such count, so the actor keeps the
  replay's own ramp (`vozz_tree_closeup_noa_vahn`).

### Headings turned inside the lag

A placement's heading has no history in the RAM. If the gate is on an op that controls
another actor (`ScriptGate::waits_on_another_actor`) and the replay ends at the same place
and heading as the RAM, the replay's own pose two passes earlier is the displayed one, and
the child draws that
(`conc3_mist_night_free`, whose Gala turns `0x133` a pass: `.9993` from `.9917`). This is
not possible for the player: `koin1_field_route_walk` keeps the RAM's heading, a pass after
the turn.

### Mesh parts placed by a roll

`juui1`'s vortex shards (stager record `0x3D0`, mesh `6`, two a spawn) each take a random roll
about the tunnel axis and a random colour word, so a child that ran the scene from its
entry drew the same number of shards in other places and colours. Every live part whose
stager record refers to a scene mesh
(`retail_mesh_parts`: `record[+0]` in `5..0x4000`) is passed with position and banks taken back by
the lag (`LEGAIA_SEAT_MESH_PARTS`). The engine's parts of the same record are set on them record
by record (position, banks, colour word and level), with a live part cloned if retail has
more and the surplus removed (`World::install_mesh_part_snapshot`). The six
`juui1_vortex_*` rows read `.995` and up.

- If the engine already has the same number of parts of a record, with the same colour
  words, they are not changed. `eddoman`'s rising record `0x3A0` is two passes ahead in the
  RAM, and a seat cost
  `credits_eddoman_fullscreen_pcsx` `.003`.
- A part spawned inside the lag is left out. A record whose program runs straight into one `WAIT`
  and its `HALT` shows each part's age in the wait `+0x54` (`8` a vsync), and a part that
  has run no longer than the lag is dropped (`spawned_inside_lag`). `rugi` `P2[72]`'s
  fly-in spawns a wind
  streak a frame (`WAIT 26`); the two newest in `rugi_p2_72_flyin_crossing` had run `4` and `8`
  vsyncs against a lag of `8`, and they drew two streaks across the floor that retail's frame does
  not show.

## Clear colour, curvature and the screen's timers

**Clear colour.** The draw environment's `r0 / g0 / b0` (`0x8007BF5D..5F`), which op `4C 13`
writes and the MAN loader zeroes, is written over the engine's on the capture frame
(`LEGAIA_SEAT_CLEAR`, `retail_clear_rgb`). `town01`'s entry loop sets cave brown inside its cliff
box on any pass on which the player is free, and the opening controls the player from the
install pass on. `rim_elm_zoom_intro`'s system context is therefore still parked on its
install-pass PC
(`+0x9F`), and the frame clears black. The seed's settle window ran the loop before the resume,
the engine cleared brown, and the semi-transparent sea (`(B + F) / 2`) blended into it.

**Overworld curvature.** Opening the map display rebuilds the curvature table under the running
frame's `OFY`, which lifts every bent overworld draw six rows until the next scene load
([renderer](../../subsystems/renderer/frame-setup.md#the-overworld-curvature-table-fun_800271a8)).
In `sebucus_overworld_resident` the player had opened the map: the table's entry `0` reads `-6`,
and a frame drawn from the fresh load was six rows under retail's. The entry is written over the
engine's offset on the capture frame (`LEGAIA_SEAT_CURVE_BIAS`, `retail_curve_bias`).

**Dialogue page mark.** The two-frame "press" icon at a waiting box's rim (`FUN_8002B994` kind 1)
changes every sixteen vsyncs from when the box first waited. The state's frame index and timer
(`0x801C6004` / `0x801C6014`), taken back by the lag, are set on the capture frame
(`LEGAIA_SEAT_PAGE_MARK`, `retail_page_mark`, `World::seat_page_mark_frame`).
In a state saved just after the press the box is no longer waiting, but the screen
still shows it waiting. The icon stopped changing when the wait ended, so its words are
used unchanged, unless a change falls inside the lag (`juui1_vortex_gala_box`).
The kind's state is global, so the Incense wear-off notice's painter (`FUN_801F1B64`,
whose marker call is `FUN_8002B994(1, 1, x + w - 0x10, y - 2)`) advances the same strip
when no page is waiting. A state with that notice armed uses the same seat
(`retail_mark_strip_frame`), and the
notice's mark draws it (`World::incense_notice_mark`). Like every call of the primitive, the mark
shows 15 texels over 16 pixels (`cursor_prim_texel_span`).

**Hand and triangle bob.** The hands and the pager triangles are drawn by the same primitive,
with timers at `0x801C6010 + kind*4` that count vsyncs since the cursor reached its current
position. A menu or
battle state passes the four timers, taken back by the lag (`LEGAIA_SEAT_CURSOR_TIMERS`,
`retail_cursor_timers`, `World::seat_pause_cursor_timers`). They cover the pause screens' hands,
the battle item and magic windows' hand and the prize exchange's list hand (`FUN_801D5DE0`, a
mode-`1` call on the browsed row). A field state takes them too, for the name entry's hands.

**Play counter.** The root window's play time is the word `0x80084570` over `60`, and the list
kernel's page triangles are drawn while `word & 0x18` is non-zero (`0x80032FC0`). A menu or battle
state passes the word taken back by the lag (`LEGAIA_SEAT_PLAY_CLOCK`, `retail_play_counter`), and
it is set on the capture frame (`World::seat_play_clock`).

## Remaining differences

The `cort_evolved_pre_battle` walls that still read differently do not come from a scroller. They
sample texture page `(512, 0)` through CLUT `(16, 502)` (the state's display list), outside both
`jouine` scroller rects (`x = 576`), and that CLUT cell has no live cycler on either side.
