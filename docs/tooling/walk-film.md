# Field walk film

The walk film compares a walk in the field between the original game and the port.
Both start from the same save state and get the same button presses, and the two
recordings are compared pass by pass (a pass is one run of the game's per-frame
logic). It tests how fast the camera follows, which way the pad turns the player, and how a
script that moves the player affects the camera.

```bash
scripts/ci/walk-film.py kor_field_route_walk --pad 0-180:UP --frames 200 --run
scripts/ci/walk-film.py kor3_field_route_walk --pad 0-120:UP --no-retail   # engine side only
```

| Side | Piece | Writes |
|---|---|---|
| Retail | [`autorun_field_walk_film.lua`](../../scripts/pcsx-redux/autorun_field_walk_film.lua) under PCSX-Redux | `walk_film.csv` (player, camera, staging descriptor, `_DAT_8007BCAC`, one row a vsync), `walk_film_actors.csv` |
| Engine | `LEGAIA_RC_WALK_FILM` on `legaia-engine retail-compare` ([`walk_film.rs`](../../crates/parity/src/retail_compare/walk_film.rs)) | `engine.csv`, `engine.actors.csv` (one row a tick) |

The engine side also writes `engine.records.csv` (`tick,flat,pc`): every script context that it
steps, and the touched record that the talk runner is running, under the placement's flat index. A
row pairs with the `record` column of retail's actor row for that flat, the context's cursor
`+0x9E`.

The output contains values from retail RAM, so it stays under `captures/` and is not committed.

Both sides write headings in retail's convention. Retail's `+0x26` is written unchanged. For the
engine's player and placements, half a turn (`2048`) is added, because in the engine `0` = `+Z`.
Compare headings modulo `4096`, because retail keeps an unwrapped word (`5958`, `-1024`).

Terms used on this page:

- A **placement** is an actor that the scene's MAN file puts on the map. "Flat `21`" is the
  placement with that index, counted from the first placement of partition 1. The index is re-read
  when a film crosses a scene change.
- A placement's **seat** is the position it stands on.
- To **seed** a value is to copy it from the save state into the engine before the film starts. Only
  this test does it; the game never does.
- A film **agrees** up to the first row on which the two sides differ, and **parts** there.

Sections of this page:
[Running it](#running-it),
[Reading the output](#reading-the-output),
[State copied from the save](#state-copied-from-the-save),
[The music's columns](#the-musics-columns),
[The game frame's phase](#the-game-frames-phase),
[Finding the cause of a difference](#finding-the-cause-of-a-difference),
[Menus and shops in a film](#menus-and-shops-in-a-film),
[Cutscene films](#cutscene-films),
[The field sound ratchet](#the-field-sound-ratchet),
[Picture films](#picture-films),
[The rand ratchet](#the-rand-ratchet),
[NPC talks](#npc-talks), [people over time](#people-over-time),
[The frame-cost gates](#the-frame-cost-gates),
[Findings](#findings).

## Running it

### Pad input

A span names any pad button on both sides (`UP`, `CROSS`, `L1`, `TRIANGLE`, `START`, ...); spans that overlap hold their buttons together, so `10-90:UP,10-90:RIGHT` is a diagonal.

`LEGAIA_RC_WALK_PAD=<file>` drives the engine side from a file in place of the spans. Its rows are
`tick,0xMASK`, one per change of the held word, as a `LEGAIA_DIAG_TICK_DIGEST` run writes them.
`autorun_field_walk_film.lua` takes the same rows as `LEGAIA_PAD_FILE`.

A retail pass reads the pad that the probe set one vsync earlier, and passes run only on game
frames. A pad file made from an engine digest therefore has to be replayed on retail two vsyncs
early. On the retail side only, each row goes in at `tick - 2`, and a one-vsync press is widened to
two vsyncs. A draw at retail vsync `n` then pairs with engine tick `n - 1`.

### Recompiler and interpreter

The retail side records on PCSX-Redux's recompiler (`--fast`). On some states the recompiler hangs:
`rim_elm_queen_bee_battle` leaves the CPU in a BIOS handler on its first vsync, and the game appears
frozen for 700 vsyncs. A film whose frame-pacer ring cursor (`0x8007B758`) never moves over its last
60 vsyncs is recorded again on the interpreter, where the game continues into its fight. `--interp`
forces the interpreter.

### Engine settings

The engine side is seeded as in the [retail comparison corpus](retail-compare/seeding.md), with the
camera on the state's pose and the options that both play hosts turn on: the compass bias, the edge
wall probes, terrain follow, solid and living NPCs. `--run` sets the Field Move option to Run; read
it from the retail side's step (a run step is `24` at frame step `2`, a walk step `16`), because no
play host sets the option for the film.

<a id="reading-it"></a>

## Reading the output

A retail pass is a row where the player or camera changed. The engine moves the player on every
vsync but eases the camera only once a pass. Each retail pass is therefore paired with the last
engine row at the same position, and the summary counts the camera fields that differ. Look at the
pairing count first. If it is low, the player took different paths on the two sides.

### Columns

| Columns | Retail | Engine |
|---|---|---|
| The player's clip | bound record `+0x5E`, cursor `+0x68`, rate `+0x6A` | bound clip, cursor and `locomotion.player_clip_rate` |
| A placement's clip | `+0x5C` / `+0x68` / `+0x6A` in `walk_film_actors.csv` | the bound cursor (`FieldNpcState::clip_cursors`) in `engine.actors.csv` |
| Talk state | the touch hold `*(0x801C6EA4) + 0x62` (`talk`), each placement's talk save `+0x5A` and record cursor `+0x9E` | `DialogState::touch_hold` |
| Draw walk's inputs | per placement: view depth `+0x34`, near-reject exemption `+0x52`, draw kind `+0x56`, cull radius `+0x58` | - |
| Encounter steps (`enc`) | `_DAT_8007B5FC` | `World::encounter_step_counter` |
| Random seed (`rng`) | the seed word | the seed word |
| Sound cues (`cues`) | [the cue ring](#sound-cues) | the same |
| Morph envelopes | `+0x62`, `+0x7C` and lane weights `+0xA0..` in `walk_film_actors.csv` (`morph_*`) | lane weights in `engine.morphs.csv`, keyed by the bind record |

The player's two clip cursors step once a pass by the step times the frame step, and draw after the
step, so on a row where both sides start a pass on the same vsync, the cursors are equal.

The view depth is the one that the draw walk `FUN_8001ADA4` wrote on the last frame (the `MVMVA`
of the origin at `0x8001AE20`). With the other three inputs it shows when the walk drops a model
by its near reject (depth under `0xA1` on the kind-`1` arm).

The placement report lists placements by flat index. A wanderer's heading and position depend on its
history of `rand()` draws, so a wanderer that parts from retail after a few dozen vsyncs is not a
finding by itself. A placement that is off retail from the first row is.

A state saved during a walk has one more pass of the old pad queued, so the first pass differs, as
in the first row of `kor3_field_route_walk`.

### Screenshots and saved states

`LEGAIA_SHOT_EVERY=<n>` (with `LEGAIA_SHOT_FROM` / `LEGAIA_SHOT_TO`) keeps a screenshot every `n`
vsyncs (`shot_<vsync>.raw`, [`raw2png.py`](../../scripts/pcsx-redux/raw2png.py)). `LEGAIA_SAVE_AT`
saves states during the film, which can be listed in a temporary manifest for the image channel.

### Random draws per channel

The engine also writes `engine.draws.csv` (`tick,flat,draws`, each ambient channel's `rand()`
draws), to compare with a retail breakpoint on `0x80056798`. The film runs the fog pool's render
step as a play host does (`NativeSession::fog_render_tick`), because that step writes the live
count, which decides the next tick's fog spawns and their draws. It starts from the state's fog
records (`retail_fog_live`, the records as they are, not stepped back to the displayed frame).

### Sound cues

Both sides log the cue ring. Retail's `cues` column is the ring's four ids (`0x8007B6D8`, `-1`
empty). A slot that changes to an id is a push. Retail empties a played slot on the next frame, so
the same id pushed again also shows as a new push. The engine's column has the ids that were pushed
in that tick, read from a tap on `World::take_sfx_ring_ops` (`World::open_sfx_ring_tap`), because
the session empties the ring into its audio director inside the tick. The report pairs each retail
push with the engine's nearest push of the same id and prints the offset in vsyncs.

The hosts play the pause menu's sounds themselves (`AudioDirector::queue_ui_cue`), so these are not
on the engine's ring. They follow the button press that the menu reads
(`BootSession::pause_menu_edge`, after the check that the slide has ended). In the retail-faithful
mode, the sound comes two vsyncs after the press for a confirm and three for a cursor step, and
there is no sound before the wipe opens the menu.

The session's own menu step finds the sound by the same rule
(`field_menu_dispatch::pause_frame_blip`, read back with `BootSession::take_pause_menu_blip`), and
the film writes it to the column. If the menu is opened by something other than the field VM, the
film adds a confirm, because retail's ring contains all of these sounds. `LEGAIA_RC_NO_MENU_CUES=1`
leaves them out. The menu films from `town01_field_card_boot` and `conc_field_card_boot` pair every
retail push on its vsync, including the `0x20` for opening the menu. A Down during the opening wipe
makes no sound on either side.

## State copied from the save

The engine side starts from a memory-card load, which does not contain everything that happened
since the player entered the scene. The film copies the following values from the state's RAM.
Most can be turned off with an environment variable, to see their effect. The game frame's phase
and step and the frame's cost are copied too and have [their own section](#the-game-frames-phase).

| State | Why it is copied | Off switch |
|---|---|---|
| [Scene change](#scene-change-in-progress) | The vsync on which the scene is left | `LEGAIA_RC_NO_DEPART_SEAT=1` |
| [Pad buffer](#pad-buffer) | The first frame reads the pad of the frame before the save | `LEGAIA_RC_NO_PAD_SEAT=1` |
| [Encounter steps](#encounter-steps) | The steps left before a fight | `LEGAIA_RC_NO_STEP_SEAT=1` |
| [Script waits](#script-waits) | How long a record has already waited | `LEGAIA_RC_NO_WAIT_SEAT=1` |
| [Open doors](#open-doors) | A door that a script opened does not block | `LEGAIA_RC_NO_EXEMPT_SEAT=1` |
| [Clip cursors](#clip-cursors) | The phase of each actor's animation | `LEGAIA_RC_NO_CLIP_SEAT=1` |
| [Wanderers and the random seed](#wanderers-and-the-random-seed) | The `rand()` stream | - |
| [Fog](#fog) | The fog records and their count, which decide how many `rand()` draws are made | `LEGAIA_RC_NO_FOG_WALK=1` (the pending walk) |
| [Turns and walks](#a-turn-in-progress-at-the-save) | How far an actor's turn or straight walk has gone | `LEGAIA_RC_NO_TURN_SEAT=1`, `LEGAIA_RC_NO_WALK_LEG_SEAT=1` |
| [Morph envelopes](#morph-envelopes) | The phase of each pulse | `LEGAIA_RC_NO_MORPH_SEAT=1` |
| [Ambient parts](#ambient-parts) | Each part's program and position | `LEGAIA_RC_NO_PART_VM=1` |

The scene's clip banks are not copied, but `LEGAIA_RC_NO_CUE_DRAIN=1` runs the film without them
([clip cursors](#clip-cursors)).

### Scene change in progress

A state saved during a scene change restores the scene-change actor
(`RetailObs::departure_countdown` / `departure_state`: the countdown `gp+0x710` while the screen
byte `0x8007B648` reads `0x80`, and `+0x1A` of the `FUN_80021934` actor). The engine starts its wait
with the countdown in RAM, less the frame steps that have already started in the film, and ticks the
actor on its own frames.

For an actor still in state 3, the rest of its chunk read is computed from the sectors that the CD
driver still has to deliver (`RetailObs::cd_read_sectors_left`, `gp+0x968` while `gp+0x988` marks a
read in progress, at the drive's `0.4` vsyncs a sector; [cutscene](../subsystems/cutscene.md)).
`son_arrival_from_doman`, `doman_arrival_from_korb2` and `s2_rimelm_town01` then leave the world map
on retail's vsync. With a new actor, `s2_rimelm_town01` would leave `map01` at vsync `70` where
retail leaves at `32`.

### Pad buffer

With the retail pad pipeline, the film restores the pad that the state's last frame read
(`RetailObs::pad_buffer`, libpad's buffer at `0x800840F8` inverted, `World::seat_retail_frame_pad`),
because the frame after the save reads it before the film's own pad. For example,
`kor3_field_route_walk` takes one more step to the Left, from the route walk's pad, before it turns
with the film's Up. It therefore reaches the warp pad as retail does. `tower_field_walk`'s `rng`
agrees to its end (`52` to `150` of `150`).

This applies only to a state saved inside the frame pacer's wait (`RetailObs::vsync_phase` past
`0`), whose next pass starts on the film's first vsyncs with the buffer as saved. A state saved on
the vblank on which its frame started has already read that frame's pad, and its next read is the
film's. `kor_field_route_walk` and `kor4_field_route_walk` (phase `0`) stand still on retail. With
the pad restored they would step once and every camera row would differ (`298` of `299` each, `0`
without it).

### Encounter steps

Both sides write the region roll's step counter as `enc` (retail's `_DAT_8007B5FC`, the engine's
`World::encounter_step_counter`). The film copies it, because a memory-card load does not contain
the steps left before a fight. A film from `karisto_sol_pre_encounter` (counter `14`) rolls its
fight on retail's first tile crossing, and in a `map02_field_door_hop` walk the counter falls by
`42` a crossing on both sides.

### Script waits

For a state saved inside a record's `4A` wait, the wait is set to retail's `+0x54`
(`ScriptGate::seat_wait`). Without this the wait would end once the engine's own count reached
retail's. The count climbs by the frame step, so at step `4` it could be up to three past
retail's, and the wait would end a game frame early. In `concend_field_door_hop`, `P2[0]`'s
`4A 78` then bound flat `8`'s clip `26` at vsync `73` against retail's `77` (clip rows off retail
`227`; `0` with the wait copied).

### Open doors

The film takes each placed object's script-owned collision-exempt bit `+0x10 & 1` from the state's
RAM (`RetailObs::object_exempt`, `World::seed_object_prop_exempt`): a door that is open in the state
(`mei_house_door_pcsx`, `0x08008881`, its clip at the open end) does not block, from the first step
on. With a solid door, the film's first step would touch it and run its record before retail's
walk-on.

Bit 1 of the same word is not copied. It is the visibility cull that `FUN_801D79E8` rewrites every
actor tick, so in a state it depends on the camera's window and not on the door: in
`s4_rimelm_door_transition`, saved on the street, the house's inner door (`town01` record 32) has
`0x08008882`, and in retail the word is `0x08008880` from the vsync on which the outer door's warp
arrives. With the bit copied, the inner door would never block or be touched again, and the film's
player would walk through it to the far wall, while retail's takes the warp back out at vsync `286`.

### Clip cursors

The film copies every drawn actor's clip cursor from the state's RAM
(`RetailObs::object_clips_ram`, through `World::seed_object_prop_clip`), so that the columns
compare how each pose moves from retail's own phase.

If the state holds a placement on another clip than the scene entry bound, the state's clip is bound
first. `town01`'s ambient villagers, for example, are on their standing move `11` in the state,
while the entry bound their walk `12`. The clip is the actor's move request `+0x5C`. An ambient
stream's VM has its own copy of that word, so the copy is written too (`World::script_npc_move`);
otherwise the stream's next tick would ask for the old move and replace the clip. With both written,
`retock_innkeeper_talk_open`'s innkeeper (flat `50`) keeps retail's clip `8` during the talk.
Otherwise his stream would have bound its `9` after one tick (clip rows off `299` to `0`).

The clip's control word `+0x62` is written to the channel's context together with the cursor,
because the advance reads it there every tick. Without it, a clip that retail holds at its end
(`+0x62 & 2`) would clamp back a frame on the next tick (`chapter2_garmel_pre_songi` clip `23`,
`239` to `224`). Kingdom maps are included, since the same driver runs their placements (`map01`'s
parked flats `15..=17`). With the copy, the placements' cursors agree on nine rows in ten over the
idle set, against about a fifth without it. The remaining differences are a wanderer whose own
stream changes its clip, a cursor bound from the seat's record, and the clamped one-shots that a
scene entry plays to their end.

The engine side binds the scene's actors as a play host does (`scene_actors::bind_scene_actors`),
which also gives the session's headless frame code the scene's clip banks
(`SceneHost::headless_clip_banks`). The clip cues need these banks. Without them the player's scene
picks would not resolve, and an ambient walker would keep its entry clip for the whole film, because
its switches between walking and standing would be dropped.

### Wanderers and the random seed

The film copies every wanderer's ambient stream and the world seed from the state's RAM
(`retail_compare::retail_ambient_streams`, `World::seed_ambient_stream`), and `engine.csv` has the
seed word in its `rng` column, to compare with `walk_film.csv`'s `rng`. While the player walks
freely, the two agree on every draw, until a fight or a touch separates the runs.

A stream that has not started in the state is restarted from its head. Such a stream has no variant
selected, `+0x86` at zero and its cursor at the head, because it has waited on its placement's halt
since the scene was entered. `doman_field_card_boot`'s flat `21` is in its prologue's timed turn `38
80 3C` until vsync `20`, and with the restart its first draw is on vsync `103`, as in retail.
Without the restart, the stream would be one wait ahead.

### Fog

The film uses the count of live records that the state's last render step wrote (`_DAT_8007BCA8`,
`RetailObs::fog_live_count`), because the first pass's spawner reads it. A state saved between a
pass's spawns and its render step has more live records than that count
(`field_walled_collision_pin`: 73 against 66).

A state saved inside a frame, after its actor pass and before its render pass, has that frame's new
fog records before their first step: records at age `0`, and more records than the live count. The
first thing that retail does after such a save is that frame's fog walk (the loop that steps every
fog record), so the film runs one walk at the frame step before its first tick (`pending_fog_walk`).

For a state saved inside the walk itself, only the rest of the walk is run. The walk zeroes the live
word before it starts and adds each survivor as it passes it, in slot order (`0x8003F398`,
`0x8003F3C8`). If the table already contains fog sheets and the word is smaller than the number of
live records, the word shows how far the walk got: the first `live` records have taken the frame's
step and the rest have not. `vell_fog_field` has `24` live records and the word `14`. Its first
vsync steps the ten records after the fourteenth and none before them, and the film steps only those
(`PendingFogWalk::From`). Stepping all `24` would free every record that has reached its age limit
one pass early, and the spawner would find a free slot that retail's does not have (`rng` agreement
`29` to `150` of `151`).

A frame whose emitter spawned nothing leaves no age-`0` record, so the film also reads the table
that the frame is building. The frame opener `FUN_8001698C` points scratchpad `0x1F8003F4` at it and
clears it. A state whose table has packets but no fog sheet (`retail_frame_table`) was saved before
the render pass reached its fog stage, as in `bylon_mist_gala_goes_ahead`, which spawns nothing
because its pool is full. Without the walk every record would age and be freed a pass later than
retail's, and the first spawn after a record faded out would find a full pool where retail's has
room.

`LEGAIA_RC_WALK_FOG=1` writes `engine.fog.csv`: the live count and every record's
`slot:age:rate:x:z:y`, for each tick. A film with frames (`LEGAIA_DIAG_FILM_WINDOW_FOG=1`, and
`LEGAIA_FILM_FOG=1` for the recorder) writes `fog.csv` on both sides with one row per pass:
`pass,live,cap,box,view,offset,curve,records`. Compare the view first: if it differs, the records
are drawn from another camera.

### Morph envelopes

The phase of a pulse depends on the time since it was armed, so the film copies each placed object's
op-`0x4B` morph envelope from the state's RAM (`RetailObs::morphs_ram`, `World::seed_field_morph`).
`jou_field_card_walk`'s mounds then have the same weights as retail on every row
([field-ambient-fx](../subsystems/field-ambient-fx.md#two-objects-on-one-mesh)).

### Ambient parts

The film copies each live ambient part's program from the state (`retail_part_vm`,
`World::seat_ambient_part_vm`): the PC `+0x70`, the wait `+0x54`, the loop PCs and counters
`+0x88..+0x8E` and `+0x5C`, matched to the engine's parts record by record, in list order. A part's
waits count game passes from its spawn, so the pass of its next `rand()` op depends on the time
since the scene entry. Without the copy, `koin1`'s parts have other PCs and waits than in the state
(`0x5EE` at PC `20`, wait `96`, against retail's `38`, `24`).
A sprite sheet (`+0x56 == 4` with `+0x9E & 0x4000`) also takes the rest of its words (`World::seat_ambient_sheet_words`):
its program adds one cell to its texture and palette words a turn, so the state's program over the port's own cell runs
past the end of the strip.

Each part's position `+0x14..+0x18` is copied as well, because the frame-cost model uses it to
calculate the cost of a sprite part. In `doman_arrival_from_korb2`, thirty-nine sparks are all
behind the camera in retail. With the engine's own positions they would be counted as drawn, `43`
hblanks too much. The banks and the render state of any other part are not copied. `LEGAIA_RC_PART_DIAG=1` prints both sides'
parts.

If the state has more live parts of a record than the engine created, the missing ones are added as
copies of the engine's first part of that record, each with its own program.
`map02_field_door_hop`'s spawner `0x148` has eighteen `0x1D6` children against the engine's eight,
and each child's random-operand op (`0x801D371C`) draws on its own pass, so the film's `rand()`
agrees to its end. If the engine has more, the extra ones are removed from the end of the list.
A record that the state has no live part of is removed completely. Every part takes a node of the
actor pool, and the spawn guards count nodes: `kor_field_route_walk` has fourteen parts against the
engine's twenty-two, and with the extra eight the guard refused two of the Door of Light's sparkles
(`door_light`, vsyncs `479` to `551`).
`garmel_zeto_appears_rising` has twenty-nine parts of the spark record `0x728` against the engine's
thirty-six. Without the extra parts, the film calculates a cost of `318` against retail's `312`
(`332` with them).

## The music's columns

`--audio` also compares the music. The cue ring shows which sounds a script requested. These columns
show what the sound driver did: the steps of a track swap, the closing and re-attaching of a track
at a door, the first note of the new track, and the load of a side-band bank.

```bash
scripts/ci/walk-film.py korout_field_door_hop --pad 5-200:UP --frames 700 --audio
scripts/ci/field-sound-films.py --iso <scratch disc> --out captures/films/field-sound   # the committed set
```

| Side | Columns | Read from |
|---|---|---|
| Retail | `scene`, `word`, `req`, `loaded`, `sflags`, `stage` | the scene name `0x8007050C`, the track word `0x8007BAC8`, the swap poller's pair `0x8007BAB8` / `0x8007BA9C`, the sound flags `0x8007B750`, the poller's stage `gp+0x744` |
| Retail | `f_open`, `f_flags`, `f_off`, `f_vol` | the field-BGM source `0x8007052C` `+0x8`, and its libsnd sequence's play flags `+0x98`, read offset and volume `+0x58` |
| Retail | `mv`, `cv` | the sounding voice records (`0x801CDB50 + i * 0x36`, `+0x6` non-zero) as two 24-bit masks, the score's and the cue slot's (owner `+0x10 == 0x21`) |
| Retail | `side_req`, `side_ack`, `side_stage` | the side-band pair `0x8007BABC` / `0x8007BAA0` and its stage `gp+0x748` |
| Retail | `pager` | the field pager's state word `_DAT_801F2734` |
| Retail | `av` | the staged volume registers of the sounding cue voices `16..21` (`0x801CE080 + voice * 16`), `voice:left:right` |
| Both | `b_flow`, `b_state`, `b_side` | a fight's command flow `ctx[+0x6]`, action state `+0x7` and side-band stage `+0x276`; `-1` outside a fight |
| Engine | `word`, `track`, `playing`, `swap`, `vol` | the host's track word, the director's attached track and its sequence's volume, whether a swap is in progress |
| Engine | `mk`, `ck`, `mv`, `cv`, `fired` | the tick's key-ons and the sounding voices by bus, and the cue ids that the scheduler started |
| Engine | `side_req`, `side_ack` | `World::side_band_pair` |
| Engine | `pager` | the typing box's window phase as that state (`WindowPhase::retail_state`), `1` with no box |
| Engine | `av`, `s_off` | the same voices' volume registers; the byte offset of the event the sequencer waits on, counted as `f_off` is |

The engine side starts its session with the hosts' audio director and no real sound output
(`LEGAIA_RC_WALK_AUDIO`), and prepares it in the same way as the audio sweep. It then runs the audio
frame once a tick (`audio_sweep::film_frame`) and mixes one video frame of samples, so that the
sequencer and the voices run on their own clock. Without the flag, the engine's music columns are
`-1`.

`LEGAIA_RC_WALK_WAV=<path>` also writes that mix to a 44.1 kHz stereo WAV, after the score is moved
to the position that it has in the state; the PCM oracle's [mix
channel](../subsystems/audio/pcm-cast-core.md#seats-of-the-mix-channel) reads a field state through
it.

An `--audio` film also starts the score at the state's position (`LEGAIA_SEAT_SCORE_FILM`), so the
two sides' read positions can be compared. In some states the source plays another track than the
one in its track word, for example after a door that kept the music. Such a film starts with the
track that is playing.

### Edges that are paired

The report pairs each retail edge with the engine's nearest edge of the same kind:

| Edge | Retail | Engine |
|---|---|---|
| `word` | the track word changes | the host's word changes |
| `swap` | the requested and the loaded track start to differ | a swap starts |
| `close` | the source's open word is cleared | the track is detached |
| `attach` | the source is open and its sequence's play flag is set | the attached track changes |
| `key` | the first new score voice after an attach, on the vsync its KON is flushed | the first key-on on the score's bus after an attach, moved by one row |
| `stop` | the source stays open and its sequence stops | the attached track stops playing |
| `side` / `ack` | the two words of the side-band pair become different, and equal again | the same pair |
| `amb_on` / `amb_off` | any of cue voices `16..21` sounds for six vsyncs (the loop of a placed emitter), read from the voice record's `+0x06`, the envelope that the flush read last | the same voices on the cue bus, each counted as sounding for two rows after its envelope reaches zero, as the driver sees it |
| `cuekey` | a cue-slot voice record starts to sound, one edge a voice | key-ons on the cue bus since the last row, one edge a voice: a ring cue's, a screen's blip and an emitter's alike |

The two `key` columns describe the same flush and differ by one row. Retail's calc stages the
note-on, raising the voice record's `+0x6`, and the next calc's head flush writes the KON (`jal
0x80065BAC` at `0x80062FDC`); the film samples ahead of each vsync's calc, so the record shows on
the flush's vsync. The port writes its KON at the end of the vsync on which the note-on fired, so
its key-on row is one vsync earlier ([open threads](../reference/open-rev-eng-threads.md)).

Other pairing rules:

- Retail's `attach` is the play flag and not the open word, because the poller opens the source on
  one pass and plays it on the next
  ([audio](../subsystems/audio/bgm-swap.md#the-swap-takes-a-settle-and-a-read)). Pairing the open
  with the engine's attach would hide a frame.
- During one cue, a cue-slot record can be cleared for a vsync and set again. A bit that was set
  within the last three rows therefore counts as the same key-on.
- An emitter's first vsync often reads as one sounding row, one silent row and then the loop,
  because the record is cleared once behind the key-on. The start is dated on the first of these
  rows, the key-on itself, and not on the row where the loop settles.
- If the engine has no ring push for a retail cue, the cue is paired with the scheduler's key-on for
  that id.
- Retail's `cuekey` does not show a cue whose voices are still sounding from the last one. Their
  records are never cleared, so there is no edge, and the engine's key-ons are counted as extra. In
  `uru_p2_31`, voices `22` and `23` are still sounding from `1514` when cue `0x205` comes on vsync
  `1678`; an exec watch on `FUN_80065034` and `FUN_8006B854` shows retail keying both.
  `noaru_p2_31`'s `25` extra keys are the same case: cue `0x207` sounds fifteen times between vsyncs
  `6756` and `7290` on voices `22` and `23`, and a census of `FUN_80065034` over that span
  (`autorun_keyon_census.lua`) counts retail's `30` calls on the vsyncs the engine keys them.
- The cue column is read for sixteen vsyncs after the end of the field, because the battle-start cue
  comes there.

Two periods are left out of the pairing:

- **The load of the field init** (all in game mode `2`). The script's first run stores the word and
  the side-band request, and the poller's pairs become different and equal again, all during one
  black screen. Only the close, the attach and the first key are paired there, on both sides.
  A cue id pushed into retail's ring during the load is left out when its slot is empty on the first
  field vsync. The init runs the scene's move scripts, and their op `0x1D` (`0x80023688`) pushes
  `map03_concnow`'s `0x205` (vsync `211`) and `jouind_p2_4`'s `0x20C` (`2754`). Nothing reads the
  ring during the init, and the first field frame ages the ring (`FUN_8001698C`) before it plays
  from it, so neither cue sounds. The port drops the same cues in `World::settle_load_cues`.

  The engine's load can end a few vsyncs after retail's, so an engine edge up to twelve vsyncs past
  retail's last load vsync is not reported as extra. It still pairs with a retail edge of the same
  kind and value, because a scene can make a request on its first field vsync, as `uru` and `jouind`
  do.
- **The fight**, for a film that continues into one. The film is scored up to the vsync on which
  retail leaves the field's modes (`2`, `3`, the menu overlay's `0x17`), because the battle's own
  cues use another queue.

In a film that presses Cross repeatedly to page the dialogue, the cues also depend on the timing of
the dialogue. If a box closes a few vsyncs sooner in the engine, it takes an earlier press, and the
offset of every later cue changes by the interval between presses. In such a film, look at the order
and number of cues first, and then at the offsets relative to the last box.

### Score position and emitter levels

Two checks compare values instead of edges:

- **Score position.** For every vsync on which retail's read cursor advances, the report takes the
  nearest engine row that waits on the same event. The lag shows whether a menu, a box, a door or
  the start of a fight delayed the music, skipped part of it or started it again.
- **Emitter levels.** For every vsync on which retail sounds a placed emitter, each voice's left and
  right volume registers are compared with the engine's within six vsyncs. The two sides' passes can
  start up to a frame step apart, and a level changes once a pass.

<a id="a-fight-in-a-film"></a>

### A fight in a film

`--audio` stops scoring at the vsync on which retail leaves the field. `--fight` continues through
the fight and the return: the battle-start cue, the silence after it, the battle score's first
voice, every cue pushed in the fight, and the field's track and first key-on after the return.

```bash
scripts/ci/walk-film.py karisto_sol_pre_encounter --audio --fight --frames 1400 \
    --pad 5-200:UP,520-524:RIGHT,560-564:LEFT    # a step into a random fight, Run, Yes
```

The film's `b_flow`, `b_state` and `b_side` columns show the vsync of each step of the fight on both
sides. Compare the command flow before the cues: when one side opens its prompt later, or takes one
press fewer, every later cue belongs to another turn. Hold each press for six vsyncs. Retail reads
the pad once a battle frame, so a press of three can fall between two frames and be missed on one
side only.

After the first turn of a fight, the cues no longer pair one by one. The two sides make a different
number of `rand()` draws, so the turns differ. Compare what does not depend on the draws: the start
cue, the silence, the first voice of the battle score, the menu's blips, the victory theme and the
field track's return.

With `--audio`, the engine's fight waits for the pad and uses the hosts' battle step
(`BootSession::step_battle_presentation`), so sounds that do not go through the ring are played too.
In this film the first field frame after the fight is on vsync `1268`:

| Edge | Retail | Engine |
|---|---|---|
| battle-start cue `0x1F` | `46` | `46` |
| the field's last voice ends | `61` | `57` |
| the battle score's first voice | `179` | `179` |
| the round prompt's Run and its confirm, `0x20` each | `522`, `564` | the same |
| the field's track plays from its start | `1213` | `1214` |
| its first key-on | `1229` | `1230` |

In the engine the first field frame is on `1269`, one vsync late. Running away waits for the CD drive twice:

- **In action state `0x0B`.** The round start's pick raises the side-band stage `ctx[+0x276]` on
  vsync `501`, but the drive is still on the [fight's opening
  reads](../subsystems/battle-stage-camera/intro.md#reads-behind-the-opening) (`DAT_8007BD71`
  reaches `0xFF` on `543`). The two slots are loaded by `615`, so a player who runs from the first
  prompt within a second has to wait for them.
  The last read ends on `537`, and the loader stores `0xFF` two passes later (step `14`,
  `0x80052684`). Its next pass is the first through the `0xFF` arm (`jal 0x801F17F8` at
  `0x80052750`) and only asks for the slot. The slot's read is issued on the pass after that, on
  `548`. The port goes through the same passes, one for each battle pass (`battle_load::LoaderWalk`).
- **In the teardown read.** `ctx[+0xB]` stays set for `207` vsyncs here, at three a pass, and for
  `190` on `rugi`, at two ([escape
  exit](../subsystems/battle-round-loop/case-notes.md#escape-exit)). The loader advances one state a
  pass, and so does the port's. Its last read fills the largest free heap block, up to `197` sectors
  (`FUN_8002B790` at `0x801F6F08` of PROT 0978; `145` on `rugi`, `144` here).

### The film set

[`film-sets/field-sound.txt`](../../scripts/ci/film-sets/field-sound.txt) lists the set and
[`field-sound-films.py`](../../scripts/ci/field-sound-films.py) runs it, with the retail side cached
under `captures/film-retail/_w69-field-sound/`. Its table has one row for each film: the cue pushes
(retail's count, paired, widest offset, retail-only, engine-only), then the audible edges (`close`,
`stop`, `attach`, `key`), the script-side ones (`word`, `swap`, `side`, `ack`) and the emitter's
(`amb_on`, `amb_off`) the same way.

### Results of the set

Offsets are engine minus retail, in vsyncs. `0` is the same vsync.

- **Score position.** Every film of the set keeps the score within one vsync of retail's read
  position, across doors, swaps, the inn's replay, boxes, chests and the start of a fight.
- **Track swap.** A committed swap plays three passes after its commit. `kor5` `P2[5]` closes the
  old track on vsync `41`, opens the source on `47` and plays on `50` at frame step `3`; `garmel`'s
  pre-Songi commit closes on `32` and plays on `38` at step `2`. The offset of the engine's attach
  and first key-on is `0` in both.
- **Side-band load during a scene.** Its steps are counted in game frames. `nilboa`'s Delilas intro
  requests `2093` on vsync `313`. The first passes are on frames of `4`, `3` and `3` vsyncs, the
  read runs `323..379`, and the acknowledge comes on `383`, `70` vsyncs after the store. The record
  that waits for it then stores the track word on `395` and plays its hop cues on `603` and `605`.
  The engine's offsets are `-1`, `0`, `0` and `0`.
- **A door that restarts the music** fades it during the load. `korout` into `kor`: mode `2` on
  `105`, the sequence's volume stepping `107 -> 1` from `108` to `214`, the source closed on `235`,
  the new track playing on `291`, its first key on `307`, the side-band bank acknowledged on `345`
  and mode `3` on `346`. The engine's volume goes through the same steps. Its close, attach and
  first key have the offset `-2`, because the walk out of the door already has this offset. `korb2`
  into `doman`, `juui1` into `rugi` and `dolk` into `map01` have the same `55` vsyncs from the
  attach to mode `3`, and the engine's attach is within three of each.
- **A door that uses sub-op 6** changes no sound. During the loads of `map01`'s Genesis Tree record
  into `vozz` and of `koin2`'s door into `kor`, the source stays open and playing, and neither side
  closes, attaches or keys.
- **Paged dialogue** has retail's timing when the pager's rest and press rules
  ([mes](../formats/mes.md#between-two-boxes-the-collapse-and-the-rest)) are followed. `garmel`'s
  pre-Zeto cue and `kor5`'s late cues are on retail's vsync, `garmel`'s commit is three off, and a
  three-page town talk reaches every page wait within a vsync over three talks. With repeated
  presses, a small difference in timing before a box becomes larger, so these films also test the
  field frame-cost model: `nilboa`'s intro pairs its thirteen cues within two vsyncs.
- **Inn stay.** It stops the track and plays it again. `retock`'s stay starts the timed release on
  vsync `142`: the volume goes `107 -> 16`, the sequence stops on `240`, plays again on `356` and
  starts its first chord on `372`. The frames during the read of the rest clip take four vsyncs
  each. The last of them is the frame in which its `Pause` falls (`734` hblanks on a `--cd-trace`
  recording, the `Pause` `2.5` vsyncs in), so the frame of the replay takes four as well. The engine
  calculates the cost of that frame from the position of the read at the start of the frame, also
  when it recalculates the cost (`World::field_cost_open_xa_left`). The stops, replays, chords and
  confirm cues of both stays have the offset `0`.
- **Placed emitter at a door.** Rim Elm's shore loop (cue voices `18..20`) goes silent on vsync `32`
  as the player walks into a house, and the engine's within a vsync of that.
- **Start of a random fight.** The start cue is stored during the battle intro.
  `karisto_sol_pre_encounter` leaves mode `3` on vsync `39` and stores `0x1F` on `46`; the
  engine's intro stores it on `43`. The film reads the engine's battle cue queue while the intro
  runs the frame, because the cue goes through that queue and not through the ring.
- **A chest, a picker confirm and a shop's cancel** have the offset `0` (`chest_open_trace_pcsx`
  `0x2D` and `0x2C`, `retock_inn_stay_prompt` `0x20`, `shop_arms_root_retock_retail` `0x37`). The
  shop's cancel is Circle; Triangle closes it in the port only.

#### `garmel`: the pre-Songi box

Both cues of this box come eight vsyncs late in the engine. Retail's box opens on vsync `118` during
a press, and its frames there cost `263` to `269` hblanks. The opening call (state `2`) therefore
uses up that press. The next press skips to the end of the page (`0x0D` on `126`), and the one after
turns it (`0x19` on `132`, the collapse from `134`). The engine's passes start on the same vsyncs as
retail's through the film, but it reads the first press a frame later, types the whole page (`0x0D`
on `128`, the wait on `134`) and turns it with the press at `140`.

[Which call reads a press](../formats/mes.md#between-two-boxes-the-collapse-and-the-rest) depends on
the cost of the frame before, compared with `263`, and retail's two frames there cost exactly `263`.
Without the measured figure for the work outside the passes the engine calculates
`250..251` for those frames, a hblank under the `252` that takes the vblank.
The interpreter's work for them is `252..254` (`captures/film-retail/_w80-s1/songi_box`). With
the measured figure (`field_cost_other_measured`, on by default, [the derived
model](../subsystems/engine/derived-frame-cost.md)) both cues are on retail's vsync.

#### The end of an emitter's loop

The engine's `cv` column counts each cue voice as sounding for two rows after its envelope reaches
zero, to match retail's column. Retail's `cv` is the voice record's `+0x06`, the `ENVX` that the
flush read last (`FUN_80065BAC`). A key-on raises it as it is staged, a key-off leaves it
(`FUN_80067480` clears `+0x00`, `+0x04` and the held mark), and the release that the key-off stages
is written at the next blank's flush.

In `map01`'s revival, for example, the emitter's part is freed on the pass at vsync `556`. The
tone's linear release (`ADSR2` `0x5FCD`) takes `22.3` vsyncs, and the record is zero on `580`, `24`
after the pass. The engine's voice is zero `22` rows after the same pass. One of the two rows comes
from the flush's read. The other comes from the port's voice writes, which are one flush earlier
than retail's. This applies to the whole driver: a ring cue, an emitter and a score note start in
one flush, as in retail, so the timing of a cue against the score is correct.

The remaining differences on the emitter rows come from the start of the passes. `kor5`'s two off
edges have `-3` and `-4` at step `3`, and `map01`'s `-2` comes after retail's four-vsync frame at
`543`.

## The game frame's phase

A save state is taken on one vsync of a game frame that is several vsyncs long, and the length of
the next frames depends on how long earlier frames took (their *cost*). The film copies both from
the state, together with a few values that affect the cost of a frame. As above, only this test does
this.

| Value | Off switch |
|---|---|
| [Phase](#phase-of-the-saved-frame): the vsync of the frame | - |
| [Frame step](#frame-step): the ring of recent frame times | `LEGAIA_RC_NO_FRAME_RING=1` |
| [Cost level](#cost-level) that the model starts from | `LEGAIA_RC_NO_COST_ANCHOR=1` |
| [Walk-region box](#walk-region-box) | `LEGAIA_RC_NO_REGION_BOX_SEAT=1` |
| [Score position](#score-position) | `LEGAIA_RC_NO_SCORE_SEAT=1`, `LEGAIA_RC_NO_SCORE_HANDOVER=1` |
| [Party HUD countdown](#party-hud-countdown) | `LEGAIA_RC_NO_HUD_SEAT=1` |
| [Field Move option](#field-move-option) | `LEGAIA_RC_WALK_RUN=0` / `=1` |

### Phase of the saved frame

Retail's pass runs once every frame step of vsyncs. At the end of each frame, the frame pacer
`FUN_80016B6C` waits with libetc `VSync(step)` (`jal 0x8005FB84` at `0x800171C0`), which stores the
vblank count on return (`0x800797D4`, `0x8005FC8C..0x8005FCA0`). The vblank counter `0x8007A894`
less that value is therefore the number of the vsync within the frame, the *phase*
(`RetailObs::vsync_phase`), and the next pass starts `step - phase` vsyncs into the film.

The engine side sets its game-tick accumulators to match (`actor_vsync_accum` and the same counter
of the CLUT bank): `phase - 1`. For a phase of `0`, it runs no pass on the first vsync. Number of
placements off retail, with the engine's own phase and with the state's:

| Film | Phase | Own phase | State's phase |
|---|---|---|---|
| `conc_field_card_boot` | `0` | `12` | `0` |
| `conc2_field_route_walk` | `0` | `14` | `0` |
| `dolk2_market_noa` | `1` | `9` | `1` |
| `koin1_field_route_walk` | `2` of a step-`3` frame | `5` | `3` |
| `town01_field_card_boot` | - | `5` | `0` |

### Frame step

The step is measured, and is not a constant of the scene. `FUN_80016B6C` puts each frame's time in
hblanks into a sixteen-entry ring (`DAT_80084098`, cursor `gp+0x440`). The longest entry sets the
step. At each of the limits `0xF0` / `0x1FE` / `0x2D0` a frame takes one more vsync, and the step is
at least `DAT_8007B9D8`, which the field init stores as `2` on every field scene and every world map
(`0x801D6990`). If a state is saved a few frames after a slow period, retail keeps the higher step
until those samples leave the ring. In `garmel_zeto_appears_rising` the ring has six samples of
about `450` and, before them, ten clamped ones (`700`). Retail runs ten more frames at `3` and then
`2` for the rest of the film.

The film copies that ring (`RetailObs::frame_cost_seat`, `World::seed_frame_cost_history`): the
history, its cursor, the step bytes `0x1F800392` / `0x1F800393` from the scratchpad, and the newest
sample as the cost of every frame that follows. The engine then calculates each next step by the
ported rule. It waits for the step of the frame that just ran, as the pacer's `VSync(0x1F800392)`
does before it stores the new one. If the newest sample has the clamped value and the step is `4`,
the frame took longer than the `0x2D0` limit, and its cost is set to that limit
(`map01_tree_revival_cutscene` stays at `4`). `LEGAIA_RC_NO_FRAME_RING=1` keeps the state's step for
the whole film.

A film seated on retail's steps waits out the saved frame with the state's own wait byte, and opens
no frame on the vsync on which a longer step first shows: the pacer stores the step at the end of the
frame's work, then waits for at least one vblank (`0x80017120..0x800171C0`).

The ring does not show a cost that changes after the save. `doman_field_card_boot` (`432..449`
hblanks at the save) and `korout_field_door_hop` (`471..496`) start under the `0x1FE` limit and pass
it during their films, and retail's step is then `3`. `field_walled_collision_pin` (`700..718`)
passes `0x2D0`, and its step becomes `4`.

### Films that start with clamped samples

A film with `--seat step` runs the engine on the recording's own frames, and calculates the start of
each frame from its time in the ring. The ring clamps at `700`, so for a film that starts with slow
frames, their times are not known. `recorded_frames` then tries each possible start and keeps the
one that leads to the first measured sample after the clamped ones. If several do, the frame after
the first decides: a frame that takes longer than its own step does not wait, so the next one starts
on the row after its sample. This was the only reason why `conc3_ceremony` and `genesis_map01` were
off.

### Cost of a music install

Installing a music track takes frame time. If retail had finished an install before the save, its
cost must not be added to the film.

- While the engine is set up, it may replay a track swap that retail had already finished at the
  save (its requested and loaded index `0x8007BAB8` / `0x8007BA9C` agree,
  `RetailObs::bgm_swap_in_flight`). Its cost is not counted (`World::forgo_bgm_install_price`).
  Otherwise `vozz_genesis_tree_gala_at_tree` would have step `3` for sixteen frames where retail has
  `2`.

- An install that runs during the set-up while the cost model is off is not counted either
  (`World::tick_bgm_swap`). The model is turned on only for the film itself. The set-up of
  `nilboa_delilas_family_after_pose` installs `2028` before the state's own swap to the next track.
  If its cost were added to the film's second frame, the film would have step `3` where retail has
  `2` until its own commit.

### Cost level

The engine estimates the cost of a field frame from what it draws ([the field frame-cost
model](../subsystems/engine/field-frame-cost.md#the-field-frame-cost-model)). A film starts from the
cost that was measured in the state, its *anchor* (`World::anchor_field_frame_cost`). The cost of
each frame is this level from the ring plus the change that the model has calculated since the
start. Without an anchor (`LEGAIA_RC_NO_COST_ANCHOR=1`) the model runs as in normal play.

The newest sample alone is not used as the level. The time of one frame includes its own interrupts
(several notes of the score at once, the end of a CD read), and the model adds these separately.

| Level | Used when | Example |
|---|---|---|
| median of the ring's newest eight samples under the clamp | by default | `kor4_field_route_walk`'s newest sample is `485`, and the frames after the save measure `471..480`. The `rand()` draws of `doman_field_card_boot` agree for `118` of `139` with the median, `102` with the newest |
| second lowest of those eight | the score's note term is on ([below](#score-position)), because the model then adds the cost of all notes itself, and interrupts only make a frame longer | `kor4`'s median `483` is `11` hblanks over the `472` that its frames have after the save's CD read ends. With the median, the vblank with six notes at vsync `167` passed the `0x1FE` limit, which it does not in retail |
| the newest sample | `LEGAIA_RC_ANCHOR_SAMPLES=1` | - |
| another rank | `LEGAIA_RC_ANCHOR_RANK=<n>`, for experiments | - |

If every sample of the ring is the clamp, `700`, the state's frames all cost more than the ring can
show. Such a ring gives no level, and the film keeps the model's own cost.
On `map01_tree_revival_cutscene` that cost is near `870`; with `700` as the level, the frames after
the scene change were too cheap and the film reached the next scene five vsyncs late.

No film's step changes because of the anchor: in `doman_field_card_boot` and
`korout_field_door_hop`, the model's cost stays under the `0x1FE` limit that retail's passes.

The anchor is taken after the camera and the fog pool match the state's. A copied fog pool has no
fog sheets yet, so the sheets are counted with a walk over a copy of the pool. When the anchor was
taken with an empty sheet list, the `45` sheets of `retona_field_card_boot` looked like a rise in
cost on the first walk.

A still keeps the state's measured step the whole time, also in the process that renders the image
(`LEGAIA_FIELD_FRAME_COST=0`). The model is only an estimate for normal play, where no capture gives
the cost of a frame.

#### Emulator core of the state and of the film

The ring was measured on the CPU core that saved the state, and a film may be recorded on the other.
PCSX-Redux's interpreter counts a cycle for each data access (`Memory::read32` and the writes in
`src/core/psxmem.cc`), but the recompiler loads and stores a constant address through a direct
pointer and counts nothing (`recompileLoad` in `src/core/DynaRec_aa64/instructions.cc`). States that
a breakpoint script saved ran on the interpreter (Lua breakpoints fire only there), and the films
run on the recompiler (`run_probe.sh --fast`).

Played from `korb3_field_walk` with the walk film's own script and pad (recordings
`captures/film-retail/_w80-s2f/korb3_core_{timing,fast}`), the interpreter (`--timing`) measures
`436..446` hblanks a frame and the recompiler `430..441`, so the interpreter is `5..7` higher on the
same frame. The state's ring has `438..447`. With this anchor, `korb3_p2_2` is `7` above the level
of its recording, and the CD read of `korb3`'s BGM swap goes past the `0x1FE` limit.

The [rand films](#the-rand-ratchet) run without an anchor too. With it, `korout_field_door_hop`
agrees for `77` of `142` entries and `stone_field_route_walk` for `83` of `100`; without it both
agree to their end.

The sound films run with the anchor. `field-sound-films.py --play-cost` runs them with the cost of
normal play. The cutscene sound baseline comes from such a run, so its check takes the option. The
field and door sound baselines come from runs with the anchor. A baseline file records which run it
holds (`play_cost`), and `--check` refuses the other. For the door films too the cost of normal play is closer to retail. For the
field films it is not, because the widest cue gap of `kor5_raise` grows with it.

The cutscene films run without an anchor, with the same cost as in normal play
(`LEGAIA_RC_NO_COST_ANCHOR=1`). `cutscene-films.py --state-anchor` uses the state's anchor again.
`cutscene-films.py --film-anchor` (`LEGAIA_RC_ANCHOR_FILM`) takes the anchor from the film's own
frames by the same rank: the samples of the film's opening frames before the player is placed,
without the frame that was running at the save. It is off by default, because it helps some cutscene
films and hurts others (camera vsyncs off retail):

| Film | State's ring | Film's frames |
|---|---|---|
| `korb3_p2_2` | `481` | `302` |
| `uru_p2_32` | `592` | `487` |
| `uru_p2_30` | `27` | `607` |
| `uru_p2_34` | `549` | `791` |

`uru_field_run`'s ring was saved on the interpreter and is `7` hblanks above the recompiler's films
([the cutscene films](../subsystems/cutscene/film-pacing-notes.md)). With the films' own level, the
model's cost for their slowest scenes is `10..13` too low. The ring's higher level hides this.

### Walk-region box

The decoration pass, the ground clamp and the actor cull use the box that the last re-centre stored
(`FUN_800180EC`), which is not always the box of the player's tile. The film copies it from the
state's scratchpad (`0x1F800384..87`, `RetailObs::region_box`) before the anchor.

In `kor5_post_43a_checkpoint`, for example, the box was stored in the temple (`[20, 79, 43, 99]`),
and the player was moved outside after that. A box for the player's tile (`[5, 0, 60, 62]`) leaves
the whole temple out, and the cost is then `91` hblanks against the ring's `220`. With the state's
box, the engine counts the six models that retail draws, and the cost is `232`.

### Score position

With `WorldToggles::field_cost_score_notes` on (`LEGAIA_FIELD_COST_SCORE_NOTES=1`), the film plays
the state's score to calculate the cost of its notes (`World::note_score_vsync`). It runs the track
in the state's libsnd record, vsync by vsync, until the engine's sequencer is at the same position
as the record (the event that its read cursor waits on, with the same `+0x90` left). From there it
runs one vblank a tick (`score_seat::score_timeline`; `pcm_retail` aligns a score the same way).
`engine.cost.csv` writes each tick's count (`score_notes`), which the frame models read.

The notes are then on the same vsyncs as in retail. In `doman_field_card_boot`, frames that include
a vblank with `4` or `5` notes take `10..22` hblanks more than their neighbours at `156`, `182`,
`208` and `235` on both sides. The same is true for the vblank with nine notes at `139` in
`korout_field_door_hop`.

The copied position applies only to the state's score. The session's `ScoreShadow` takes over when
the engine stops that score (the end of a timed release, a commit's release of a held score;
`AudioState::bgm_slot_stops`) or starts a score from the beginning (an install, a replay after a
pause). It counts the notes that the film plays from there. Between a stop and the next install it
counts none, because retail's slot is silent then. Two films show this:

- `koin1b` `P2[5]`'s record installs a new score at vsync `3645`. Its first section starts `8` notes
  at `3746`, which takes `60` hblanks of retail's frame.
- `korb3` `P2[2]`'s release fades and stops its score at `792`, and retail's slot is silent until
  the commit's install at `1130`.

With `field_cost_counted_paths` (on) the shadow is seated on the state's sequence itself and
follows the slot through parks, latches, commits and replays, so neither rule above applies.

`LEGAIA_RC_NO_SCORE_HANDOVER=1` keeps the state's score to the film's end.

### Party HUD countdown

The field party HUD runs in the film as it does in a play host. It starts from the state's own
countdown (`_DAT_801F348C`, `RetailObs::hud_countdown`) and the position that it compares the
player's with (`_DAT_801F3488` / `_DAT_801F348A`, `RetailObs::hud_cached`, `FieldPartyHud::seat`),
so its panel appears on the same vsync as in retail and its cost is added to the frame that builds
it (`World::note_field_hud_drawn`).

If the state's own frame builds a panel, the panel is set before the anchor is taken, so that the
level includes it. Without this, `stone_field_route_walk` counted its readout twice, passed the
`0x2D0` limit and had step `4` (`221` clip-cursor rows off).

### Field Move option

A held pad walks at the speed of the Field Move option that the state was saved under (`0x800846CC`,
Walk `0` / Run `1`, which the walk code XORs with the run button, `World::field_run_active`). The
film copies it (`RetailObs::field_move_run`); most of the library's states were saved under Run.
With the engine's default, Walk, the player moves `8` units a vsync where retail's moves `12`
(`stone_field_route_walk`, `balden_field_route_walk`, `tunnelc_field_route_walk`). This looks like a
speed defect, but only the setting is different.

With the option copied, the distance per vsync matches retail's on step-`2` and step-`3` scenes
alike (`stone`, `kor3`, `koin6`, `balden`, `deroa`, `tunnelc` under Run; `first_town_interactive`,
`bubu2`, `uru2`, `nilboa` under Walk). `--run` / `LEGAIA_RC_WALK_RUN=1` forces Run and `=0` Walk.

### Pacer columns

The retail recorder writes the pacer's values on each vsync: `ring_cur` (the slot that the next
frame stores to), `frame_cost` (the newest frame time) and `step` (`0x1F800393`).
`LEGAIA_RC_WALK_COST=1` writes the engine's values. `engine.cost.csv` has each tick's
`World::field_frame_features`, step and cost. Some columns count the models drawn, and the objects
and primitives that a raised `+0x42` sends through the clipping code. Each column from
`emitter_cycles` on has one term of the cost: the player's walk, the party panel, the dialogue box,
and the scroller, cycler, light and other parts by what they did. A row has the values from which
the next cost would be calculated, so on the vsync on which a frame starts it describes that frame
before its tick. `engine.ring.txt` has the state's own ring. The model is fitted on these two files.

<a id="the-clone-log"></a>

### The clone log

`LEGAIA_CLONES=1` makes the recorder write `walk_film_clones.csv`: every live after-image (op `4C
14`) on every vsync, in list order, with its position, angles, clip cursor, fade fraction and
colour. `LEGAIA_RC_WALK_CLONES=1` writes the engine's `engine.clones.csv` in the same columns. Yaw
is written as stored in the node, so compare it modulo `0x1000`.

<a id="where-a-film-parts"></a>

## Finding the cause of a difference

When the `rng` column of a film parts, some routine in the engine drew more or fewer random numbers
than in retail.
[`autorun_field_rand_callers.lua`](../../scripts/pcsx-redux/autorun_field_rand_callers.lua) finds
the routine: it counts the calls of the `rand()` thunk `FUN_80056798` by return address, a vsync at
a time, and also writes the fog pool (`fog_pool.csv`, the rows that `LEGAIA_RC_WALK_FOG=1` writes on
the engine side). Run it on the film's state up to the vsync on which the column parts. The field's
callers:

| Return address | Consumer | Draws |
|---|---|---|
| `0x801D61CC`, `0x801D61E8`, `0x801D6200` | the ambient emitter `FUN_801D6058`, scene arm | `72` a pass: twenty-four candidates, three draws each |
| `0x801D6214`, `0x801D622C`, `0x801D6238` | the same arm's bursts | one for a burst's size, two for each of its points |
| `0x801D629C..0x801D6560` | the fog spawner `FUN_801D629C` | five for a record that it creates, two for one that the overworld depth test drops, none for one that it rejects |
| `0x801D371C`, `0x801D4600` | the move-VM extension `FUN_801D362C`: an ambient part's random operand | one an op |
| `0x80038C74`, `0x80039080` | the scripted-motion VM `FUN_80038158`: a wanderer's stream | one a decision |

### Films that part before their end

The probe was run at the first pass that differs, for each film that still parts before its end.
There are two causes:

| Cause | Films | Kind |
|---|---|---|
| A wanderer's stream is at a different point than in the state. At the save, flat `21` is in its prologue's turn `38 80 3C` (`+0x54` at `39` of `60`) and its stream waits for the turn ([below](#a-turn-in-flight-at-the-save)) | `doman_field_card_boot` | engine (the turn) and seed |
| The measured step changes inside the film | `korout_field_door_hop`, `field_walled_collision_pin` | retail's frame time |

With the [frame-step ring](#frame-step) copied, the timing of the passes is the cause only in the
last row. In every other film whose emitter draws on each pass, the passes start on retail's vsyncs
up to the pass on which the film parts.

### Rules that made films agree

The numbers count the draws that agree, first without the rule and then with it, out of the film's
total.

| Rule | Films |
|---|---|
| Within a pass, the ambient parts run before the placements ([field-ambient-fx](../subsystems/field-ambient-fx.md#the-part-pool-and-the-halted-part-free)). In the other order each wanderer draws the value that a part gets in retail | `koin6_field_route_walk` (`13` to `91` of `91`), `balden_field_route_walk` (`58` to `150` of `150`); every placement in both has retail's heading and position for the whole film |
| The fog emitter is centred on the camera translation, not on the player ([field-ambient-fx](../subsystems/field-ambient-fx.md#mechanism-4---the-ambient-particle-emitter)) | `taiku2_field_door_hop` (`51` to `150` of `151`), `rikuroa2_field_door_hop` (`46` to `150`), `rikuroa_field_cave_exit_arrival` (`71` to `150`), `map01_tree_revival_cutscene` (`2` to `76` of `76`), `s2_rimelm_town01` (`5` to `17` of `18`) |
| A part spawned by op `0x25` makes its first run inside the op, so its draws fall between its parent's ([field-ambient-fx](../subsystems/field-ambient-fx.md#fan-out-and-loops)) | `uru2_field_door_hop` (`1` to `100` of `101`), `jagaroom_field_door_hop` (`4` to `38` of `38`), `vozz_ozma_hatching_crawl` (to its end) |
| The fog walk uses the smoothed camera offset from the state ([below](#fog-walk-inputs)) | `teien_field_run` (`38` to `100` of `101`) |
| When an object passes a touch on to a placement, every stream stops on the pass of the touch. On the next pass the placement's record sets the engaged bit at its own node, so the streams before it still run (`World::ambient_engage_handed_free`) | field-sound `inn_stay` (`447` to `515` of `516`; the keeper takes the inn counter's touch on vsync `503` and starts its record on `505`) |
| A fog record whose draw is in progress at the save is still allocated ([below](#fog-walk-inputs)) | `son_arrival_from_doman` (`4` to `13` of `17`, up to the scene load; [the rand ratchet](#the-rand-ratchet) counts across it) |

The probe's `spawner_calls.csv` (every spawner entry with its tile, the walk-region box and the
emitter's span) identified the emitter's centre: on `taiku2` the box and span matched on both
sides, and the tiles did not.

The spawn order matters on `uru2` because its splash (record `0x6A2`'s `25 0C`) tests a flag for its
second spawn, and three random picks choose the flag. When the child ran after the parent's whole
pass, the picks got other random values, and the second spawn took the other branch.

#### Fog walk inputs

**Camera offset.** The fog walk subtracts the smoothed camera offset `_DAT_8007BCAC` from a record's
height before the player-box test that ages the record twice (`FUN_8003F3FC`,
`0x8003F64C..0x8003F710`). The film copies the word (`RetailObs::fog_offset`;
`LEGAIA_RC_NO_OFFSET_SEAT=1` keeps the engine's). The engine's short run before the film leaves it
at the per-scene initialiser's `0x3C`, still easing down, while `teien_field_run` has `0`. With
`0x3C`, slot `79`, at height `-112` under the standing player, is outside the box, ages at half
retail's rate and stays alive a pass longer. The pool is then full when retail's spawner places a
point.

**Record being drawn.** The walk clears a record's alive byte `+5` at `0x8003F734`, after its age
and drift are stored, and then ORs in the on-screen result of each half (`0x8003F79C`,
`0x8003F7DC`). A record whose byte is still zero goes back on the free stack at `0x8003F800`. An
allocated record with the byte at zero is therefore the one that the walk was drawing at the save
(`retail_fog_in_flight`), and the film counts it as alive and already stepped. In
`son_arrival_from_doman` this is slot `52`. The live word is `46`, and the records that were already
stepped and are still alive are below it. If the record were dropped because of its alive byte, the
engine's pool would have one fewer than retail's.

<a id="a-turn-in-flight-at-the-save"></a>

### A turn in progress at the save

When a placement's own script starts a turn with a time budget (`38 <op0> <op1>`, `op1 & 0x7F`
non-zero), its halt bit is set. The walk kernel `FUN_8003774C` turns the actor from the next tick
(its case `0x38`). The turn ends when the budget less `+0x54` is at most the frame step, and the
kernel then clears the bit. The actor tick runs the kernel before the ambient stream (`0x8003BD50`,
`0x8003BD98`), and a stream whose `+0x8A & 1` is set waits while the bit is set
(`0x800381BC..0x800381C8`).

The port starts the kernel's turn for a placement's own op (`World::arm_npc_rotate_leg`), and the
end of the turn clears the bit. Without the turn the bit would stay set, and `doman`'s flat `21`
would never wander.

If the state was saved during a turn, the film copies how far it has gone (`RetailObs::held_turns`,
`World::seed_npc_turn`), because in the engine's own run the turn starts and ends long before the
film. `LEGAIA_RC_NO_TURN_SEAT=1` keeps the engine's. Flat `21`'s first draw is then at vsync `101`
against retail's `103`, a frame early, so the film parts there. If the placement did not move at
all, the film would agree to `103`, but only because the placement would never draw.

A straight walk that a record gave to an actor (`B7 <id>` / `C1 <id>`) is copied in the same way:
the units spent, `+0x54`, and the position (`RetailObs::held_walks`, `World::seat_npc_walk_leg`).
It is copied only onto a walk with the same operands that the engine also has in progress.
Each frame spends as many units as its step, so a save after one frame of another length stands
between two of the engine's positions. The giant of `edstati3` is eight actors walking together, and
at the save they stand at `x 7332` with `494` units spent, where the engine's stood at `7336`.

## Menus and shops in a film

Menu and shop states are filmed as a play host runs them. The test differs from a walking film in
these points:

- **Select opens the menu.** Retail's menu accept opens the menu on Select as on Triangle
  (`FUN_801D01B0`, `0x801D0258..0x801D0284`). The hosts use Select for a settings shortcut, so the
  film's session uses retail's mask (`RETAIL_MENU_BUTTONS`; `LEGAIA_RC_NO_SELECT_MENU=1` keeps the
  hosts').
- **The menu overlay runs.** A shop or prize-counter state opens its screen in the menu overlay, and
  the film runs the overlay. The field does not move under a screen that suspends it, and button
  presses go to the screen. A screen that the field VM opens gets no press on its first step.
  `LEGAIA_RC_NO_OVERLAY=1` ticks only the field.
- **The screen is complete before the film starts.** A shop state's screen is run past its fade and
  the menu overlay's load wait before the first vsync, because retail's film also starts on the
  complete screen. Its sounds go to the film's `cues` column. The pause menu's own sounds come from
  the host and follow [the hosts' rule](#sound-cues).
- **The merchant's talk stays open.** A shop state is saved during the merchant's talk, with its
  record waiting on the op `0x49` that opened the shop (`retock`'s Arms Shop keeper, flat `59`,
  cursor `91`). The film restores that talk (`retail_engaged_talk`, `World::seed_engaged_talk`), so
  the record continues after the op when the shop closes, and the scene's wanderers stand still
  until then, as in retail.

Without the talk, `shop_leave`'s ten wanderers walk off at vsync `122`, and the keeper does not turn
for his closing line. With it, one row of the keeper's turn is off, because of the film's game-frame
phase.

Camera and position rows off retail: `0` in the `conc` menu film opened with Select (`556` without
these steps), and `0` in the `retock` shop film (`336`), with its seven cues paired.

`LEGAIA_RC_WALK_FADES=1` writes `engine.fades.csv`, with one row for each tick: whether a
menu-overlay screen keeps the field black (`covered`), and each full-screen fade quad as
`abr:RRGGBB`. For retail, use the film's screenshots (`LEGAIA_SHOT_EVERY=1` with `LEGAIA_SHOT_FROM`
/ `LEGAIA_SHOT_TO`). Their mean brightness shows the vsync of each step of a fade. On `shop_leave`
retail's screen is black through vsync `136` and all but black on `137` and `138`, gets one step
brighter every second vsync from `139`, and is clear on `151`. The engine's rows are uncovered from
tick `138`, and the fade is `0` on `150`.

<a id="what-the-menu-sound-set-reads"></a>

### Menu sound set

[`film-sets/menu-sound.txt`](../../scripts/ci/film-sets/menu-sound.txt) films shops, the prize
counter, item and spell use, a picker and the doors that a menu leads to. It prints a report and has
no baseline. The shop films (buy, sell, equip, back), the prize counter, the quiz, the town's pause
menu and a walked door after a menu visit pair every cue on retail's vsync. The score's read
position stays within one vsync of retail's on every film, so no screen delays the music, skips part
of it or starts it again. After the loads of the two doors, the offset is that of the load (`4` and
`6` vsyncs). Notes on the others:

- **Item and spell use.** Retail's column shows an extra cue `0` for each use. The apply screens
  call `FUN_80035BD0(0)` on the slot that the picker's `0x36` went to and push `0x25` (or the
  refusal `0x23`) into the next, and descriptor `0` is silent outside a battle ([the closed
  slot](../formats/sfx-table.md#the-ring-is-two-arrays-aged-by-one-function-and-drained-by-another)).
  The port removes the pick sound instead of overwriting it, so these rows are counted as
  retail-only (`menu_use` `1`, `menu_incense` `4`, `menu_heal` `7`), but there is no audible
  difference. An item's two applies (`FUN_801D8308`, `FUN_801D7FF8`) overwrite on the confirm's call
  and push `0x25` from the next call's sub-state (`0x801D84B8`, `0x801D8120`), one vsync later at
  the menu's step `1`. The port keys it there too (`PauseItemsSession::use_cue_pending`, both
  hosts), and `menu_use` pairs its `0x25` at `0`. A spell's cast and the Incense Yes push theirs on
  the confirm's call.
- **Picker answer.** It sounds on the vsync of the confirm. `doman`'s quiz pushes its confirm `0x20`
  and the record's `0x206` on one vsync: the commit stores the pager's `0` / `3` / `6` / `9` as a
  page's press does, so the dialog SM takes the option's jump (`FUN_80038050`, `0x27..0x2A`) and
  runs the branch in the same call (`FUN_80039B7C`, `0x80039BB4..0x80039C8C`). The port's talk and
  prop runners also continue into the branch on the commit's call, and the film pairs all seven cues
  at `0`.
- **Door of Light.** The engine is three vsyncs early from the load on. The old score's fade, the
  close, the attach and the new score's first key are all at `-3` (retail's close is on vsync
  `609`), and the film already has this offset when mode `2` starts.
- **Door of Wind.** The calculated cost of the lift is too low, by one frame step. Of the forty-four
  game frames between the door's cue and the wind's loop, retail runs nine at four vsyncs and the
  port runs all of them at three, so the loop, the close, the attach and the first key are at `-9`.
  The frames are otherwise the same. The missing cost is that of the overworld during the lift.

## Cutscene films

A cutscene can be filmed from any state of its scene. `--poke V:X:Z` places the player at a world
position on vsync `V` on both sides (`LEGAIA_POKE`, `LEGAIA_RC_WALK_POKE`), so the cutscene starts
from its own walk-on tile and its own flag checks. Nothing else is written. The recorder takes a
fourth field, `V:X:Z:H`, for the heading. `--page N` presses Cross once the pager has been on a
state that waits for the pad for `N` vsyncs; `LEGAIA_PAGE_TO` is the recorder's last vsync for those
presses, for a screen that a scripted pad controls afterwards. Do not press at a fixed interval. A
press every eight vsyncs can keep missing frames of four vsyncs, and `korb3` `P2[2]` looked like a
softlock for this reason.

```bash
scripts/ci/cutscene-films.py                                  # every cutscene with a cached retail side
scripts/ci/cutscene-films.py --only jiji_p2_7 --ops           # one cutscene, each op its lag changes on
scripts/ci/cutscene-films.py --record --iso DISC              # record the retail sides the cache lacks
```

The set is [`film-sets/cutscene.txt`](../../scripts/ci/film-sets/cutscene.txt), with the retail side
in `captures/film-retail/cutscene/<film>/`. `--set FILE` scores another list, with its recordings
under `--cache DIR`: [`cutscene-story.txt`](../../scripts/ci/film-sets/cutscene-story.txt) lists the
long story scenes, and the full gate runs it as `cutscene-story-films` against
[`cutscene-story-baseline.json`](../../scripts/ci/cutscene-story-baseline.json). A line of a list
may end with a pad schedule, which both sides press. `--library` and `--manifest` name another
save-state library and its manifest, for a state that is not catalogued yet. A list other than the
set can have its own baseline, named with `--baseline FILE`. Without one, the run only prints its
results.

A film places the player at `X Z`. `X Z:H` gives a heading too, which also moves the camera's focus
and opens the map window. A film that starts from a state saved in the frame's prologue
(`FUN_8001698C`) still has to run that frame's passes, so the engine starts it one vsync in
(`RetailObs::frame_owed`).

`--seat step,rand` runs the engine on the recording's own frames, to find the cause of a mismatch:

- `step` starts every engine game frame on the same vsync as in retail (from the pacer's ring
  cursor), with the recorded length. It also ends a movie, and the load after it, on retail's
  vsyncs.
- `rand` writes retail's random seed before each tick.

A run without `step` still takes one thing from the recording: how long a movie plays
(`LEGAIA_SEAT_WALK_MOVIE`). The engine's own script starts the movie, and the load behind it is the
engine's. The film runs no decoder, so without this the movie never ends, and the engine stays in the
scene before it. `LEGAIA_DIAG_WALK_PARTS=1` writes `engine.parts.csv`: the program counter, wait and
loop counters of every move-VM part on every tick, to compare with the part's node in a retail state.

A mismatch that goes away is a frame-cost or a random-stream error. One that stays is in the script
order, the camera or the actors. `--check` refuses a seated run.

The report has one row per film:

| Column | Counts |
|---|---|
| ops | how many of retail's stops of the record's program counter (`+0x9E`) the engine also makes; a stop of one vsync inside a frame is counted for retail only |
| last, widest | the engine's lag in vsyncs on the last op both made, and the largest |
| camera off | vsyncs on which any of the eight camera words differs, by any amount |
| place, turn, clip | rows of the characters, at the same op, that are more than `32` units or `64` of `4096` off, or have another clip |
| cues | the cue ring's pushes: retail's, those that pair, and those that only the engine makes |

A lag that grows through a record comes from the [frame
cost](../subsystems/engine/derived-frame-cost.md): retail runs a frame at step `3` where the model
gives `2`. A lag that jumps on one op comes from that op.

The first vsyncs of a film are affected by the placing of the player. If the new position has
another floor height, the player glides to it, and retail's camera follows him for one step before
the record takes control of it.

### The cutscene ratchet

The set is checked against [`cutscene-baseline.json`](../../scripts/ci/cutscene-baseline.json),
and the [full gate](build-and-test-speed.md#the-full-gate) runs it as `cutscene-films`:

```bash
scripts/ci/cutscene-films.py --check --out target/cutscene   # engine side against the cache, then the baseline
scripts/ci/cutscene-films.py --propose /tmp/cs.json          # a candidate baseline
scripts/ci/cutscene-films.py --self-test
```

A film's row in the baseline has:

- the stops that the engine makes (`made`, which may not fall),
- the lag on the last op that both made (`last`, whose magnitude may not rise),
- the widest lag and the number of vsyncs on which the camera differs (which may not rise),
- whether both sides visit the same scenes.

`--check` never records, and it needs every film of the set. It fails on a film with no cached
recording, no engine film or no op made, and on one scored against another recording than the
baseline's (a digest of the retail `walk_film_actors.csv`). A looser value needs a
[`baseline-loosenings.toml`](../../scripts/ci/baseline-loosenings.toml) entry. The run prints the
set's totals: the sum of `|last|`, the sum of the widest lags and the share of vsyncs on which the
camera differs.

## The field sound ratchet

The sound set is checked against
[`field-sound-baseline.json`](../../scripts/ci/field-sound-baseline.json), and the [full
gate](build-and-test-speed.md#the-full-gate) runs it as `field-sound-films`:

```bash
scripts/ci/field-sound-films.py --check --out target/field-sound   # engine side against the cache, then the baseline
scripts/ci/field-sound-films.py --propose /tmp/fs.json             # a candidate baseline
scripts/ci/field-sound-films.py --self-test
```

The doors' set ([`door-sound.txt`](../../scripts/ci/film-sets/door-sound.txt)) runs as
`door-sound-films`, the same command with its own `--set`, `--cache` and `--baseline`
(`scripts/ci/door-sound-baseline.json`). Without that file the check prints `[skip]`.

The cutscenes' set ([`cutscene-sound.txt`](../../scripts/ci/film-sets/cutscene-sound.txt)) runs as
`cutscene-sound-films` on the recordings of the [cutscene ratchet](#the-cutscene-ratchet), which
have the music and cue columns:

```bash
scripts/ci/field-sound-films.py --set scripts/ci/film-sets/cutscene-sound.txt \
    --cache captures/film-retail/cutscene --baseline scripts/ci/cutscene-sound-baseline.json --check
```

It finds a cutscene whose script has retail's timing but plays the wrong track, which the cutscene
ratchet does not notice. A line of a set may name another recording of its film with `--retail`, a
folder under `captures/film-retail`: `town01_p2_20` is read on a later one that has the `av` column.

A film's row has the groups below (`level` only where an emitter sounds on a recording with the `av`
column). Each group has the number of edges that retail made, how many the engine paired (`paired`,
which may not fall), the widest offset of a pair in vsyncs, and the edges that only the engine makes
(`widest` and `engine_only`, which may not rise).

| Group | Edges |
|---|---|
| `cues` | the pushes to the cue ring |
| `heard` | `close`, `stop`, `attach`, `key` |
| `word` | `word`, `swap`, `side`, `ack` |
| `emitter` | `amb_on`, `amb_off` |
| `cuekey` | the cue-slot voices keyed, one edge a voice |
| `score` | the vsyncs on which retail's read cursor moves, and the widest lag |
| `level` | the vsyncs on which an emitter voice sounds, and the widest difference in register units |

The films run without a window, `--jobs` at once, and give the same result on every run.

`--check` never records, and it needs every film of the set. It fails on:

- a film with no cached recording or no engine film;
- an engine film shorter than the set's length;
- an engine film that never reaches a scene that the retail film reaches (retail's scene sequence
  must be contained in the engine's);
- a film scored against another recording than the baseline's (a digest of the retail
  `walk_film.csv`).

It prints `[skip]` when no recording of the set is on the machine. `--propose` writes a candidate,
with the better of baseline and measurement for each group, and `--bless` writes the same into the
committed file. A lower value needs a
[`baseline-loosenings.toml`](../../scripts/ci/baseline-loosenings.toml) entry ([ratchet
integrity](ratchet-integrity.md)).

## Picture films

The other films on this page compare values in memory. A picture film compares the pictures. Every
frame that retail shows while the player walks, opens a menu or plays a minigame is compared with
the port's frame of the same pass, at the native 320x240 in PSX mode.
[`motion.txt`](../../scripts/ci/film-sets/motion.txt) lists the films and
[`motion-films.py`](../../scripts/ci/motion-films.py) runs them:

```bash
scripts/ci/motion-films.py --iso <scratch disc> --record    # film retail's side of the films with no recording
scripts/ci/motion-films.py --only town_menu --worst 3       # one film, its three worst passes as pictures
scripts/ci/motion-films.py --check --jobs 3                 # three films at once, the same scores
scripts/ci/motion-films.py --propose /tmp/motion.json       # score the set, write a candidate baseline
scripts/ci/motion-films.py --check                          # score the set against the baseline
scripts/ci/motion-films.py --selftest
```

`--set FILE` runs another film list, to record and score films that are not in the committed set; it
is refused with `--check`. [`ending.txt`](../../scripts/ci/film-sets/ending.txt) lists the
epilogue and the credits' vignettes for it.
[`entrances.txt`](../../scripts/ci/film-sets/entrances.txt) lists the doors, the two warps and the rides
that `motion.txt` leaves out. [`field-situations.txt`](../../scripts/ci/film-sets/field-situations.txt) lists
lifts, levers, hops, warps, random fights and places on foot ([its list](capture-coverage.md#field-situations)); its
recordings are in `captures/film-retail/field-situations/`, which `--retail` names. [`title.txt`](../../scripts/ci/film-sets/title.txt) lists the title screen
left alone ([below](#title-films)). A film that names a `card=` is recorded against a copy of that library
card, so a film may write a save.

`--cues` compares sounds instead of pictures: the cues that retail pushes into its ring, from
recordings made with `--audio`, with the ones that the window's own screens and the world request
(`cues.csv`). The naming screen's cues are not written while it is open.
[`save-cues.txt`](../../scripts/ci/film-sets/save-cues.txt) is the Save screen's list. It prints a
report and has no baseline.

Recordings are kept in `captures/film-retail/motion/<name>/`. The engine needs a build with the
`oracles` feature; `LEGAIA_ENGINE_BIN` names another binary. `--record` never overwrites a recording.

### Title films

A film of kind `title` starts on a state that stands on the title, so there is no field to seat: the
engine opens its front end on the menu row and the countdown (`_DAT_801EF16C`) that the state holds
(`TitleFilm`, `LEGAIA_RC_TITLE_FILM`). The title draws one pass per vsync, and a pass is paired with the
engine tick of the vsync it opened on.

The demo movie is paired picture by picture, by number. The display is then in 24-bit colour, whose
screenshot starts 16 rows above the picture, and the recorder reads every second picture as black (those
in the movie's other buffer), so these are left out. The two movies can end on different vsyncs. The
frames behind the movie are paired from its end, and `movie_end` reports how many vsyncs later the
engine's ended.

### The pass that drew a frame

On any vsync, RAM contains the values of the newest pass, but the frame on screen was drawn by an
older one. The pacer `FUN_80016B6C` shows the page that the last `DrawOTag` drew (`PutDispEnv` at
`0x80017230`), and then draws the table that this pass built (`DrawOTag` at `0x80017288`).
[`film_frames.lua`](../../scripts/pcsx-redux/lib/probe/film_frames.lua) counts both calls, so it
knows for every frame which pass drew it.

| File | Row |
|---|---|
| `passes.csv` | a pass: the vsync it was drawn on, and the words it was drawn with |
| `frames.csv` | a new picture: its vsync, its pass, and where it lies in `frames.raw` |
| `frames.raw.gz` | the 15-bit frames |

The two breakpoints need the interpreter, so these films are recorded without `--fast`.

### The engine's side

The headless film sets up a session and steps it without drawing. The play window can draw the same
session: with `LEGAIA_DIAG_FILM_WINDOW` it replaces its own session with that one
([`film_window.rs`](../../crates/parity/src/retail_compare/film_window.rs)) and writes the same
three files to the directory in `LEGAIA_DIAG_FILM_WINDOW_OUT`. `LEGAIA_DIAG_FILM_WINDOW_FOG` adds
the fog pool of each pass, as `LEGAIA_FILM_FOG=1` does on retail's side.

A walking film runs on retail's recorded passes, frame steps and `rand()` words
(`LEGAIA_SEAT_WALK_OPENS`, `LEGAIA_SEAT_WALK_STEP`, `LEGAIA_SEAT_WALK_RAND`), so the picture score
does not depend on the pacing, which the [frame-cost gates](#the-frame-cost-gates) check separately.
A pass runs at the step on the row before it opened, because the pacer stores the next frame's step on
the row where the current frame's work ends. With the step from its own row, the film would lose a
vsync of motion at every fall in the step, and the credits' photo panel (`end_son`, `end_stati`)
would shrink one pass later than in retail.
Three waits also come from the recording: the menu overlay's CD read, a scene load, and the frames
of the overworld's [map display](../subsystems/world-map/map-display.md#frame-rate). The save state
also supplies the blended pose of each ambient part in the keyframe mode
(`World::seat_ambient_part_keyframes`), the parts a script added since the scene opened
(`World::stand_up_ambient_parts`), the CLUT walkers' accumulators, frame indices and palette rows
(`ClutWalkAnim::seat`), and the floor ladder's oscillators, so the mist, the sea and a bobbing jetty
start on retail's frame. The options menu's values, an open text balloon and a yield that the script
has not finished also come from it. Retail's `rand()` words are used up to the frame that stores the
battle mode, because the battle intro seeds its tiles from the word after that frame. The play
counter `0x80084570` is copied once, at the film's start, because the list arrows and the carets
blink with its bits.

### Menus, shops and notices

The pause menu's screens, the shops, the prize counter, the inn, a chest and the field's notices are
walking films too. Most start from a state in which the screen is open. For the others, two options
in `motion.txt` bring both sides there from an ordinary field state:

- `poke=V:X:Z:H:BOX` puts the player at a counter, a lift or a tile on vsync `V`. `BOX` is the
  walk-region box that retail's RAM has from then on (four bytes from `0x1F800384`, in hex), which
  the camera's clamp uses. Without it the engine clamps to the box of the old place.
- `ram=ADDR:WIDTH:VALUE,..` writes words into the state before the first pass: a coin total, or the
  story flag a talk tests. The recorder takes them as `LEGAIA_RAM_POKE`, the engine as
  `LEGAIA_SEAT_WALK_RAM`, which are applied to the state's RAM before the engine is set up from it.

A film can also start on a minigame's last frame and continue in the field, for example after an
arena contest. `pair=field` scores only its field passes, and each side counts from its own first
one, because the two loads before it differ by a few vsyncs.

A state on the save grid also needs its memory card: `card=FILE` copies a card image from
`saves/library/cards/` into the film's own save directory, and the engine reads it before the film
opens.

After a poke, the camera and the ambient effects are still those of the old place until the scene
moves them, so the field pixels differ while the windows can be compared. For such a film, look at
the frames around a menu window and not only at the film's mean score.

A film that passes through a scene load opens the new scene on the vsync when retail's mode word
names the field, not on the vsync of its first drawn pass. The film's first pass there therefore
has the footing, the fog count and the frame step that the load leaves behind.

### Pairing and score

- **Walking films.** Pass `n` starts on the vsync on which pass `n - 1` was drawn, and is paired
  with the engine's pass that started on that vsync. After a scene load, passes are counted from the
  first frame on which the new scene runs.
- **Minigame films.** The engine runs a minigame on its own clock, so passes are paired by the
  minigame's own counters, with the same keys as in
  [`minigame-film.py`](minigame-film.md#reading-it).

The scoring does not search for a better offset between the two sides. A pass that only one side has
is counted (`alone`), and is not scored.

| Column | Meaning |
|---|---|
| `exact` | mean share of pixels with the same 15-bit colour, over the first 224 rows |
| `step` | the same, allowing one shade a channel |
| `worst` | the lowest `step` of any pass, with its vsync |
| `identical` | passes with every pixel equal |
| `words off` | passes whose player, camera or heading word differs, by word (walking films) |

Look at `words off` first, because a different camera value moves the whole picture. The fault is
then in the camera or in the set-up of the film. If no word is off, `--worst N` writes `retail |
engine | difference` for the lowest passes.

A baseline row may not fall by more than `0.002` on a share, or at all on the paired and identical
passes. The row has a digest of its recording, so a film cannot be scored against another one.
Without a baseline or a recording the check prints `[skip]`.

## The rand ratchet

This ratchet measures how long a film's `rng` column agrees with retail's. This shows whether the
field draws the same random numbers as retail at the same times.
[`walk-film-rand.py`](../../scripts/ci/walk-film-rand.py) checks each film against
[`walk-film-rand-baseline.json`](../../scripts/ci/walk-film-rand-baseline.json):

```bash
scripts/ci/walk-film-rand.py --check                     # every cached film, engine side only
scripts/ci/walk-film-rand.py --only 'kor*' --keep        # a few films, engine CSVs kept
scripts/ci/walk-film-rand.py --propose /tmp/rand.json    # a candidate baseline
```

The retail side is a cache of recordings, `captures/walk-film-retail/<state>/`: `walk_film.csv`,
`walk_film_actors.csv` and the `manifest.txt` that names the pad and the length. It has one idle
film (`--pad 900-901:L2 --frames 300`) for each field state. To add a film, record it into that
directory (`walk-film.py <state> --pad .. --frames .. --out captures/walk-film-retail/<state>`).

The ratchet runs only the engine side, several films at once. The process that plays a film has no
window and needs a fraction of a second for it, so the whole cache runs in seconds. It skips when
the cache is absent. The count is the same from run to run and at any `--jobs`.

### How agreement is counted

Each side's column of random words is reduced to its changes, so each group of draws is one entry.
Up to three leading entries are dropped from either side, because the state may have been saved on
any vsync of a frame. The entries are then compared in order up to the first that differs. `agree`
is the number of equal entries and `draws` is the number of entries in the retail film, so a film
that agrees to its end has `agree == draws`.

The engine film has ticks `0..frames-1` and retail's has vsyncs `1..frames`, so a draw on retail's
last vsync has no engine row to compare with. If a film agrees up to the end of the engine's side,
the retail entries past its last tick are counted too.

Two kinds of retail entry have no engine counterpart. They count as equal if the next entry is
equal:

- **An entry read while a frame's pass was still drawing.** The next entry falls in the same frame
  (the pacer ring cursor `cursor` unchanged), and the entry agrees when that frame's closing entry
  matches the engine's. The engine runs a frame's whole pass on the tick that starts it and writes
  the word after that. On vsync `11` of `garmel_zeto_appears_rising`, for example, the emitter has
  drawn, and the one draw of the part walk follows on vsync `12`. The film agrees to its end (`146`
  of `146`).

- **Entries inside a scene change.** Retail's last frame in the old scene makes its draws and stores
  game mode `2`. The field init then draws for the new scene's entry spawns some tens of vsyncs into
  its reads, and nothing else runs between the two (`doman_arrival_from_korb2` at vsync `143`, `87`
  after the departure at `56`). The engine loads the new scene on the tick on which it leaves the
  old one and waits for the init's vsyncs afterwards. Both groups of draws are therefore on one
  tick, and only the init's last word has a counterpart. A run of retail entries read under mode `2`
  agrees when its last matches the engine's entry. `s2_rimelm_town01` (`18` of `18`),
  `son_arrival_from_doman` (`17` of `17`) and `doman_arrival_from_korb2` (`22` of `22`) agree to
  their ends this way. In the last one, the first pass in `doman` draws on the vsync on which the
  scene starts
  ([field-ambient-fx](../subsystems/field-ambient-fx.md#mechanism-4---the-ambient-particle-emitter)).

### What `--check` does with each film

- A baselined film fails when its `agree` falls, or when it produces no engine film.
- A cached state that the engine writes no film for (one saved inside a scene change,
  `doman_arrival_from_korb2`) has no baseline row and is listed as `[no film]`.
- A film whose retail side has another number of entries than the baseline was recorded again. It is
  listed but not scored.
- A state captured on a patched disc (`resident_patch` in `scripts/scenarios.toml`) is run and
  reported but never added to the baseline.

`--propose` writes a candidate, with the better of baseline and measurement for each film. A lower
value needs a [`baseline-loosenings.toml`](../../scripts/ci/baseline-loosenings.toml) entry
([ratchet integrity](ratchet-integrity.md)). The [full gate](build-and-test-speed.md#the-full-gate)
runs the check as `walk-film-rand`.

A film that parts early is not always a defect. If the engine reacts at once to a fight, a touch or
a CD load that takes time in retail, the two runs stay apart for the rest of the film, and the count
stops there. [Finding the cause of a difference](#where-a-film-parts) gives the cause for each film.
The ratchet finds a routine that was moved to the wrong clock, because the count of every film that
draws through it falls.

## NPC talks

The [retail comparison](retail-compare.md) scores where each placement stands and faces at the
instant a state was saved. [`npc-talks.py`](../../scripts/ci/npc-talks.py) covers what happens when
the player talks to one: who answers, how the talker turns, what its record does to its heading and
animation during the talk, and its state afterwards.

```bash
scripts/ci/npc-talks.py --record                       # retail side, only the talks the cache lacks
scripts/ci/npc-talks.py                                # engine side, then the table
scripts/ci/npc-talks.py --only bubu1_field_door_hop:25 # one talk
scripts/ci/npc-talks.py --check                        # against the baseline
scripts/ci/npc-talks.py --propose /tmp/talks.json      # a candidate baseline
```

`scripts/ci/film-sets/npc-talks.txt` lists the talks, one for each touchable placement of the field
states. Both sides put the player beside the placement, turn him to face it, press Cross once and
page through the talk. The recorder is
[`autorun_field_talk_sweep.lua`](../../scripts/pcsx-redux/autorun_field_talk_sweep.lua); it loads
the state again for every talk, tries each side of the placement in turn, and presses on the vsync
after the game's frame pacer moves, so the press reaches the pad read at the same point of a frame
each time. The recordings are kept in `captures/film-retail/npc-talks/`, `npc-talks-region/`,
`npc-talks-casts/` and `npc-talks-ring/`. The last holds talks filmed again with the
[pacer columns](#pacer-columns).

A line `<scene>@<story>` of the list is a [cast](npc-casts.md): the scene is entered with the story
flags of another state. Those lines cover placements that no state in the library shows in their own
scene. `--plan` keeps the lines of the list, adds the library states that reach further placements,
and then the casts. Some talks of a cast belong to placements that a player never meets: `ropeway`,
`ropeway2` and `koin3` have developer flag switches (one-row pickers under flag `0x1A`), and
`opdeene` is only entered in the prologue.

A placement outside the walk region (`0x1F800384..87`) is culled, and the touch probe skips a culled
actor. The recorder opens the region to the whole map, and it does so from the entry of the pad
controller `FUN_801D01B0`: the ground pass keeps the low corner in registers while it draws and
writes it back at its tail (`FUN_801F76F4`), so a write from inside the pass is undone and the talk
does not start.

`kor3` hangs once every cell of its map is drawn, so its talks are recorded with
`LEGAIA_TALK_REGION=6`, which opens that many tiles either side of the player. The poke in the
recording names the four bytes, and the engine side opens the same region.

Most listed talks without a recording are placements whose record never leaves its first op: the
byte after the spawn section's `21` jumps back to it (`21 26 FE FF`), and a touch has no effect. A
few more have text but do not answer from any of the four sides, because the probe cannot reach them
behind a counter or above the floor. The recorder logs each try in `talks.log` with the flags and
position of the actor and the player, the camera focus and the region.

The recorder moves the player to the touch and the camera's focus with it (`0x80089118` /
`0x80089120`), and the engine side does the same. If the focus were not moved, the view and its cost
would differ from the recording's.

A talk agrees when these are all equal:

| Part | Compared |
|---|---|
| `before` | Every visible placement's position, heading and animation on the vsync before the press |
| `opens` | Whether a talk starts |
| `heading`, `clip` | The talker's headings and animations from the press to the end, in order |
| `player` | The player's headings, in order |
| `after` | The talker's heading, animation and position once the talk is over |
| `others` | The same for every other visible placement |

The vsyncs on which the first page opens and the last one closes are reported beside them. `--check`
fails a talk that differs in a part it used to agree in, or whose box opens or closes further from
retail than before. A talk with a new recording is reported until its row is proposed again.

A talk that differs is filmed again with one input taken from the recording, and the table names the
input that makes it agree:

| Cause | What the second film takes from retail |
|---|---|
| `rand` | The random word of every vsync (`LEGAIA_SEAT_WALK_RAND`) |
| `step` | The frame step of every vsync (`LEGAIA_SEAT_WALK_STEP`) |
| `press` | The vsync of the press, moved by the number of vsyncs between the openings of the two boxes |

A `+` joins two inputs taken together. A row with a cause stays in the count of differing talks.
`rand` means that a wandering placement got another random draw. `step` means that a frame has
another length than in retail, which has to be fixed in the [frame-cost
model](#the-frame-cost-gates). `press` means that the press came on the vsync on which a game frame
starts, and the two sides read it one frame apart. A row without a cause is an open difference in
the engine or in the set-up of the film.

`lag` counts the vsyncs by which a placement is behind retail on the same path. If a record opens a
shop or a coin counter, the recorder and the engine's film both leave it on screen, so the rest of
such a talk is not compared.

A placement may also take the same poses in the same order, but one frame earlier or later at some
point. That is a `lag` too, as long as no pose is more than eight vsyncs from retail's.

`--walks` compares the bystanders over the whole of each talk instead of at its end. It films every
talk on retail's random words and frame steps, and reports each placement that walked or turned and
did not take retail's path pose by pose: every seat, heading and animation, in order, within eight
vsyncs. With those two inputs the same, a difference can only come from the port's walk speed, turn
rate, route or pauses. If the frames around the press differ, a few placements are a step apart.

The score of a talk ends eight vsyncs before its recording does. A value that only one side takes just
before that point is read again at the end of the recording, and it counts as equal if both sides have
it by then. `town0b` 91 is the Genesis Tree's awakening (`P1[55]`): its record turns the player to
heading `0` at `CC F8 51` (`0x176`), on vsync `512` in the engine and `513` in retail, with the score
closing at `512`.

`son@chitei2_field_card_boot^001a` 20 searches the bag for item `0x9B` (`4C DC`). The search covers
only the bag window of the current party (`0x8007B5EA`, `FUN_8004313C`). The recorder had replaced the
party and kept the window of the state it started from, so retail did not find the item in slot `156`
and the engine does. The recorder now writes the window of the party it installs.

`ropeway_field_route_walk` 66 is the Cursed Book on a second reading (`P1[44]`). Retail's record
stops at `B7 0F 87 02` (`0x20D`): the op starts a walk of object `15`, that state has no actor `15`,
and the dispatcher returns the same PC for a target it cannot find (`0x801DE8B4..0x801DE8DC`), so
the talk never ends. The engine skips the op and finishes the talk.

### Which core a talk is recorded on

The recorder arms a Lua breakpoint, so the talks run on PCSX-Redux's interpreter with the debugger
hook, while the cutscene and walk films run on the recompiler ([emulator
core](#emulator-core-of-the-state-and-of-the-film)). The two cores charge the same frame
differently, so `npc-talks.py` reads the core from the recording's `pcsx.log`
(`lane_guards.frame_price_env`) and sets two variables for the engine:

- `LEGAIA_FIELD_COST_RECOMPILER_CORE` is `0` for the interpreter and `1` for the recompiler.
- `LEGAIA_RC_NO_COST_ANCHOR=1` drops the offset from the state's ring, because the core that saved
  the state filled that ring.

A folder whose log names no core is refused. Nine talks were recorded with `run_probe.sh --fast` and
copied into a folder that holds an interpreter's log. `ON_RECOMPILER` in the script lists them. The
same talk recorded again on the interpreter (`tunnelc_field_route_walk:10`) costs `3..10` hblanks
more in every frame, which is the difference between the two clocks.

If the frames of a scene cost almost as much as one of the limits, a talk there can have another
step than in retail even when every term of the cost is right:

| Talk | Retail's ring | Retail's code on the interpreter's clock | Port |
|---|---|---|---|
| `rayman_field_door_hop:27` | `529..534`, step `3` | `514..530` (`509..513` on the recompiler's) | `507`, step `2` |
| `geremi_field_door_hop:36` | `493..507`, `534` at its peak | - | `495` |

A talk near a limit is not repeatable in retail either. When the same talk is recorded twice, its
press, box and step changes are on other vsyncs, while a talk further from the limit repeats exactly
(vsyncs of the press, the box and its close):

| Talk | Recording | Again on the interpreter | On the recompiler |
|---|---|---|---|
| `kor4_field_route_walk:14` | `51 / 55 / 169` | `53 / 56 / 171` | `52 / 55 / 168..171` |
| `kor4_field_route_walk:16` | `51 / 55 / 349` | `50 / 54 / 345` | `52 / 55 / 334..338` |
| `geremi_field_door_hop:31` | `52 / 55 / 135` | `51 / 54 / 132` | - |
| `garmel_field_card_boot:42` | `52 / 54 / 114` | the same | the same |
| `koin6_field_route_walk:11` | `50 / 52 / 186` | the same | the same |

For a talk near a limit, a difference of a vsync or two comes from the recording, not from the
engine. The recorder also runs on the recompiler (`run_probe.sh --fast`): with no breakpoint it
writes the walk region again each vsync until two game frames have started with it. Its player file
has the pacer's ring cursor and newest frame time (`ring_cur`, `frame_cost`), as a walk film's does.
Grade `capture`.

Two more differences come from the state. `koin1_field_route_walk`'s ring has about `503`, but its
frames cost `455..468` once the film runs. Retail replaces the ring in sixteen frames and has step
`2` from vsync `56`; an offset taken from the ring keeps the old level.
`conc3_mist_night_free_displayed` has step `3` for sixteen frames in retail because its first frame
after the load measures `513`. The port calculates `500` for it, and is within `2` on the next two
frames.

Recordings from before the recorder waited for the pad controller's entry can have a smaller region
than their poke names, because the ground pass wrote the old corner back. `vozz_field_card_boot:11`
is an example: retail draws the smaller region at step `4`, and the engine the whole map at `5`. In
a new recording, retail has step `5` as well and the talk agrees. Grade `capture`.

### Walkers with the player in their way

[`npc-blocks.py`](../../scripts/ci/npc-blocks.py) puts the player in front of a placement that
walks, leaves him there while it approaches, and then makes him walk into it with the pad. Both
sides run on retail's random words and frame steps. It compares the path of every placement that
walked or turned, and the player's own, pose by pose: the wait of a blocked walker, a pause that a
touch ends early, and the way the player slides around the other actor.

```bash
scripts/ci/npc-blocks.py                       # every entry of film-sets/npc-blocks.txt
scripts/ci/npc-blocks.py --only bubu1_field_door_hop:37
scripts/ci/npc-blocks.py --record --iso DISC   # record what is missing
scripts/ci/npc-blocks.py --check               # against the baseline
```

The set has up to three placements for each state, the ones that walk furthest in the talk
recordings. The recordings are in `captures/film-retail/npc-blocks/`. If the first frames of a film
have another length than in retail, its random draws are on other frames, and every wanderer in it
then takes another path. This has to be fixed in the [frame-cost model](#the-frame-cost-gates).

The frame step does not give the length of every frame. A frame can run past its step by a vsync
without a change of the step: `conc3_mist_night_free_displayed:67` has two such frames between
vsyncs `171` and `201`, at a step of `2` and a cost of about `495`. On the step alone the engine
then runs one frame more than retail. The [pacer columns](#pacer-columns) give the length of each
frame. `captures/film-retail/npc-blocks-ring/` holds the films that need them, and
`npc-blocks.py` uses these in place of the older ones.

## People over time

[`npc-idle.py`](../../scripts/ci/npc-idle.py) leaves a town alone for 45 seconds (2700 vsyncs) and
compares the position, heading and animation of every placement on every vsync. The other placement
checks compare one instant or the few seconds of a talk.

```bash
scripts/ci/npc-idle.py --record                     # retail side, only the films the cache lacks
scripts/ci/npc-idle.py                              # engine side, then the table
scripts/ci/npc-idle.py --only izumi_hunters_field   # one film
scripts/ci/npc-idle.py --own-words                  # on the engine's own random words and frame steps
scripts/ci/npc-idle.py --check                      # against the baseline
```

`scripts/ci/film-sets/npc-idle.txt` lists the films: the busiest field states by the number of
placements that a motion stream moves, and one state of every other scene that has any. The retail
side is `autorun_field_walk_film.lua` without a button press, kept in
`captures/film-retail/npc-idle/`. The engine's film takes retail's random word and frame step on
every vsync, so a wanderer makes the same choices on both sides.

A vsync counts as different when retail does not have the engine's pose within four vsyncs of it,
one game frame at the slowest step. A placement parked off the map at any time is left out, and so
are placed objects, which the engine's film does not list. `--check` fails when a placement has more
different vsyncs than its baseline row or is no longer compared.

The visible-tile window (`0x1F8003E8`) has to be right for this check. The particle emitter of `jiji`
picks its tiles from it, and each tile it accepts costs more `rand()` draws ahead of the wanderers'
own. Drawing the map narrows the window and the next frame restores it, so `jiji_room_9_4` was saved
on `(-8, -3, 9, 12)` while retail's emitter reads `(-9, -5, 9, 12)`: its tile `(16, 5)` on vsync `28`
follows from the recorded random words with the full window only. On the narrowed window, placements
`15` and `16` leave retail's path at that vsync. The engine's film therefore keeps the window of the
scene's entry when the saved one lies between it and the narrowed one. Grade `capture`.

## The frame-cost gates

The [field frame-cost model](../subsystems/engine/field-frame-cost.md#the-field-frame-cost-model) is
tested on the pacer columns of its own idle films, and
[`field-cost-films.py`](../../scripts/ci/field-cost-films.py) runs every gate:

```bash
scripts/ci/field-cost-films.py record            # film the states the cache lacks
scripts/ci/field-cost-films.py score             # engine side + every gate
scripts/ci/field-cost-films.py score --only 'doman*' -v
```

| Gate | Compared values |
|---|---|
| films | the cost of each retail game frame is calculated from the engine's counts at that vsync and put into a ring that starts as the state's own; the resulting step is compared with retail's, separately for the `fit` and `extra` sets |
| unanchored step | the engine's own step on each vsync, as in normal play (`LEGAIA_RC_NO_COST_ANCHOR=1`), against retail's |
| states | the step from the cost of the engine's first frames on each state against the step from the state's saved ring, and the rms of the cost against the ring's median; if the median is the clamp `0x2BC` and the state was saved at step `4`, the frames in the ring were past the `0x2D0` limit and all had step `4`, so the comparison is with `4` |

The films gate pairs a retail push with the engine row of the last vsync of the frame that the push
closes, because a push stores the time of the frame that just ended. That row also includes any cost
that was added during the frame (for notes of the score, `World::charge_score_vblank`). The game
tick on the push's vsync already belongs to the next frame. If the push were paired with that tick,
the five notes of `doman_field_card_boot` at vsync `235` would be compared with the cost of the
following frame.

### Films and states

The films are listed in [`film-sets/field-cost.txt`](../../scripts/ci/film-sets/field-cost.txt) and
the states in [`film-sets/field-cost-states.txt`](../../scripts/ci/film-sets/field-cost-states.txt).
A film is `--pad 900-901:L2` for `300` vsyncs on the PCSX-Redux recompiler, or on the interpreter
when the recompiler hangs (`rim_elm_queen_bee_battle`). The `extra` set is scored over its first
`150`. The compared cost is the engine's own (`engine.cost.csv`'s `cost`), including the texture
cycler's uploads. When the retail side is filmed again, it has the same step on every game frame and
the same cost on all but a few, which differ by a hblank or two.

Some states are left out:

- States captured on a patched disc are neither filmed nor scored on their rings. The scorer refuses
  a `resident_patch` state, whose resident `SCUS` differs from the disc's. `rikuroa_pre_caruban`,
  `rikuroa_post_caruban`, `rikuroa_post_genesis_tree`, `dolk2_market_noa` and
  `cort_evolved_approach_cutscene` have the shiny-Seru or rename patches;
  `baka_fighter_entry_pretransition`, both `casino_ticket_counter` states and
  `karisto_sol_pre_encounter` have the new-game seed code.
- In a state saved inside a load (`doman_pre_entry_card_boot` and two more), the pacer does not run
  for the whole film, so there is no frame to compare.

### Cache directories

The retail films are in `captures/film-retail/field-cost/<state>/` (`walk_film.csv`,
`walk_film_actors.csv`, `manifest.txt`), in the same cache as the cast-sequence films, and the rand
ratchet's are in `captures/walk-film-retail/`. Never delete either directory in a disk cleanup: the
gates have no other retail side, and filming it again costs a full `record` run. The engine side is
run again on every `score` under `target/field-cost-films/`, which can be deleted.

See also [`retail-compare.md`](retail-compare.md), [`cast-sequence-oracle.md`](cast-sequence-oracle.md).

<a id="what-it-has-settled"></a>

## Findings

These rules of retail were measured with the film, and the engine follows them. The sections below
have the films and numbers for each one. "Rows off" counts the vsyncs of a film on which the
two sides differ.

| Rule | Film |
|---|---|
| The follow camera and a cutscene glide move once per game frame, and not on every vsync | `bylon_mist_gala_goes_ahead`, `vozz_genesis_tree_gala_at_tree` |
| A player carried by a script counts as standing still for the camera | `tower_field_walk` |
| A wall slide turns the player on the pass that moves him | `kor3_field_route_walk` |
| A placement is on its header tile from the start of the scene | `koin1_field_route_walk` |
| A talk turns the talker to the player, stops the other wanderers, and restores the heading at its end | `town01_field_card_boot`, `retock_innkeeper_talk_open` |
| A script that waits for the player's walk continues on the pass after the walk ends | `tower_field_walk` |
| Placements do not move during the battle intro | `rim_elm_queen_bee_battle` |

### Camera and glides

- The follow ease runs once a game pass ([`encounter.md`](../formats/encounter.md#from-the-block-to-the-live-camera-compose-ease-snap)).
- A player carried by a script counts as standing still for the camera, whose focus is then one pass
  behind him (same page).
- The height of a carried player changes gradually. The walker legs leave `+0x16` to the
  [settle](../subsystems/field-locomotion.md#vertical-settle--ledge-hop---fun_801d1ba0--fun_801d1878),
  so in `tower_field_walk`'s scripted stair walk the height is `-32, -8, 0` on successive passes on
  both sides. A snap to the step would take one pass. Over its 61 passes the camera rows off are
  pitch `1`, eye Y `4`, eye Z `1` (`33`, `35`, `34` with a snap). The leg itself advances once a
  game frame (`8` a pass, not `4` a vsync), in a prop run as in a timeline, so the follow focus is a
  whole pass behind it. Focus Z is off on `7` rows and eye Y on `1` (`54` and `35` when the leg
  advances every vsync).
- While the player is locked, the camera reads his let-through flag (`0x1F800394 & 0x10000`) as the
  player's tick saw it. `FUN_801D1344` tests it at `0x801D1704` and pins the focus onto the carried
  player before the objects' records run, so a record's `2F 10` on the pass after the last leg ends
  (vsync `215` in `tower_field_walk`, recorded on retail) still leaves the focus on the end point.
  If the flag were read after the record runs, the focus would stop one pass too early and stay
  there for the rest of the film: `101` camera rows off, against `2`. Those two come from the snap
  after the warp, where the record snaps on the player before the kernel moves him on that pass.
- After `kor3`'s stair warp the camera is on the destination block. With the state's queued first
  pass replayed (`--pad "0-3:LEFT,3-120:UP" --run`) the engine follows retail's path into the kind-0
  tile, arrives a vsync apart, and has retail's camera from the arrival on ([the timed
  warp](../subsystems/field-locomotion/timed-warp.md)). The player also turns on arrival: the room
  selector's `4C 2x` runs while the sentinel for a completed warp is set and turns him by the
  octants it moves, to retail's `2048`.
- `concnow_field_door_hop`'s `_DAT_8007BCAC` rises on both sides, because the door-hop record's `4C
  49 0A 00 F0 00` is a 240-step ramp
  ([menuctrl](../subsystems/script-vm-menuctrl.md#sub-9s-tristate)). The two rise at different rates
  (about `1.0` and `0.7` a vsync) to different end values (`266`, `234`). The end value is the floor
  height that the op read, and the floor was at another point of its bob on each side. The rate is
  the difference to the end value over the same 240 steps.
- The displayed frame of `kor_field_route_walk` is the pose of two passes earlier, filmed over the
  passes before the save by `autorun_walk_route.lua` with `LEGAIA_FILM_SCENE`
  ([retail-compare](retail-compare/divergence-arrival.md#the-walk-film-before-the-save)).

#### Rate and start of a cutscene glide

A cutscene glide steps once a game frame. The mover `FUN_801DC0BC` adds `DAT_1F800393` to its
progress once a frame, and every pose stays until the next frame. The engine applies the step on the
frame's first vsync (`FrameClock::count_credited_frame`), while the follow ease keeps counting
vsyncs toward its passes.

Whether the first step is on the frame that starts (*arms*) the glide depends on which code starts
it. The mover is linked at the tail of list `0`, and the loop over the list reads each node's next
pointer before the node's tick ([retail-compare](retail-compare.md#mid-script-states)):

| Armed by | First step | Films (arming vsync / first camera move) |
|---|---|---|
| the system script | the arming frame | - |
| a record context that is the last node of list `0`, or a placement's record (list `2`) | the next frame | `bylon_mist_gala_goes_ahead` record `45` (`62` / `64`), `vozz_genesis_tree_gala_at_tree` (`434` / `436`), `nilboa_delilas_family_pose` (`176` / `178`) |
| a record with another node after it in list `0` | the arming frame | `taiku2_field_door_hop` `P2[0]`, with its own `34 01` fade actor after it (`112` / `112`) |

A node after the record counts only if it was linked on an earlier frame, because the loop read the
record's next pointer before the record ran. `uru` `P2[35]` creates four emitters and a colour tween
and starts a glide, all in one run, and its camera first moves a frame after that (`uru_p2_34`,
`1918` / `1922`). Two kinds of node do count:

- A floor-ladder oscillator (`4C 90`, `FUN_801DDE34`), for as long as it lives. The pool links it at
  the tail of list `0`, and it never retires by itself. `uru` `P2[31]` makes two steps of the floor
  ladder swing at `+0x4DB`, arms its `45 0B .. 90 01` glide two hundred frames later and moves the
  camera on the arming vsync `2270`. `retail-exec actor-ticks` on the film's state at `2268` shows
  both `FUN_801DA930` nodes after the walk-on record's driver, and the new mover after them
  (`FieldTerrain::floor_tier_bob_behind_records`).
- A scripted arc's helper and watcher, while they fly and for two frames after they land
  ([script-vm](../subsystems/script-vm/opcodes-actor-ctrl.md#0x43-sub-01ab---scripted-arc-jump)).

The rule applies to glides only. A snap before a glide in the same run does not change when the
glide starts, so the glide's mover first steps on the next frame: `uru` `P2[34]`'s `45 07 .. 00 00`
then `45 07 .. 30 02` at `+0x1A1` give pitch `140` on the arming vsync `332` and `141` from `334`.

The field camera follows the rule (`World::glide_armed_after_walk`). If the glide advanced once a
vsync, `son_field_door_hop`'s camera would be between two of retail's poses on some vsyncs, and the
glide armed inside the film would be `step - 1` frames behind retail's for its whole length. Camera
rows off retail:

| Film | Rows off |
|---|---|
| `bylon_mist_gala_goes_ahead`, `son_field_door_hop`, `taiku2_field_door_hop`, `vozz_genesis_tree_songi` | `0` |
| `concnow_field_door_hop` | `3` (its `rng` column agrees to the end, `100` of `100`) |
| `chapter2_garmel_pre_zeto` | `189` |
| `vozz_genesis_tree_gala_at_tree` | `364`, most of them a frame-step change at `524` |
| `garmel_zeto_defeat_pre_line` | `614` |

### Player movement and headings

- The d-pad remap reads the [authored octant](../subsystems/field-locomotion/per-frame-flow.md#gp0x2d8-is-authored-not-computed).
- A wall slide turns the player on the same pass that moves him. The controller's heading stores
  (`0x801D04C4..0x801D0548`) run once a game frame, and the port does the same under the retail
  walk. A 110-vsync film of `kor3_field_route_walk` with Left held (`--pad 0-100:LEFT`) has retail's
  position, heading, yaw, eye and focus on every vsync, through the three turns of the slide along
  the stair rail. If the heading were stored on every vsync, each turn would come two vsyncs early.
- While a direction is held, the walk clip runs at retail's rate: `kor_field_route_walk` steps `16`
  a pass through the same ten frames on both sides.

### Placements and wanderers

**Headings.** In the cached films, every placement has retail's heading except three. They were
found by comparing the films of the rand ratchet on every vsync without a tolerance
(`walk-film-rand.py --keep`, each film's `engine.actors.csv` against the cache's
`walk_film_actors.csv`). Each of the three is a turn whose steps come one vsync before retail's,
because the length of a frame differs: `doman_field_card_boot`'s flat `21` (a turn of `128` a frame
from vsync `235`, after a frame that takes three vsyncs in retail and two in the port) and
`son_arrival_from_doman`'s flats `15` and `16` (one step at `223`).

**Turns in place.** Placements that turn without moving under an idle pad do so on both sides, at
retail's rate. An engine-side sweep of every field state (`LEGAIA_RC_WALK_PAD` with an empty pad,
600 ticks) finds no others; the rest that turn often are wanderers.

| Film | Flats | Result |
|---|---|---|
| `kor3` films | 15, 20 and the rest | retail's headings for a whole film, no spin |
| `rugi_field_card_boot` | `40..=43` (`64` a pass) | retail's heading on every vsync of 300 |
| `cave01_attached_light` | `4..=8` | retail's heading on every vsync of 300 |
| `vell_fog_field` | `12` (`42` or `43` a pass) | one vsync ahead, because the passes start on the other vsync |

**Ambient streams.** Their turns run at retail's rate and differ only in phase.
`rikuroa_field_card_walk`'s flat `16` and `balden_field_route_walk`'s flat `26` make retail's turns
a fixed number of vsyncs early. The number is the wait that their streams were in when the state was
saved.

**Idle clips.** In retail, every placement that a prologue places with `4C 51` or changes with `22`
starts its clip on the same pass
([motion-vm](../subsystems/motion-vm.md#the-draws-are-the-worlds-stream)). `town01_field_card_boot`,
`vozz_field_card_boot` and `garmel_field_card_boot` show that all placements with the same clip have
the same cursor, as in the engine.

**Start tile.** A placement with a motion stream and no talk or menu record is on its header tile
from the scene's start, because the spawner `FUN_8003A1E4` puts every partition-1 placement there
(`0x8003A328..0x8003A354`). If it started at the origin, `koin1`'s floating flat `57` would go from
`(0, 0)` to `(4, 0)`, while retail's floats along `(9408..9632, 8512)`, and its random draws would
use the wrong box. `koin1_field_route_walk`'s `rng` agrees to its end (`35` of `35`), and both
`koin1` films have `off retail 0`.

#### Idle films

In an idle film, no button is pressed during its 300 vsyncs (`--pad 900-901:L2`). These films have
`off retail 0`: `retock`, `taiku`, `nilboa`, `jou`, `deene`, `dohaty`, `noaru`, `chitei2`, `korb2`,
`jouind`, `garmel`, `vozz` and `retona`.

`conc_field_card_boot`, `conc2_field_route_walk` and `town01_field_card_boot` also have `0` once
[the game frame's phase](#the-game-frames-phase) is copied. With the engine's own phase, every
placement that parted in the `conc` films and `dolk2_market_noa` turned or stepped at retail's rate
one vsync early, and in `koin1_field_route_walk` one vsync late.

The remaining differences are `dolk2` flat `70` (below) and wanderers: `doman` flats `21` / `23`,
`koin1` flats `17` / `55` / `60`, and seven in `town01_field_card_boot`, each first off after `40`
vsyncs or more.

#### `geremi`: a placement that follows a wanderer

The scene's system script (`P1[0]`) loops back to `CC 35 85 00 00 37` every pass. This op turns an
actor toward another one. Its budget is zero, so its final snap (`0x80037EF8..0x80037F04`) turns
placement `53` at once toward placement `55`, a wanderer. In `geremi_field_door_hop` retail's
heading is that direction, one pass late, on every vsync of the film, and the engine's follows its
own `55` in the same way. The `facing` channel's `.99` there comes from `55`'s `rand()` history.

#### `dolk2`: a placement moved by an earlier cutscene

`dolk2_market_noa`'s flat `70` is `64` units from retail's position on every row, because the film
starts from the scene's spawn and does not replay what an earlier cutscene did. The placement
(`P1[41]`) has its header on tile `(73, 119)`. The spawner `FUN_8003A1E4` puts it at `tile * 128 +
0x40` (`0x8003A328..0x8003A354`) and stores its tile `(z - 0x40) >> 7` into `+0x8D`
(`0x8003A514..0x8003A534`). This gives `(9408, 15296)`, tile `119`, the position in the engine.

The state's node has `(9408, 15232)` with `+0x8D = 120`, a tile that the spawner cannot write from
that header. The scene's `P2[7]` runs the context (`CC 46 51 49 78 ..`, an NPC run to `(73, 120)`)
and moves it with its move programs, so the position comes from that cutscene. The state was also
captured on a patched disc, so it is not in the retail set.

#### `son`: the last turn of a cutscene

When the engine plays the cutscene, a character keeps the heading of the last turn. `son` `P2[5]`
turns Luctes (flat `10`) to `0x600` at `(2432, 7936)`, and the engine film from the checkpoint in
the middle of the cutscene ends on the same heading and position. A checkpoint after the cutscene is
set up through the card load, whose entry gives him his record's `0xE00`, so his wrong heading there
comes from the set-up. The comparison sets the cutscene's turn
([retail-compare](retail-compare.md#the-seeding-model)).

### Talks

- **Turning.** A talk turns the addressed placement to the player and restores its heading at the
  end, on both sides. `town01_field_card_boot` (`4-8:UP`, then Cross every `50` vsyncs) turns flat
  `47` to the player at once as the box opens and restores its `+0x5A` as the last page closes, on
  both talks of the film. The engine does both four vsyncs before retail. This is the film's input
  latency on every press (the player's turn at the first press is also four vsyncs apart).
- **Reopening.** The pad controller waits for the end of the [touch
  hold](../subsystems/field-locomotion/timed-warp.md#the-touch-hold) that a talk's last page leaves,
  so when Cross is pressed repeatedly, the talk reopens on the same pass as in retail. The field
  sound film `npc16_talk` (Cross every `8` vsyncs for `800`) opens and closes the talk on flat `52`
  at retail's vsyncs `143`, `247`, `279` and `383`. Without the hold the engine would reopen at
  `127`, on the talker's first turn back, and the film's `rand()` column would part there and not at
  `423`.
- **Touch mailbox.** A touch that was stored in the mailbox before the save is still valid after it,
  and the film copies it to the stream of the placement that it names
  (`World::seed_ambient_touch_mailbox`; `LEGAIA_RC_NO_MAILBOX_SEAT=1` keeps the engine's empty
  slot). In `town01_npc16_dialogue_first_page`, `DAT_80073F1C = 0x34` from the first vsync, a touch
  for flat `52` from before the capture. Retail's flat `52` uses it at vsync `421`, when its wander
  ends in the wait `05 78`. The touch check at the start of the wait
  ([motion-vm](../subsystems/motion-vm.md#the-touch-post---fun_8003d038)) ends the wait early, and
  the next leg starts at `423`. With the touch copied, the `npc16_talk` film's `rand()` column
  agrees on all `799` rows, and every placement has retail's position and heading.
  `autorun_field_rand_callers.lua` under the film's pad (`LEGAIA_PAD_SCRIPT`, `LEGAIA_CTX_LOG=1`)
  shows this, and that retail ticks flat `73` ahead of `52`, as the engine does.
- **Restored heading.** A wanderer's turn after a talk starts from the restored heading. In a state
  saved during a talk, `+0x5A` of the talker has the heading from before the touch (the talker is
  the one placement whose record runs, `+0x10 & 0x100`), and the film copies it
  (`retail_talk_facing_save`, `World::seed_talk_facing_save`) so that the talk's end restores it.
  Talk films with Cross every `40` vsyncs over `town01_npc16_dialogue_first_page`,
  `koin3_gold_card_guard_talk`, `casino_ticket_counter_dialog`, `retock_innkeeper_talk_open` and
  `town01_tetsu_topic_prompt` then have retail's heading for every talker during the talk and after
  it.
- **Resuming.** The wanderers resume after the last page on the same pass as in retail, because the
  streams tick after the talk's teardown
  ([motion-vm](../subsystems/motion-vm.md#the-draws-are-the-worlds-stream)).
  `town01_npc16_dialogue_first_page` (Cross every `40` vsyncs from `20`) has `off retail 0`, with
  retail's position, heading, clip and cursor for every placement on all `360` vsyncs. The result is
  the same for `koin3_gold_card_guard_talk` and `koin1_field_route_walk`.
- **Other wanderers.** A talk stops every wanderer whose stream waits for talks, not only the
  talker. While a box is open, the others neither walk nor draw random numbers. The player counts as
  engaged for the whole run
  ([motion-vm](../subsystems/motion-vm.md#the-0x8a-byte-is-a-suppression-mask-not-an-enable)).
  `retock_innkeeper_talk_open`'s `rng` agrees `150` of `150` and `retock_inn_stay_prompt`'s `150` of
  `151`. Over the idle set, `7449` placement rows are off retail's heading (`13452` if only the
  talker is stopped), and `8607` are off its position (`15950`).

### Scripts that move the player

- **Wait after a leg.** A record's wait restarts when a player leg that it started ends, because the
  end of the leg clears the record's `+0x54`
  ([script-vm](../subsystems/script-vm/opcodes-yield-state.md#0x37--0x41--0x47-yield-family-motion-ops)).
  `tower_field_walk`'s lift glides the player, fades and waits `4A 3C`, and retail moves the player
  `60` vsyncs after the end of the glide, not after the start of the fade. The engine makes the move
  on retail's vsync: player position off `16` vsyncs, camera `101`, `rng` `52` of `150`.
- **Record waiting on a leg.** It continues on the pass after the leg ends. In the object's tick the
  runner steps the record before the walk kernel (`FUN_8003BC08`: runner at `0x8003BD34`, kernel at
  `0x8003BD50`), so on the pass on which the leg ends, the record still sees the leg as running.
  `tower_field_walk`'s lift record moves the player in several legs. The engine resumes it on the
  next pass, and the player is at retail's position on every vsync of the film. If it resumed on the
  same pass, each later leg would start a pass early.
- **Arrival through a door.** In the retail-faithful mode the new scene starts on retail's vsync and
  pass. The field init waits for the mode-`2` vsyncs of its reads
  ([cutscene](../subsystems/cutscene/credits-hold.md)), the first tick after it starts a game frame,
  and a walk-on record spawned in that frame also runs for the first time in it.

Three films of arrivals:

| Film | What agrees |
|---|---|
| `juui1_vortex_exit_flash` | flats `9..=11` are at retail's positions during the closing flash: their compass walks continue after the record's `3F`, on which the port ends the record ([script-vm](../subsystems/script-vm/opcodes-yield-state.md#0x37--0x41--0x47-yield-family-motion-ops)) |
| `rugi_flyin3` (`juui1_vortex_exit_flash` into `rugi`) | it resumes at retail's `337` with the turners (flats `40..=43`) on retail's heading to vsync `782`. The seek-ahead in its arrival record `P2[72]` waits for the drive's seek, so the party is placed at retail's `348` |
| `son_arrival_from_doman` | the player is at the arrival record's position on the first mode-`3` vsync, and the position rows agree from the arrival on. Retail's first two frames there take `4` vsyncs. The first passes the `0x2D0` limit because of the arrival record's camera re-centre, whose cost is in the model ([engine](../subsystems/engine/field-frame-cost.md#one-off-work-a-frames-tick-runs)) |

### Random draws

The number of draws per vsync can be calculated from the `rng` column (step the LCG from one row's
word to the next). It shows a routine that runs on the wrong clock: every retail draw is on the
vsync of a pass, so an engine draw between passes is a defect. Two routines have to run once a pass
and are easy to get wrong:

- The ambient move-VM parts, which must not tick on a counter of their own
  ([field-ambient-fx](../subsystems/field-ambient-fx.md#the-part-pool-and-the-halted-part-free)).
- The fog pool. If it is stepped on every vsync with `dt = 1`, it frees an old record a vsync early,
  and the next pass's spawner makes a group of draws that retail does not
  ([renderer](../subsystems/renderer/vram-passes.md#field-fog-sheets-fun_8003f348)).

With both run once a pass, an idle film of `deroa_field_door_hop` agrees on every draw over its
whole 300 vsyncs.

### Battle intro

Field placements stand still during the battle intro. Its init rebuilds the actor lists and stores
game mode `9` (`FUN_801CE8CC`), so no placement's driver `FUN_8003BC08` runs until the fight. The
field frame runs completely until mode `8` is stored. A random fight and a scripted fight's op `3E`
both store it on the frame after, and `vozz_genesis_tree_songi`'s ambient emitter draws a whole pass
there (`84` words, vsync `1852..1854`).

`rim_elm_queen_bee_battle` (an interpreter film) keeps the seed `0xE49D91B4` from the intro's
seeding (vsync `92`) to the battle's first draw (`234`). The engine's wanderers also stand still
during that time, so the fight starts with retail's seed. If they moved, they would draw twenty
times.

The intros differ in length. The engine's starts at the trigger, while retail first spends six
vsyncs in mode `8` loading the intro overlay. With the load pauses enabled, the engine's fight goes
through [the battle load](../subsystems/battle-stage-camera/intro.md#the-battle-load) at retail's
times, from mode `21` (vsync `235`) to its first steady pass at `363`.

#### Random draws during the battle load

A `--rand-callers` recording of `rim_elm_queen_bee_battle` lists retail's draws during the load:

| Draws | Return address | Vsync |
|---|---|---|
| species order | `0x80055CE4` | `233` |
| four discards by the frame driver | `0x80046D34` | `263..267` |
| idle phases, one and four | `0x8005154C`, `0x800518D8` | `277` and `318` |
| formation roll | `0x80051EF0`, `0x80051F14`, `0x80051F6C` | `361` |
| the round's five initiative rolls | `0x801DA7F8` | `545`, after that pass's discard and before the pick's tie draw (`0x801DAD14`) |

Without the opening order described next, the engine makes the same nine set-up draws in one tick
and has retail's seed at its first steady pass (`0xD3638576` on both), but only because two
differences cancel each other: it has already drawn the initiative rolls, and it has not made the
four discards. The initiative keys then come from other random numbers. The engine also runs `96`
intro passes to that round start, where retail runs `91` after its four. Grade `capture`.

`WorldToggles::battle_opening_rand_order` puts the draws in retail's order. For this state, the
engine then makes every draw in the same place as retail through the first round's picks. The order
follows three rules. Grade `disassembly`.

- The loader's draws come after the sweep's discards. The frame driver draws at the start of every
  pass (`0x80046D2C`) and sets up the fight on its first pass at entry counter `0x84` or more (`jal
  0x800513f0` at `0x80046F74`), so the discards of the passes that start at `0x80`, `0x82`, `0x83`
  and `0x84` come first.
- The seeder runs at the round start. The plain arm stores `0x14` and seeds a pass later
  (`0x801D0ED8`).
- A back attack seeds on the pass on which its timer expires. State `0x0B`'s `ctx[+0x290] == 1` arm
  runs the sweep and the seeder there (`0x801D0E78..0x801D0E8C`). The engine seeds the round on
  the same pass.

How many discards come before the loader depends on the first pass's step, which comes from the cost
of the intro's last frame. The engine calculates that cost (the battle track's attach and the intro
style's work) and starts with retail's step on all three filmed entries ([open
thread](../subsystems/battle-stage-camera/camera-opening.md#the-openings-rand-order)):

| Entry | Step | Discards |
|---|---|---|
| `vozz_genesis_tree_songi` | `4` | two |
| a `noaru` random fight | `1` | five |
| the Queen Bee | `2` | four |

With a party of three, retail runs the sweep and name-hold passes at `3` for thirty passes after the
load. The engine calculates the cost of these passes too, and takes retail's `63` from the loader to
the round start. Grade `disassembly` + `capture`.
