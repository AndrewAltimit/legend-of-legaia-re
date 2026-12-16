# Seeding: timing and phase alignment

Part of the [retail comparison corpus](../retail-compare.md): the clocks and phases the seed holds or takes back so both halves score the same instant.

## Script counters, the random seed and the HUD countdown

**Timing.** Retail's frame is one instant; the engine's is a fixed tick
after entry. Two kinds of script history are held through the headless
warm-up instead of being run as game time: the field VM's script-counter
table (`0x801C6460`, `hold_slot_table`) and, on field and overworld
states, the BIOS `rand()` seed `0x80009010` (`hold_rand_seed`), so every
warm-up tick draws the value retail's next draw would. `map03`'s cart
clock (`P1[0]` `+0x248`) rolls `rand() & 0xFF` against `1` every frame
once its counter holds `240`, and `minigame_fishing_pcsx` is captured
with the counter there: a warm-up on a free-running stream rolled it,
spawned `P2[18]` and flew the cart back (`0x5A3`, `0x467` up, `0x466`
down) where retail had not rolled yet. The image child holds the counter
table the same way: the seed hands it over as `LEGAIA_SEAT_SLOT_TABLE`
(`field_seeds::slot_table_env`), and the window writes it back before
every tick up to its capture, so a timer the frame's scripts count towards
stands where retail's stood on both halves of the score. Ambient animation and water CLUT-walk phases cannot be
phase-aligned. The one phase the channel does align is the field
party HUD's idle countdown (`_DAT_801F348C`, `FUN_801D0D38`): the settle
window outlasts the `0x28`-frame near idle, while a card-load state is
typically caught two or three frames into it, so an unaligned stationary
seat draws a readout retail's frame is still most of a second short of.
The countdown is read off the state and handed to the child as
`LEGAIA_HUD_COUNTDOWN`; the window rearms the HUD until the countdown lands
on that value at the capture tick
(`world_map_panel_host::hud_phase_hold`). A state whose countdown has
expired (`0`) scores the readout on both sides. The overworld runs the same
HUD on its far idle (`0xA0` frames), longer than the run before the capture,
so there the running countdown is also clamped to what it may still hold
(`hud_countdown_cap`); without the clamp no overworld capture drew the
readout retail's frame shows.

## CLUT-cell cyclers

The palette the mode-3 CLUT-cell cyclers write is aligned too. A cycler
is a move-VM part (`FUN_80021DF4`, render mode `+0x5A = 3`) whose
`FUN_80019D50` rewrite of its captured rect reads only its adds
`+0x90/92/94`, its mode `+0x9E` and its white amount `+0x68`
([field-ambient-fx](../../subsystems/field-ambient-fx.md)); the state's live
parts are read off the actor lists (`retail_cell_fx`) and handed to the
child as `LEGAIA_SEAT_CLUT_FX`, which writes them over the matching rects'
own values (`AmbientFxState::cell_fx_seed`). The parts' move programs
still run - only the written cell is the captured one. `jouine`'s flesh
walls hue-cycle through green, and `cort_evolved_pre_battle` had scored
its walls by the luck of the phase.

A battle state hands the child its cyclers the same way, and the battle
VRAM pass writes a seed over the matching rect of a part the engine runs
(`World::apply_battle_vram_moves`), never ahead of one: a seed written
before the part's first armed tick would be re-captured as its source.
The evolved-Cort arena's flesh palette is one (record `0x80078760` on
CLUT `(32, 479)`, seated by PROT 0968's hand-back); unseeded, the
replay's phase drew the flesh near black where the capture's is dark
red.

Those adds are the newest frame's, or the next one's where the move
program re-keys them after the upload, and a strobe record re-keys them
every frame or two. The frame on screen is two frames older and its own
uploads are gone, so the seed derives its phase from the part itself
(`cell_fx_displayed_phase`). The part tick runs in a fixed order - drain
the wait `+0x54` by `frame step * 8`, integrate `(velocity * frame step * 8) >> 6`
into each add, upload, and only then enter the move VM, while the wait has
drained below zero - so the state carries enough to walk back two ticks:

- **Ticks since the last run.** A program parked on a `WAIT_SET v` holds
  `v << 3` on the tick it ran and `frame step * 8` less on each tick after
  (`cell_fx_idle_ticks`), and a run ending on `WAIT_SET v` follows the one
  before by `(v << 3) / (frame step * 8) + 1` ticks.
- **A program that sat out the lag.** No op ran inside it, so each add
  moved by its velocity alone (`cell_fx_displayed`): the RAM's less two
  integrations. The white amount `+0x68` steps back by its own rate unless
  it sits on its `0x100` clamp.
- **Runs inside the lag.** A loop body of the cycler ops alone - `0x2B`
  absolute adds, `0x2D` add, `0x2E` velocities, `0x09` waits, inside a
  never-retiring `0x18` / `0x1A` loop - is undone run by run
  (`cycler_displayed_adds`): an add subtracted, a velocity or an absolute
  set restored from the program's previous op of the kind (a set only on a
  channel no velocity moves), each tick's integration undone with the
  velocity in force on it. Two extension ops are read too
  (`cycler_displayed_adds_flagged`): `0x2F 0x1E`, which adds to one of the
  program's own later operands, is undone on a copy of the program words, so
  a set restores the operand its last run read; and `0x2F 0x13` / `0x14`,
  the system-flag branches, are a no-op when the state's flag
  (`0x80085758`, `FUN_8003CE64`) falls through.
  `koin3`'s laser cell `(32, 507, 48, 1)` runs `2F 1E 1 0x60, 2B h 0 0,
  09 1, 2B 0 0 -256, 09 1, 2F 13 0x4F3 -6`: the hue steps `0x60` a pass
  and the cell goes black between. The RAM and the older buffer both hold
  a black tick, while the frame on screen is lit at the hue one step below
  the record's.

A cycler that follows another is read off its leader (`slot_cell_displayed`).
The leader saves its adds into an actor slot on every run (`2F 27 slot`,
`0x801D42A8`), and a follower's loop loads them back with its own S and V
scales (`2F 28 slot sy sz`, `0x801D42D8`), an optional `2D` and a `09 0`
wait. The follower copies the leader's run of its own pass when it ticks
after the leader, the run before when it ticks ahead of it. `koin3`'s hall
walls `(128, 508)` carry a quarter of the leader `(16, 507)`'s strobe: V `-13`
in the RAM of `koin3_disco_king_points_box`, `-50` on its screen.

A cycler neither rule reads (any other `0x2F` op, a branch its flag takes,
a counted loop) falls
back on the nearest record left: the cells as the frame **after** the
displayed one uploaded them (`retail_older_buffer_cell_rects`, in the
`LEGAIA_SEAT_VRAM_RECTS` file, written after the engine's cycler output).
`FUN_80019D50` builds each repacked row as a `[x, y, w, h]` block at the
packet cursor `*(0x1F8003A0)` (`0x80019DA0..0x80019DD4`) and `LoadImage`s
it from there (`0x8001A004..0x8001A030`), so each of the two frames a state
holds keeps its uploads in its own packet buffer (`DAT_8007B728[gp+0x434]`
for the newest, which VRAM matches, the other for the one before). It is
one frame off by construction. `LEGAIA_RC_CELL_PHASE=off` seeds the RAM's
adds and that record for every cycler, the comparison arm.
A program with counted loops (`0x18 n .. 0x19` inside the never-retiring
`0x1A`) whose counts or waits `2F 05` draws from `rand()` is walked back along
its executed path instead (`cycler_traced_adds`): the part's loop registers
(`+0x88` / `+0x8C`, `+0x8A` / `+0x8E`, the open's PC and the count left) say
whether a body start was reached from its close or its open, and a word
`2F 05` wrote is unknown only before the op that wrote it.
`koin1b_field_route_walk`'s lamp cells `(144..176, 507)` read that way
(`4128` pixels off on the older buffer's cells, `29` walked). Swapping the
fallback cells for VRAM's newest upload instead moved `kor3_field_route_walk`
and `minigame_dance_retail_dancing` the wrong way, and swapping every
cycler's for VRAM's dropped the dance hall states by thousands of pixels: the
older buffer stays the fallback.

No single buffer is right for every cycler, and the derivation is why.
`koin1`'s spotlight cones (`casino_ticket_counter*`, cell `(16, 507)`) ride
a triangle wave two ticks a side
([field-ambient-fx](../../subsystems/field-ambient-fx.md#the-clut-cell-hsv-cycler-the-pulsating-flesh)):
the newest upload is `v = -12`, the older buffer's `-18`, and the displayed
framebuffer, two ticks back, is back at `-12` - the walk undoes tick `N`
(`+6`), the `+2` velocity run, and tick `N - 1` (`-6`). Seeding VRAM's
newest cells for every cycler lifted the casino but dropped
`minigame_dance_pcsx` (`0.834` to `0.814`), whose strobes and fades are on
other phases. Derived per cycler, the casino reads `0.991` / `0.992` to
`0.997` / `0.996`, the dance hall `0.847`, `baka_fighter_entry_pretransition`
`0.975` to `0.988` (its hue rows sit out long waits), and the retail
`rugi_field_card_boot` `1.000`; no field state with a cycler
drops. The casino, dance and Baka states run on a patched disc, so they
confirm the harness rule and nothing in the engine.

`minigame_dance_pcsx` measures all three. Its newest buffer holds the fade
push at grey `170`, the older one at `141` with the cycler rows right
behind it, and the displayed framebuffer reads `28` greys (one `3`-vsync
step of the fade) brighter than the other framebuffer, which the older
buffer's ordering table draws: the push on screen is `113`. The newest
frame's cells are black at the spotlight cones' CLUT `(32, 507)` where the
older frame's are lit. Of its 21 cyclers, 13 reproduce the newest upload
from the RAM's adds through the engine's kernel; the other eight reproduce
neither buffer's from them - a re-key after the upload, or a kernel
difference this measurement does not separate.

## The fog pool

The fog pool is a clock of the same kind. Where its sheets have drifted to and how old they
are is the `rand()` stream's history since the entry, which no seed
replays; the image child installs the state's own live records (pool
`_DAT_8007B7E0`, `retail_fog`, `LEGAIA_SEAT_FOG`) on the frame it
captures (`FogPool::install_snapshot`), and the frame's render step ages,
drifts and draws them as retail's did. The tick has stepped the engine's
own pool by then, so the frame's fog draw installs the records and re-runs
that step over them (`BootSession::seat_field_fog`). With the records installed, the
overworld mist of `field_walled_collision_pin` matches retail's frame to
within the metric's noise - the sheet renderer is exact, and the spread
was only where the pool had put its sheets. The headless seed keeps its
own pool: its spawns draw the stream the battle half aligns on.

Both are taken back to the displayed table. The child's step draws each record
from where it stood before the step, so `retail_fog` rewinds age and drift by
exactly the passes between the state's pool and the frame on screen: the table
still in the state's RAM sits one pass behind the pool on a PCSX-Redux state
and two on a Mednafen one (`FOG_TABLE_PASSES`; rolled back that far, the
integer fog kernel reproduces that table's packets corner for corner and no
other roll-back comes close, `fog_table_passes_capture_disc`), and the frame on
screen is the table before it. The seat had rewound three passes on both,
one too many on a PCSX-Redux state saved ahead of its frame's walk. A state
saved after the walk holds a pass more: the pacer `FUN_80016B6C` puts the
display on the page the previous `DrawOTag` drew and then draws the frame's
table into the other (`PutDispEnv` at `0x80017230`, `DrawOTag` at
`0x80017288`), so the screen is the table two frame ends back whenever the
save fell, and the table the CPU is building (scratchpad `0x1F8003F4`,
`retail_frame_table`) says which case it is: holding fog sheets, the walk
has run and the screen stands three passes back; holding none, two
(`retail_fog_displayed`). `nilboa2_field_door_hop` is the first kind - its
RAM holds both tables, the pool rolled back one and two passes, its back
page rasterises the second and its displayed page is the pool three back -
and reads `.999` (from `.997`); `concnow_field_door_hop` reads `1.000`.
A sheet the newest table draws over a primitive the screen does not is
this lag, not a draw-order law: `nilboa2`'s sheet over the cliff triangle
stands one pass newer than the displayed page. And a sheet stands against the camera's eased vertical offset
`_DAT_8007BCAC` (`FUN_8003F3FC` at `0x8003F448`), a clock of the footing the
player walked, which the child seats beside them (`LEGAIA_SEAT_FOG_OFFSET`).
`concnow_field_door_hop`'s word reads `163` to the engine's `233`: every sheet
stood about `70` units high, and seated the frame reads `.996` from `.887`.

The rewind takes a record's age back by more than its rate where the walk aged
it more: inside the player's box (`+-0x180` in `x`, `+-0x80` in `y` and `z`
round the player actor `0x8007C364`'s `+0x14..+0x18`) a pass ages it twice its
rate, and five times with a D-pad bit of the held word `0x8007B850` up
(`0x8003F64C..0x8003F710`). The test reads the record's position before that
pass's drift, so the rewind takes the drift off first; the player and the pad
are the state's, taken to stand through the passes. Rewound by its rate alone,
each sheet round the player stood a pass or two older than retail's, and older
is brighter and wider while a sheet fades in: `ending_vignette_rimelm_walkaway`
drew the mist band round Vahn one 5-bit step high on every channel. With the
box rewound it reads `.9936`, `stone_field_route_walk` `.9998` and
`teien_field_run` `.9999`.

## Sprite-arm sheets

The ambient tree's draw-kind-4 sprite-arm sheets are the same case: an
emitter re-seats itself at a random point and yaw before each spawn
(`garmel`'s cave mist, [field-ambient-fx](../../subsystems/field-ambient-fx.md#a-spawned-sheet-drifts-along-its-spawners-yaw)),
so the population matches retail's and the placement never does. The
image child takes the state's live sheets (`retail_sprite_arms`: part tick
`FUN_80021DF4`, `+0x56 == 4`, the sprite-arm bit `+0x9E & 0x4000`, keyed by their stager
record `+0x48` less the bundle base `_DAT_8007B8D0`) as
`LEGAIA_SEAT_SPRITE_ARMS` and seats the engine's sheets of the same
record on them on the capture frame (`World::install_sprite_arm_snapshot`):
position, rotation banks, render scale, far colour and depth-cue level,
and for a keyframe-pose node (`+0x5A == 6`, `map01`'s ridge bank) the
packed clip entries of its `+0x4C` block, seated as both keyframes of every
part so the mode-6 tail packs them back unchanged. An emitter that picks
each sheet's record at random can leave the engine holding none of a record
retail holds: `kor`'s steam emitter (stager record `0xEEC`) re-seats every
96 frames and spawns one of eight sheet records, and the state's two drawn
sheets (`0x12F4`, `0x124E`) were often not live in the child. A record with
no live sheet is spawned fresh from its stager record and its first slice
run (`World::spawn_sprite_arm_sheet`), then seated like the others;
`kor_field_route_walk` reads `.909` (`.862` before), the band of steam
across the stair rail drawn where retail's frame has it, and the two other
Sol Tower stair walks `kor3_field_route_walk` / `kor4_field_route_walk`
`.988` / `.984` (`.954` / `.953`).

The seat is the displayed frame's, not the RAM's: the state's RAM stands the
display lag past the frame on screen (`display_lag_vsyncs`, two passes), so
each sheet's position is taken back along its heading and speed, its
depth-cue level `+0x78` along its rate `+0x90` (the part tick's motion block
moves a sheet's level as it moves a ring's, `FUN_80021DF4`
`0x80022B4C..0x80022B7C`), and a
keyframe-pose node's packed entries are re-blended from the block's keyframe
records at the cursor `+0x22` less `+0xD0` a vsync
(`displayed_pose_entries`; at no lag the re-blend reproduces the block's own
entries on every pose node of `map01_tree_revival_cutscene`).
`garmel`'s cave mist fades in at `-26` a vsync: the RAM's level `3939` packs
colour `4`, and the frame on screen, six vsyncs back at `4095`, draws `0`.
Seated on the RAM's level, each dithered additive sheet lit the high
dither cells a step brighter than retail's frame (`garmel_zeto_appears_taunt`), and the revival's puff sheets over `map01`'s ridge
stood a pass bright.

The other draw-kind-4 parts (no sprite-arm bit) are the default arm's
rings, walls and crowns. They take the same seat by placement, and also
their growing channels - the radii `+0xB4` / `+0xB6`, the heights `+0xB8` /
`+0xBA` and the length `+0xC8` - and their level `+0x78`, each taken back
the lag along its own rate (`+0xC0..+0xCA`, `+0x90`). Their render scale
`+0x72` is taken back on its rate `+0x92` the same way
(`displayed_part_scale`): `juui1_vortex_exit_flash`'s two flash discs grow
`11` a vsync, `594` in the RAM and `528` on the frame six vsyncs back, and
seated on the RAM's they drew a tenth wider than retail's. Their spawns fall on
the frame clock, and retail's step on a busy frame is not the child's
steady one: `map01`'s Genesis Tree revival grows a ring of `32` columns
round each of four points every `81` vsyncs at a steady step, and retail's
spacing reads `84` to `104` vsyncs, so the ring through the camera stood
two passes past retail's while the far ones lagged it. Seated, the ring
bands lie on retail's packets (`.789` to `.835`, and `.926` with the
ridge's puff sheets taken back too). The engine's own colour word stays.
`vozz_ozma_hatching_crawl`'s sparkles round Ozma's egg are `rand()` history
like the mist, and the two the engine had put beside Gala leave the frame;
`garmel_zeto_appears_rising`'s light bars stand where retail's do, where a
level seated from RAM without the take-back lit the floor ring brighter
than the frame shows. A harness seat.

A state that holds no sheet says so too (`LEGAIA_SEAT_SPRITE_ARMS=none` on
every field and overworld state), and the install retires every sheet the
child holds. The child ran the scene from its entry, so an emitter that
fires on a script clock has spawned on the way: `bubu2`'s entry loop adds
`2` to slot `1` a frame and, past `30`, subtracts `80` and drops stager
record `2` at the player (`4C CB 01 02 00`, `4E 00 60 1E ..`, `4C CC 01 50 00`,
`B4 F8 30 01`), two breath-puff sheets (record `8`) that live about `60`
vsyncs. `bubu2_field_door_hop` holds slot `1` at `20` and no part at all, and
the child drew a pale disc in front of Vahn.

## Turning ambient parts, text balloons and notices

A mesh-bearing ambient part that turns is a clock of the same kind. The
part tick adds its bank rates `+0x80..+0x84` to the render banks every
pass, so the angle it stands at is time since the scene entry. `noaru`'s
ice-floor bowl (stager record 40, rate `-8`, `-1` a vsync about Y) reads
`+0x26 = -241` in `noaru_field_card_walk`, where the image child's own
settle had turned it half as far, and the floor's texture swung round the
focus under the pillars (`image` `.629`). Every live part with a non-zero
rate outside render modes `3` / `5` and the sprite-arm sheets
(`retail_turning_parts`) goes to the child as `LEGAIA_SEAT_TURNING_PARTS`
with its banks taken back the display lag (the battle half's
`displayed_part_halfword`), and its banks are written over the engine's
part of the same record on the capture frame
(`World::seat_ambient_part_banks`). The program and its rates stay the
engine's. Its texture page and CLUT rows are byte-identical to retail's,
and the rest was the bowl's six screen-sized `POLY_FT4`s (corners up to
`216` px off screen), whose corners are where the GTE's saturated `IR` and
`SZ` put them, not a pinhole projection
([renderer](../../subsystems/renderer/limits.md#the-gtes-register-limits)). With the
limits applied under PSX mode `noaru_field_card_walk` reads `.907`
(`.822` before).

So is the text balloon (`4C E1`, and the place-name banner the MAN
loader seats through the same handler `FUN_801DA7F0`). A capture under
two seconds after a door still shows the banner; a card load never raises
it (the loader's flag `2` is already clear in the save), so the image
child of `kor3_field_route_walk` drew no `Sol Broadway`. The corpus reads
the balloon the displayed frame drew (`retail_balloon`): the live node's
timer `+0x54` taken back three handler increments (the two passes and the
displayed pass's own: the handler draws with the timer before it adds the
frame step), or, when the newest balloon was still in its one-pass startup
there, the predecessor its first pass killed. The owner has unlinked that
node by the capture, so it is found by its handler word in the actor pool,
and taken only when exactly one killed node of the same script bank has a
timer short of its total: `kor4_field_route_walk` holds `Elevator 7F` at
`5` and shows the killed `Sol Dayschool` at `75`. It goes to the child as
`LEGAIA_SEAT_BALLOON` (`none` for a frame that drew none) and replaces the
field's balloon on the capture frame, measured on the spot as the spawner
measures before the first draw (a seated balloon is unmeasured, and an
unmeasured one draws its window without its line). The window is widget
record `3`, the class-0 marble frame, not the dialog box's gradient
([place-names](../../formats/place-names.md)). With the line and the frame
`kor3_field_route_walk` reads `.988` and `kor4_field_route_walk` `.984`.

The Incense wear-off notice goes the same way: a field state whose armed
entry context `_DAT_8007B450` is the field overlay's notice record
`0x801F2278` hands the child `LEGAIA_SEAT_INCENSE_NOTICE=1`, which raises
the notice at seeding (the walk tick that raised it ran before the
capture). Its window is style `3`, the class-0 frame too.

## VRAM scrollers and flipbooks

The mode-4 VRAM scrollers get the same treatment: their rotation count
is time since the entry, so the state's live scroller rects (`+0x5A = 4`,
rect `+0xD0..+0xD6`, `retail_scroll_rects`) go to the child with the
texels retail's VRAM holds there, through a `LEGAIA_SEAT_VRAM_RECTS` file,
and are written over the engine's after every field VRAM pass
(`AmbientFxState::vram_rect_seed`). `korout`'s cloud sea under
`sol_to_karisto_worldmap` is one. The rects are taken back by the
display lag first: a scroller whose countdown `+0xC6` drains `step` a
tick and reloads to its period `+0xC4` fires every `period / step + 1`
ticks, so the rotations it fired over the last two game frames are
undone (`scroll_fires_within`, `unrotate_rect`). `jouine`'s two flesh
columns, period `2` on a step-`3` frame, fire every tick.

Two parts can name one rect, and each rolls it: `keikoku`'s mist holds two
on `(576, 0, 32, 256)`, so every part's rolls come off. A roll the GPU has not
drawn is not in the VRAM at all. A scroller's `StoreImage`, `MoveImage` and
`LoadImage` wait in libgpu's queue behind the table being drawn: a ring of 64
`0x60`-byte entries at `0x801C9590`, written at `0x80078E58` and drained from
`0x80078E5C` (`FUN_8005A1C0`). `keikoku_chest_open` holds both parts' six
commands there, and `keikoku_chest_pre`, a pass later in the same period,
none; `queued_scroll` reads them. Each state's own table, rasterised with
the mist at that phase, agrees with its still on `.999` of the pixels.

A flipbook's target goes the same way (`retail_flipbook_rects`): a part
idling in a loop of `MoveImage` copies (op `0x40`) and waits alone. Which strip
frame the target holds is time since the entry. The displayed frame sampled
the last copy its own pass made, two ticks before the RAM's, and that copy's
source still stands in VRAM. `koin3` turns six frames onto `(704, 256)`, one a
pass.

A program that switched its rates inside those two frames rolled the
frame before the switch at the old ones. The dance hall's top drum,
the scroller on `(640, 0, 8, 256)`, alternates `dy 2` and `dy 0` two
ticks each (op `0x1E` then a `09 4` wait, `32` units at `24` a tick),
and the scroll rolls on the tick its op runs. A state taken on the tick
of the switch (the wait `+0x54` still at its set value) has one lag
tick at the new rates and one at the other pair of the program's two
(`scroll_ticks_before_set`, `scroll_previous_rates`). Taken back at the
current rates for both, the drum stood a roll off on four of the five
retail dance states: `minigame_dance_retail_ready` reads `.991` where
it read `.981`, `_judged` `.988` where `.971`, `_go_in` `.993` where
`.992`. No other state in the library carries such a program on such a
tick.

## Vertex-morph envelopes

The VDF vertex-morph envelopes field actors run off op `0x4B` are clocks too
([field-ambient-fx](../../subsystems/field-ambient-fx.md#the-vdf-vertex-morph-chain)).
Where an envelope stands is time since the arm: `town01`'s shoreline
objects (`P0[7]` and its siblings, `4B 03 ..`) run a tide whose lanes carry
the sea up the beach and back, and `town01_tetsu_topic_prompt` caught it
out, with sand where the engine's settle window had the surf in. Every
field-actor-ticked node with its envelope up (`+0x10 & 0x1000`) and armed
lanes (`+0x6C`) goes to the child as `LEGAIA_SEAT_MORPHS` - lane weights
`+0xA0 + i*2`, done mask `+0x7C`, control word `+0x62` (`retail_morphs`) -
and is written over the matching morph the engine armed itself on the frame
it captures (`World::seed_field_morph`, matched by flat index). The weights
are the displayed frame's, not the RAM's: each lane runs its own ramp back
over the two-frame lag (`rewind_morph_weights` - the `+0xB8` up-velocity
while it has not peaked, the `+0xC8` down-velocity while it drains, times
the frame step). `jouine`'s flesh wall (`cort_evolved_pre_battle`) rises
`51` / `81` per vsync, and seeded on the RAM's weights it was drawn six
vsyncs more swollen than the frame on the TV.

The `4C D8` morph-weight actors are taken back one step further
(`retail_morph_weights`, `LEGAIA_SEAT_MORPH_WEIGHTS`). Their handler
`FUN_8002174C` blends the mesh at `+0x6E` (`lh a3,0x6e(s4)` at `0x80021838`)
before its tail steps the ramp (`0x80021880..0x8002190C`), so the mesh a frame
draws trails the live word by one step, and the frame on screen stands three
steps behind the RAM's weight. The engine keeps that order on both hosts: the
blend reads the weight the last tick started from (`MorphWeightActor::posed`).
`jagaroom_field_door_hop`'s six flesh-wall actors drew the walls one step
swollen until both were in: the still reads `51` pixels off retail's.

## Walkers, the player and placed objects' clips

The ambient walkers are clocks too - every placement the facing channel counts as
`ambient` ([the facing channel](channels.md#the-facing-channel)). Where a wanderer stands and which
way it faces is its `rand()` picks since the entry, so the state's seat
(heading `+0x26`, `retail_walkers`) goes to the child as
`LEGAIA_SEAT_WALKERS` and stands the walker there on the frame it
captures, motion channel included (`World::seed_ambient_walker`). The seat
is the displayed frame's, two game frames older than `+0x14` / `+0x18`:
the tick iterator `FUN_8002519C` copies `+0x14` to `+0x1C` and `+0x18` to
`+0x20` before each node's tick (`0x800251D4..0x800251F0`), so the pair is
where the walker stood when the RAM's tick began, and the seat steps back
twice by that one tick's move (`walker_displayed_seat`; a still walker
keeps its place). `rikuroa_pre_caruban`'s Caruban walks `+32` Z a tick:
seated at the RAM's `9792` it drew about eight pixels right of retail's
frame, which shows `9728`. Any other placement the RAM catches mid-move
(`+0x14` / `+0x18` off `+0x1C` / `+0x20`, whatever moved it) takes the
same step back in the image child, through `LEGAIA_SEAT_PLACEMENTS`
behind the scripted seats (`retail_displayed_movers`):
`credits_edstati3_fullscreen_pcsx`'s departing train moves `-8` X a
frame, and on the RAM's seats it drew a pixel left of the capture.
  A player a
script is carrying takes the step too (`retail_carried_player_seat`,
`LEGAIA_SEAT_CARRIED_PLAYER`, `World::seed_carried_player_seat`): its
node is engaged (`+0x10 & 0x80000`) and off its pre-tick pair, where a pad
walk's player is free and has the rewind of its own.
`rugi_p2_72_flyin_crossing` flies Vahn `32` a frame through the slab his
raised `+0x42` clips him on; the RAM stands him `64` past its edge, whole,
and the frame on screen has him on the edge with only his head through.
  The headless seed stands the
same walkers - engaged ones too - at the resume tick, before a talk is
engaged, because the talk snap turns a placement to the bearing from its
own seat: `town01_npc16_dialogue_first_page`'s `P1[16]` had wandered off
its `4C 51` tile before the press.

So is the player's own. A seat stands the player idle, and a capture the pad
was running holds the run clip mid-stride: `+0x5C = 3`, with the cursor
wherever the walk left it. The player's node ticks through its own handler,
so the object-clip list below does not name it. Its party-bank clip word and
cursor (`retail_player_clip`, taken back the display lag, the `+0x10` bit
`0x01000000` naming the bank) go to the child as `LEGAIA_SEAT_PLAYER_CLIP` and
stand the body there on the capture frame (`World::seed_player_clip`):
`dohaty_field_card_walk` `1.000`, `jou_field_card_walk` `.993` to
`.998`, `kor4_field_route_walk` `1.000`.

So are the placed objects' clips. Which frame of a door's swing is up is
touch history: `door_warp_rim_elm_to_mei_house` and `mei_house_door_pcsx`
stand in a doorway the player has just pushed open, and a seat that
stands the player there never touched the door. Every field-actor-ticked
node with a clip bound gives its record `+0x50`, clip `+0x5C`, cursor
`+0x68`, control word `+0x62` and step `+0x6A` (`retail_object_clips`,
`LEGAIA_SEAT_OBJECT_CLIPS`), written over the matching prop's own on the
frame the child captures (`World::seed_object_prop_clip`). A prop the
engine holds on another clip is left alone, so the seed never re-binds
what the engine's own spawn or script chose. A placement's actor takes the
same word on the per-slot cursor its record's `A2 <id> <clip>` bound (the
channel whose script id is the record), under the same rule, and every
cursor is the displayed frame's: the RAM's taken back by the display lag's
game frames (`rewind_clip_cursor`), wrapping a loop and clamping a
one-shot. A game frame moves a cursor by the clip's step **times the
frame step**: the anim tick `FUN_800204F8` multiplies its step by
`DAT_1F800393` before adding it (`mult a0,v0` at `0x80020660` /
`0x80020680`), so the lag is `clip step * frame step * 2`
(`clip_display_lag_units`). `nivora_cutscene_delilas_intro` is the case:
Noa loops clip `45` while her line is up, from the scene bank's record
`44` (byte-identical to the clip retail's `+0x4C` points at, so the bank
is not what parted the frames), and the state holds cursor `48` on a
step-`2` frame. The clip carries the blend gate with divisor `4`, a step
of `4`, so the displayed cursor is `48 - 4 * 2 * 2 = 32`, where her arms
hang; taken back by the step alone (`40`) they were half raised and the
frame read `0.973`, at `32` it reads `0.995`.

A one-shot parked on the limit it clamps to (`frames * 16 - 1`, or `0`
reversed) with the end latch `0x100` up is not taken back. The tick
clears the latch and raises it again on every pass that finds the cursor
there, so nothing in the state says how long ago the swing ended, and a
one-shot spends every tick after its swing on that limit.
`mei_house_door_pcsx`'s door (`town01` record 1, clip 1, `479` of a
30-frame clip) shows the end pose's leaf; rewound it drew the leaf
four frames short.

## Ending vignettes and the credit crawl

An ending vignette's photo panel is history of the same kind. The vignette record grabs the
drawn frame into `(512, 0)` (`43 12`) and shows it through the image
panel (`43 13`, shrunk to a corner by `43 14`), and a capture is usually
parked in the credits record that runs after it - `ending_panel_corner`
holds record 13 - so the seed, which resumes the running record, never
spawns the panel. The state's live panel widget (`retail_panel`, handler
`FUN_801F849C`) goes to the child as `LEGAIA_SEAT_PANEL`, installed on the
frame it captures, and the texels it samples ride the
`LEGAIA_SEAT_VRAM_RECTS` file beside the scroller rects. Its tween is
seated as the display drew it, two game frames back: the clock `+0x9C`
gains the frame step each frame and the five channels are linear
(`FUN_801DE4C8` mode `1`, `0x801F84EC..0x801F8650`), so the lag comes off
the clock, and a clock it takes past `0` stands on the start rect
(`rewind_panel`). A PCSX-Redux film of `edson` `P2[0]`'s shrink
(`43 14 A4 00 70 00 00 07 40 00`, step `3`) puts the displayed left edge
on the RAM clock less `6` at every frame; `credits_edson_fullscreen_pcsx`
holds clock `6` under a display that still shows the whole grab, and
seated on the RAM's clock the panel drew `15` px in. The second
page's rect runs to the far edge its quad reaches, not the image's: the
handler starts that quad at `u + 0x100 + 0xE` and ends it at
`u + w0 + 0x10` (`0x801F8838..0x801F88B0`), sixteen texels past the
`320`-wide grab, and the `43 12` split copies source `+0xF0` for `0x60`
columns to cover them. A seed cut at the image's width left those texels
unseeded and the panel's right edge drew whatever the engine held there.

The ending crawl's lines, the credit names beside a vignette's panel, are
the sprite widget `FUN_801F7A9C` (`43 10`), and a state holding one hands
the child every live widget's fields (`retail_sprite_seats`,
`LEGAIA_SEAT_SPRITES`): position `+0x14 / +0x16`, tween start
`+0x3C / +0x3E`, clock `+0x9C`, colours. Each line stands on the
displayed frame as the rest of the scene does: a tween in flight takes its
clock back the display lag and the engine's widget re-derives its place
from it (`displayed_sprite_seats`). `credits_edlast_casting_pcsx`'s
`Casting` line holds `+0x16 = 100` at clock `432` of its `832`-frame climb
from `208`, and its glyphs stand a row lower on the frame, at the climb's
`428`. Where the two sides hold different counts of live widgets the
child runs its own on by the record's RAM wait less its context's
(`LEGAIA_SEAT_SPRITE_WAIT`).

A `SPRT` samples texel `u + i` at pixel `x + i`, so the widget's quad
ends on `u + w`, and a `256`-wide crawl line ends on texel `255` with that
column drawn as its own quad (`screen_fx::frame`, `sprt_spans`). Drawn
over `u + w - 1`, every name trailed its texels by a pixel right and down
from the second column and row on, which a run-on of the crawl by two
frames past the displayed one had hidden on `edlast`. The vignette panels'
credit names (`credits_edson_panel_pcsx` `.971`, `credits_edstati3_panel_pcsx`
`.988`, `credits_edteien_panel_pcsx` `.991`) read `1` with it.

## Grades, attached lights and rolled parts

The scene's held op-`0x34` grade is history too. It is the history of the record
that ran it: `urudre1`'s entry script grades `(48, 48, 0)` or
`(0, 16, 24)` on `0x146` / `0x22E` and spawns the dream opening `P2[0]`
only while `0x3F5` is set, clearing it, and `P2[0]` grades
`(0, 16, 24)` over it. A state taken after `P2[0]` ended reloads into the
entry script's grade. The live tween `_DAT_8007B62C` names (`FUN_801DDC20`'s
fields: `from` `+0xB8`, `to` `+0xBE`, delay `+0xC4`, hold `+0xC6`, clock
`+0xC8`, duration `+0xD4`, blend `+0xD2`, kind `+0xD6`) goes to the child as
`LEGAIA_SEAT_GRADE`, its clock taken back by the display lag, and stands on
the capture frame where the engine's held target differs
(`retail_scene_grade`, `World::seat_held_scene_grade`; `urudre1_house_free`
image `.466` to `.994`). A grade the replay set itself is left on its own
clock: seated over it, four states whose tween had just landed fell
(`minigame_dance_pcsx` `.830` to `.786`).

So are the attached lights' keyframe records. An op `34 1x` light
(`FUN_801E4470`, [script-vm](../../subsystems/script-vm/opcodes-effects-music.md#0x34-sub-1-is-an-attached-light))
steps its keyframe script by the frame step once a drawn frame, so its
phase is the wall time since the op `34 1x` / `34 2x` that (re)started it,
and the replay pages its dialogue quicker than the player retail
recorded: `dream`'s cutscene record restarts the light on flat `8` ahead
of a box of text, and on the gate the engine's keyframe clock read `20`
against `dream_noa_lights`' `42`. Each live light (`retail_attached_lights`:
its parent's flat index, offset `+0x16`, extents `+0x3C` / `+0x3E`,
colours `+0x74` / `+0x88`, blend `+0x5A`, the script `+0x94` points at, the
cursor `+0x9E` and clock `+0x9C`, and the from-values `FUN_801E3E00` takes
on a keyframe's first frame) goes to the child as `LEGAIA_SEAT_LIGHTS` and
is stood on the engine's light of the same parent on the capture frame,
re-interpolated the display lag back (`World::seat_attached_light`; a
light the engine never spawned stays missing). A harness seat.
A take-back that lands on the keyframe's first frame, or on the snap the
frame before it, stands the light on its from-values: that frame captured
them and drew the light as it stood. `juui1_vortex_tunnel`'s glow over Noa
fades from green `0x49` to nothing over `67` frames, clock `9` at step `3`,
so the RAM's `0x43` is two passes past the frame on screen, which still
draws `0x49`.

So are the mesh-bearing ambient parts a `rand()` roll placed. `juui1`'s
vortex shards (stager record `0x3D0`, mesh `6`, two a spawn) each take a
random roll about the tunnel axis and a random colour word, so a child
that ran the scene from its entry drew as many shards in other places and
other hues. Every live part whose stager record names a scene mesh
(`retail_mesh_parts`: `record[+0]` in `5..0x4000`) goes to the child as
`LEGAIA_SEAT_MESH_PARTS`, position and banks taken back the display lag,
and the engine's parts of the same record are seated on them record by
record - position, banks, colour word and level, cloning a live part where
retail holds more and retiring the surplus (`World::install_mesh_part_snapshot`).
A record the engine already holds in retail's number and colour words is
its program's own work and stays the engine's: `eddoman`'s rising record
`0x3A0` stands two passes ahead in the RAM, and seated it cost
`credits_eddoman_fullscreen_pcsx` `.003`. A harness seat.
A part seated inside the display lag is left out: the displayed frame
had not drawn it. A record whose program runs straight into one `WAIT`
and its `HALT` gives each part its age off the wait `+0x54` (`8` a vsync),
and one that has run no longer than the lag stays out
(`spawned_inside_lag`). `rugi` `P2[72]`'s fly-in seats a wind streak a
frame (`WAIT 26`); the two newest in `rugi_p2_72_flyin_crossing` had run
`4` and `8` vsyncs against a lag of `8`, and seated they drew two streaks
across the floor that retail's frame does not show.

## Clear colour, curvature and the screen's timers

The frame's clear colour is history too: the draw environment's `r0 / g0 / b0`
(`0x8007BF5D..5F`) that op `4C 13` writes and the MAN loader zeroes: the
state's bytes go to the child as `LEGAIA_SEAT_CLEAR` and are written over
the engine's on the frame it captures (`retail_clear_rgb`). It is system
script history. `town01`'s entry loop sets cave brown inside its cliff box
on any pass the player is free for, and the opening holds the player from
the install pass on, so `rim_elm_zoom_intro`'s system context is still
parked on its install-pass PC (`+0x9F`) and the frame clears black; the
seed's settle window ran the loop before the resume, the engine cleared
brown, and the semi-transparent sea (`(B + F) / 2`) blended into it.

So is the overworld curvature table's build offset. Opening the map
display rebuilds the table under the running frame's `OFY`, which lifts
every bent overworld draw six rows until the next scene load
([renderer](../../subsystems/renderer/frame-setup.md#the-overworld-curvature-table-fun_800271a8)),
and that is pad history: `sebucus_overworld_resident`'s player had opened
the map, its table's entry `0` reads `-6`, and a seat drawn from the
fresh load sat six rows under retail's frame. The entry goes to the child
as `LEGAIA_SEAT_CURVE_BIAS` (`retail_curve_bias`) and is written over
the engine's offset on the frame it captures.

So is the dialogue page mark, the two-frame "press" icon at a waiting
box's rim (`FUN_8002B994` kind 1). Which frame is up is vsyncs since the
box first waited, sixteen a frame; the state's frame index and timer
(`0x801C6004` / `0x801C6014`), taken back by the two-frame display lag,
go to the child as `LEGAIA_SEAT_PAGE_MARK` (`retail_page_mark`) and are
seated on the frame it captures (`World::seat_page_mark_frame`).

The hands' and pager triangles' bob is a timer of the same primitive
(`0x801C6010 + kind*4`, vsyncs since the call arrived where it stands).
A menu or battle state hands the child the four timers, taken back by the
display lag, as `LEGAIA_SEAT_CURSOR_TIMERS` (`retail_cursor_timers`), and
they are seated on the capture frame (`World::seat_pause_cursor_timers`):
the pause screens' hands, the battle item and magic windows' hand and the
prize exchange's list hand (`FUN_801D5DE0`, a mode-`1` call on the browsed row). A
field state takes them too, for the name entry's hands.

The play counter `0x80084570` is a clock the drive does not replay either:
the root window's play time is that word over `60`, and the list kernel's
page triangles draw while `word & 0x18` is non-zero (`0x80032FC0`). A menu
or battle state hands the child the word taken back by the display lag as
`LEGAIA_SEAT_PLAY_CLOCK` (`retail_play_counter`), seated on the capture
frame (`World::seat_play_clock`).

The `cort_evolved_pre_battle` walls that still read differently are not
a scroller's: they sample texture page `(512, 0)` through CLUT
`(16, 502)` (the state's display list), outside both `jouine` scroller
