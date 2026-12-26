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

The engine side also writes `engine.records.csv` (`tick,flat,pc`): every script context it steps,
and the touched record the talk runner holds, under the placement's flat index. A row pairs with
the `record` column of retail's actor row for that flat, the context's cursor `+0x9E`.

Output goes under `captures/`: it reads retail RAM and stays out of the repository.

Both sides write headings in retail's space: retail's `+0x26` raw, and the engine's player and
placements half a turn (`2048`) round from the engine's own `0` = `+Z` word. Compare headings
modulo `4096`, because retail keeps an unwrapped word (`5958`, `-1024`).

Terms used on this page:

- A **placement** is an actor that the scene's MAN file puts on the map. "Flat `21`" is the
  placement with that index, counted from the first placement of partition 1. The index is re-read
  when a film crosses a scene change.
- A placement's **seat** is the position it stands on.
- To **seed** a value is to copy it from the save state into the engine before the film starts.
  Only the harness does this; play never does.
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
[NPC talks](#npc-talks),
[The frame-cost gates](#the-frame-cost-gates),
[Findings](#findings).

## Running it

### Pad input

A span names any pad button on both sides (`UP`, `CROSS`, `L1`, `TRIANGLE`, `START`, ...); spans that overlap hold their buttons together, so `10-90:UP,10-90:RIGHT` is a diagonal.

`LEGAIA_RC_WALK_PAD=<file>` drives the engine side from a file in place of the spans. Its rows are
`tick,0xMASK`, one per change of the held word, as a `LEGAIA_DIAG_TICK_DIGEST` run writes them.
`autorun_field_walk_film.lua` takes the same rows as `LEGAIA_PAD_FILE`.

A retail pass reads the pad that the probe set one vsync earlier, and a pass is on a game frame,
so a pad file made from an engine digest has to be replayed on retail two vsyncs early: each row
goes in at `tick - 2`, and a one-vsync press is widened to two vsyncs, on the retail side only.
`retail - 1` of a draw then pairs with the engine tick.

### Recompiler and interpreter

The retail side records on PCSX-Redux's recompiler (`--fast`). On some states the recompiler
hangs: `rim_elm_queen_bee_battle` leaves the CPU in a BIOS handler on its first vsync, and the
game appears frozen for 700 vsyncs. A film whose frame-pacer ring cursor (`0x8007B758`) never
moves over its last 60 vsyncs is re-recorded on the interpreter, which runs the state on into its
fight. `--interp` forces the interpreter.

### Engine settings

The engine side is seeded as in the [retail comparison corpus](retail-compare/seeding.md), with
the camera on the state's pose and the options that both play hosts turn on: the compass bias, the
edge wall probes, terrain follow, solid and living NPCs. `--run` sets the Field Move option to
Run; read it from the retail side's step (a run step is `24` at frame step `2`, a walk step `16`),
since the seed has no host to mirror it.

<a id="reading-it"></a>

## Reading the output

A retail pass is a row where the player or camera changed. The engine walks one
vsync at a time and eases on the pass grid, so each retail pass pairs with the last
engine row at the same position, and the summary counts the camera fields that differ.
Look at the pairing count first: if it is low, the two walked different paths.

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

The player's two clip cursors step once a pass by the step times the frame step, and draw after
the step, so a row where the two frame grids agree reads the same cursor on both sides.

The view depth is the one that the draw walk `FUN_8001ADA4` wrote on the last frame (the `MVMVA`
of the origin at `0x8001AE20`). With the other three inputs it shows when the walk drops a model
by its near reject (depth under `0xA1` on the kind-`1` arm).

The placement report is keyed on the flat index. A wanderer's heading and position depend on its
history of `rand()` draws, so a wanderer that parts from retail after a few dozen vsyncs is not a
finding by itself. A placement that is off retail from the first row is.

A state saved during a walk has one more pass of the old pad queued, so the first pass differs, as
in the first row of `kor3_field_route_walk`.

### Screenshots and saved states

`LEGAIA_SHOT_EVERY=<n>` (with `LEGAIA_SHOT_FROM` / `LEGAIA_SHOT_TO`) keeps a screenshot every `n`
vsyncs (`shot_<vsync>.raw`, [`raw2png.py`](../../scripts/pcsx-redux/raw2png.py)). `LEGAIA_SAVE_AT`
saves states through a beat, which a scratch manifest can then give to the image channel.

### Random draws per channel

The engine also writes `engine.draws.csv` (`tick,flat,draws`, each ambient channel's `rand()`
draws), to compare with a retail breakpoint on `0x80056798`. The film runs the fog pool's render
step as a play host does (`NativeSession::fog_render_tick`), since the live count that the step
writes gates the next tick's fog spawns and their draws. It starts from the state's fog records
(`retail_fog_live`, the records with no step back to the displayed frame).

### Sound cues

Both sides log the cue ring. Retail's `cues` column is the ring's four ids (`0x8007B6D8`, `-1`
empty). An id that newly fills a slot is a push: the ager empties a played slot the frame after,
so a repeated push shows as a new fill. The engine's column is the ids that its producers handed
out that tick, read from a tap on `World::take_sfx_ring_ops` (`World::open_sfx_ring_tap`), since
the session drains the ring for its director inside the tick. The report pairs each retail push
with the engine's nearest push of the same id and prints the offset in vsyncs.

The hosts key the pause menu's sounds themselves (`AudioDirector::queue_ui_cue`), so these are not
on the engine's ring. They are keyed from the edge that the menu reads
(`BootSession::pause_menu_edge` after the slide gate). In the retail-faithful mode a confirm
sounds two vsyncs after the press and a cursor step three, and nothing sounds before the wipe
opens the menu.

The session's own menu step keys the sound by the same rule
(`field_menu_dispatch::pause_frame_blip`, read back with `BootSession::take_pause_menu_blip`), and
the film writes it to the column, with a confirm for an open that does not come from the field VM,
because retail's ring carries all of them. `LEGAIA_RC_NO_MENU_CUES=1` leaves them out. The menu
films from `town01_field_card_boot` and `conc_field_card_boot` pair every retail push on its
vsync, the open's `0x20` included, and a Down during the open wipe sounds on neither side.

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
| [Fog](#fog) | The fog records and their count, which gate `rand()` draws | `LEGAIA_RC_NO_FOG_WALK=1` (the pending walk) |
| [Morph envelopes](#morph-envelopes) | The phase of each pulse | `LEGAIA_RC_NO_MORPH_SEAT=1` |
| [Ambient parts](#ambient-parts) | Each part's program and position | `LEGAIA_RC_NO_PART_VM=1` |

The scene's clip banks are not copied, but `LEGAIA_RC_NO_CUE_DRAIN=1` runs the film without them
([clip cursors](#clip-cursors)).

### Scene change in progress

A state saved during a scene change restores the scene-change actor (`RetailObs::departure_countdown` / `departure_state`: the countdown `gp+0x710` while the screen byte `0x8007B648` reads `0x80`, and `+0x1A` of the `FUN_80021934` actor). The engine's parked hold takes the countdown as RAM holds it, less the frame steps the film has opened, and ticks the actor on the engine's own frames.

For an actor still in state 3, the rest of its chunk read is computed from the sectors that the CD driver still has to deliver (`RetailObs::cd_read_sectors_left`, `gp+0x968` while `gp+0x988` holds the read, at the drive's `0.4` vsyncs a sector; [cutscene](../subsystems/cutscene.md)). `son_arrival_from_doman`, `doman_arrival_from_korb2` and `s2_rimelm_town01` then leave the world map on retail's vsync. With a new actor, `s2_rimelm_town01` would leave `map01` at vsync `70` where retail leaves at `32`.

### Pad buffer

With the retail pad pipeline, the film restores the pad that the state's last frame latched
(`RetailObs::pad_buffer`, libpad's buffer at `0x800840F8` inverted,
`World::seat_retail_frame_pad`), because the frame after the save reads it before the film's own
pad. Example: `kor3_field_route_walk` steps once more under the route walk's Left before turning
under the film's Up, and so follows retail onto its warp pad; `tower_field_walk`'s `rng` agrees to
its end (`52` to `150` of `150`).

This applies only to a state saved inside the frame pacer's wait (`RetailObs::vsync_phase` past `0`), whose next pass opens on the film's first vsyncs, on the buffer as saved. A state saved on the vblank its frame opened on has built that frame's pad already and reads the film's next; `kor_field_route_walk` and `kor4_field_route_walk` (phase `0`) stand still on retail. With the pad restored they would step once and every camera row would differ (`298` of `299` each, `0` without it).

### Encounter steps

Both sides write the region roll's step counter as `enc` (retail's `_DAT_8007B5FC`, the engine's
`World::encounter_step_counter`). The film copies it, because a memory-card load does not contain
the steps left before a fight. A film from `karisto_sol_pre_encounter` (counter `14`) rolls its
fight on retail's first tile crossing, and a `map02_field_door_hop` walk drains `42` a crossing on
both sides.

### Script waits

For a state saved inside a record's `4A` wait, the wait is set to retail's `+0x54`
(`ScriptGate::seat_wait`). Without this the wait would end once the engine's own count reached
retail's. The count climbs by the frame step, so at step `4` it could be up to three past
retail's, and the wait would end a game frame early. In `concend_field_door_hop`, `P2[0]`'s
`4A 78` then bound flat `8`'s clip `26` at vsync `73` against retail's `77` (clip rows off retail
`227`; `0` with the wait copied).

### Open doors

The film takes each placed object's script-owned collision-exempt bit `+0x10 & 1` from the state's RAM (`RetailObs::object_exempt`, `World::seed_object_prop_exempt`): a door the state holds open (`mei_house_door_pcsx`, `0x08008881`, its clip at the open end) stops blocking from the first step. With a solid door, the film's first step would touch it and run its record before retail's walk-on.

Bit 1 of the same word is not copied. It is the visibility cull that `FUN_801D79E8` rewrites every actor tick, so in a state it depends on the camera's window and not on the door: `s4_rimelm_door_transition` holds the house's inner door (`town01` record 32) at `0x08008882` from the street, and retail's word reads `0x08008880` from the vsync the outer door's warp lands. With the bit copied, the inner door would never block or be touched again, and the film would walk the player through it to the far wall where retail takes the warp back out at vsync `286`.

### Clip cursors

The film copies every drawn actor's clip cursor from the state's RAM
(`RetailObs::object_clips_ram`, through `World::seed_object_prop_clip`), so that the columns
compare how each pose moves from retail's own phase.

If the state holds a placement on another clip than the scene entry bound, the state's clip is
bound first. `town01`'s ambient villagers, for example, are on their standing move `11` in the
state, while the entry bound their walk `12`. The clip is the actor's move request `+0x5C`. An
ambient stream's VM holds its own copy of that word, so the copy is written too
(`World::script_npc_move`); otherwise the stream's next tick would ask for the old move and
replace the clip. With both written, `retock_innkeeper_talk_open`'s innkeeper (flat `50`) holds
retail's clip `8` under the open talk, where his stream would have bound its `9` one tick in (clip
rows off `299` to `0`).

The clip's control word `+0x62` is written to the channel's context together with the cursor,
because the advance reads it there every tick. Without it, a clip that retail holds at its end
(`+0x62 & 2`) would clamp back a frame on the next tick (`chapter2_garmel_pre_songi` clip `23`,
`239` to `224`). Kingdom maps are included, since the same driver runs their placements (`map01`'s
parked flats `15..=17`). Over the idle set the placements' cursors then agree on nine rows in ten,
against about a fifth without the copy. The remaining differences are a wanderer changing clips on
its own stream, a cursor bound off the seat's record, and the clamped one-shots a scene entry
plays to their end.

The engine side binds the scene's actors as a play host does (`scene_actors::bind_scene_actors`), which also hands the session's headless frame tail the scene's clip banks (`SceneHost::headless_clip_banks`). The clip cues need these banks. Without them the player's scene picks would not resolve, and an ambient walker would keep its entry clip for the whole film, because its switches between walking and standing would be dropped.

### Wanderers and the random seed

The film copies every wanderer's ambient stream and the world seed from the state's RAM
(`retail_compare::retail_ambient_streams`, `World::seed_ambient_stream`), and `engine.csv` carries
the seed word in its `rng` column against `walk_film.csv`'s `rng`. While the player walks freely
the two agree draw for draw, until an engage or a touch separates the runs.

A stream that has not started in the state is restarted from its head. Such a stream has no
variant selected, `+0x86` at zero and its cursor at the head, because it has waited on its
placement's halt since the scene was entered. `doman_field_card_boot`'s flat `21` is in its
prologue's budgeted `38 80 3C` until vsync `20`, and with the restart its first draw lands on
retail's vsync `103`; the seed's own run leaves the stream one wait ahead.

### Fog

The film uses the live count that the state's last render step wrote (`_DAT_8007BCA8`, `RetailObs::fog_live_count`), because the first pass's spawner reads it. A state saved between a pass's spawns and its render step holds more records up than that count (`field_walled_collision_pin`: 73 against 66).

A state saved inside a frame, after its actor pass and before its render pass, holds that frame's new fog records before their first step: records at age `0`, more of them than the live count. Retail's first step past such a save is that frame's fog walk, so the film runs one walk at the frame step before its first tick (`pending_fog_walk`).

For a state saved inside the walk itself, only the rest of the walk is run. The walk zeroes the
live word before it starts and adds each survivor as it passes it, in slot order (`0x8003F398`,
`0x8003F3C8`). So if the table already holds fog sheets and the word is smaller than the number of
records up, the word shows how far the walk got: the first `live` records have taken the frame's
step and the rest have not. `vell_fog_field` holds `24` up under the word `14`; its first vsync
steps the ten records past the fourteenth and none before them, and the film walks just those
(`PendingFogWalk::From`). Walking all `24` would free every aged-out record one pass early, and
the spawner would find a free slot that retail's does not have (`rng` agreement `29` to `150` of
`151`).

A frame whose emitter spawned nothing leaves no age-`0` record, so the film also reads the table
that the frame is building. The frame opener `FUN_8001698C` points scratchpad `0x1F8003F4` at it
and clears it. A table that holds packets but no fog sheet (`retail_frame_table`) was saved before
the render pass reached its fog stage, as in `bylon_mist_gala_goes_ahead`, which spawns nothing
over its cap. Without the walk every record would age and be freed a pass behind retail's, and the
first spawn after a record faded out would find a full pool where retail's has room.

`LEGAIA_RC_WALK_FOG=1` writes `engine.fog.csv`: the live count and every record's
`slot:age:rate:x:z:y`, a tick.

### Morph envelopes

The phase of a pulse depends on the time since it was armed, so the film copies each placed
object's op-`0x4B` morph envelope from the state's RAM (`RetailObs::morphs_ram`,
`World::seed_field_morph`). `jou_field_card_walk`'s mounds then agree weight for weight
([field-ambient-fx](../subsystems/field-ambient-fx.md#two-objects-on-one-mesh)).

### Ambient parts

The film copies each live ambient part's program from the state (`retail_part_vm`,
`World::seat_ambient_part_vm`): the PC `+0x70`, the wait `+0x54`, the loop PCs and counters
`+0x88..+0x8E` and `+0x5C`, matched to the engine's parts record by record, in list order. A
part's waits run on the game pass from its spawn, so the pass of its next `rand()` op depends on
the time since the scene entry. Without the copy `koin1`'s parts stand on other PCs and waits than
the state's (`0x5EE` at PC `20`, wait `96`, against retail's `38`, `24`).

Each part's position `+0x14..+0x18` is taken as well, because the frame-cost model's draw walk prices a sprite part by it. With the seed's positions, `doman_arrival_from_korb2`'s thirty-nine sparks, all behind the camera on retail, would be priced as drawn, `43` hblanks too much. Banks and render state stay the engine's. `LEGAIA_RC_PART_DIAG=1` prints both sides' parts.

If the state holds more live parts of a record than the seed created, the missing ones are added as copies of the engine's first part of that record, each with its own program: `map02_field_door_hop`'s spawner `0x148` holds eighteen `0x1D6` children against the seed's eight, and each child's random-operand op (`0x801D371C`) draws on its own pass, so the film's `rand()` agrees to its end. If the engine holds more, the surplus is removed from the end of the list: `garmel_zeto_appears_rising` holds twenty-nine of the spark record `0x728` against the seed's thirty-six, and without the surplus the film prices `318` against retail's `312` (`332` with it).

## The music's columns

`--audio` also compares the music. The cue ring shows what a script asked for; these columns show
what the sound driver did: the steps of a track swap, a door's close and re-attach, the first note
of the new track, a side-band bank load.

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
| Engine | `word`, `track`, `playing`, `swap`, `vol` | the host's track word, the director's attached track and its sequence's volume, the swap walk in flight |
| Engine | `mk`, `ck`, `mv`, `cv`, `fired` | the tick's key-ons and the sounding voices by bus, and the cue ids the scheduler keyed |
| Engine | `side_req`, `side_ack` | `World::side_band_pair` |
| Engine | `pager` | the typing box's window phase as that state (`WindowPhase::retail_state`), `1` with no box |
| Engine | `av`, `s_off` | the same voices' volume registers; the byte offset of the event the sequencer waits on, counted as `f_off` is |

The engine side opens its session with the hosts' audio director behind a detached output (`LEGAIA_RC_WALK_AUDIO`), settles it as the audio sweep settles one, and steps the audio frame once a tick (`audio_sweep::film_frame`), pulling one video frame of samples through the mix so the sequencer and the voices run on their own clock. Without the flag the film runs as before and the engine's music columns read `-1`.

`LEGAIA_RC_WALK_WAV=<path>` also writes that mix to a 44.1 kHz stereo WAV, with the sounding score stood on the state's own bar first; the PCM oracle's [mix channel](../subsystems/audio/pcm-cast-core.md#seats-of-the-mix-channel) reads a field state through it.

An `--audio` film also stands the score on the state's own bar (`LEGAIA_SEAT_SCORE_FILM`), so the two sides' read positions can be compared. A state whose source plays another track than its track word names, as behind a door that kept the music, starts the film on the track it sounds.

### Edges that are paired

The report pairs each retail edge with the engine's nearest edge of the same kind:

| Edge | Retail | Engine |
|---|---|---|
| `word` | the track word changes | the host's word changes |
| `swap` | requested and loaded part | the swap walk opens |
| `close` | the source's open word falls | the attached track goes |
| `attach` | the source open with its sequence's play flag up | the attached track changes |
| `key` | the first new score voice after an attach, on the vsync its KON is flushed | the first key-on on the score's bus after one, a row on |
| `stop` | the source stays open and its sequence stops | the attached track stops playing |
| `side` / `ack` | the side-band pair parts and levels | the same pair |
| `amb_on` / `amb_off` | any of cue voices `16..21` sounding for six vsyncs, a placed emitter's loop: the voice record's `+0x06`, the envelope the flush read last | the same voices on the cue bus, each held sounding two rows past its envelope's zero (the driver's view) |
| `cuekey` | a cue-slot voice record newly sounding, one edge a voice | key-ons on the cue bus since the last row, one edge a voice: a ring cue's, a screen's blip and an emitter's alike |

The two `key` columns describe the same flush and differ by one row. Retail's calc stages the
note-on, raising the voice record's `+0x6`, and the next calc's head flush writes the KON
(`jal 0x80065BAC` at `0x80062FDC`); the film samples ahead of each vsync's calc, so the record
shows on the flush's vsync. The port writes its KON at the end of the vsync on which the note-on
fired, so its key-on row is a vsync before it ([open
threads](../reference/open-rev-eng-threads.md)).

Other pairing rules:

- Retail's `attach` is the play flag and not the open word, because the poller opens the source on
  its install pass and plays it on the next
  ([audio](../subsystems/audio/bgm-swap.md#the-swap-takes-a-settle-and-a-read)). Pairing the open
  with the engine's attach would hide a frame.
- A cue-slot record drops for a vsync and returns inside one cue, so a bit that was up within the
  last three rows counts as the same key.
- A retail cue with no ring push on the engine's side pairs with the scheduler's key of that id.
- Retail's `cuekey` cannot show a cue that keys voices still ringing from the last one: their records
  never drop, so there is no edge. The engine counts key-ons and reads extra there. In `uru_p2_31`
  cue `0x205` on vsync `1678` finds voices `22` and `23` ringing from `1514`; an exec watch on
  `FUN_80065034` and `FUN_8006B854` shows retail keying both.
- The cue column is read sixteen vsyncs past the field's end, where the battle-start cue lands.

Two stretches are left out of the pairing:

- **The load of the field init** (all in game mode `2`). Its entry slice stores the word and the
  side-band request, and the poller's pairs part and level, all behind one black screen. Only the
  close, the attach and the first key are paired there, on both sides.
- **The fight**, for a film that runs on into one. It is scored up to the vsync on which retail
  leaves the field's modes (`2`, `3`, the menu overlay's `0x17`), because the battle's own cues
  use another queue.

A film that pages its dialogue by mashing Cross also measures the dialogue's pace. A box that the
engine closes a few vsyncs sooner takes an earlier press of the mash, so the offset of every later
cue moves by the mash period. In such a film read the cue order and count first, and the offsets
relative to the last box.

### Score position and emitter levels

Two checks compare values and not edges:

- **Score position.** For every vsync on which retail's read cursor moves on, the report takes the
  nearest engine row that waits on the same event. The lag shows whether a menu, a box, a door or
  a fight's start held the music back, skipped it or started it over.
- **Emitter levels.** For every vsync on which retail sounds a placed emitter, each voice's left
  and right volume registers against the engine's within six vsyncs, because the two sides'
  passes open up to a frame step apart and a level changes once a pass.

<a id="a-fight-in-a-film"></a>

### A fight in a film

`--audio` stops scoring at the vsync on which retail leaves the field. `--fight` goes on through the
fight and the return: the battle-start cue, the silence behind it, the battle score's first voice,
every cue pushed in the fight, and the field's track and first key-on on the way back.

```bash
scripts/ci/walk-film.py karisto_sol_pre_encounter --audio --fight --frames 1400 \
    --pad 5-200:UP,520-524:RIGHT,560-564:LEFT    # a step into a random fight, Run, Yes
```

The film's `b_flow`, `b_state` and `b_side` columns date each step of the fight on both sides. Compare
the command flow before the cues: when one side opens its prompt later, or takes one press fewer,
every later cue is another turn's. Hold each tap for six vsyncs. Retail reads the pad once a battle
frame, so a tap of three can fall between two frames and be missed on one side only.

A fight past its first turn does not pair cue by cue. The two sides draw another number of `rand()`
words, so the turns differ. Compare what does not depend on the draws: the start cue, the silence, the
first voice of the battle score, the menu's blips, the victory theme and the field track's return.

In a listening film the engine's fight waits on the pad and takes the hosts' battle step
(`BootSession::step_battle_presentation`), so what leaves the world off the ring sounds too. On that
film, with the first field frame past the fight on vsync `1268`:

| Edge | Retail | Engine |
|---|---|---|
| battle-start cue `0x1F` | `46` | `46` |
| the field's last voice ends | `61` | `57` |
| the battle score's first voice | `179` | `179` |
| the round prompt's Run and its confirm, `0x20` each | `522`, `564` | the same |
| the field's track plays from its head | `1213` | `1214` |
| its first key-on | `1229` | `1230` |

The first field frame stands on `1269` in the engine, one vsync late. The flee waits twice on the drive:

- **In action state `0x0B`.** The round start's pick raises the side-band stage `ctx[+0x276]` on
  vsync `501`, but the drive is still on the [fight's opening
  reads](../subsystems/battle-stage-camera/intro.md#reads-behind-the-opening) (`DAT_8007BD71` reaches `0xFF` on
  `543`). The two slots land by `615`, so a player who runs from the first prompt within a second waits
  for them. The last read lands on `537`; the loader stores `0xFF` two passes on (step `14`,
  `0x80052684`), its next pass is the first through the `0xFF` arm (`jal 0x801F17F8` at
  `0x80052750`), which only asks for the slot, and the slot's read is issued on the pass after, `548`.
  The port's walk steps once a battle pass through the same passes (`battle_load::LoaderWalk`).
- **In the teardown read.** `ctx[+0xB]` stays set for `207` vsyncs here, at three a pass, and for
  `190` on `rugi`, at two ([escape
  exit](../subsystems/battle-round-loop/case-notes.md#escape-exit)): the loader steps a state a pass,
  and so does the port's. Its last read fills the largest free heap block, up to `197` sectors
  (`FUN_8002B790` at `0x801F6F08` of PROT 0978; `145` on `rugi`, `144` here).

### The film set

[`film-sets/field-sound.txt`](../../scripts/ci/film-sets/field-sound.txt) names the set and [`field-sound-films.py`](../../scripts/ci/field-sound-films.py) runs it, the retail side cached under `captures/film-retail/_w69-field-sound/`. Its table is one row a film: the cue pushes (retail's count, paired, widest offset, retail-only, engine-only), then the heard edges (`close`, `stop`, `attach`, `key`), the script-side ones (`word`, `swap`, `side`, `ack`) and the emitter's (`amb_on`, `amb_off`) the same way.

### Results of the set

Offsets are engine minus retail, in vsyncs. `0` is the same vsync.

- **Score position.** Every film of the set keeps the score within one vsync of retail's read
  position, across doors, swaps, the inn's replay, boxes, chests and the start of a fight.
- **Track swap.** A committed swap plays three passes after its commit. `kor5` `P2[5]` closes the
  old track on vsync `41`, opens the source on `47` and plays on `50` at frame step `3`;
  `garmel`'s pre-Songi commit closes on `32` and plays on `38` at step `2`. The engine's attach
  and first key-on read `0` on both.
- **Side-band load in mid-scene.** It is counted in game frames. `nilboa`'s Delilas intro requests
  `2093` on vsync `313`: its opening passes fall on frames of `4`, `3` and `3` vsyncs, the read
  runs `323..379`, and the acknowledge lands on `383`, `70` vsyncs after the store. The record
  behind its barrier then stores the track word on `395` and rings its hop cues on `603` and
  `605`. The engine reads `-1`, `0`, `0` and `0`.
- **A door that restarts the music** fades it during the load. `korout` into `kor`: mode `2` on
  `105`, the sequence's volume stepping `107 -> 1` from `108` to `214`, the source closed on
  `235`, the new track playing on `291`, its first key on `307`, the side-band bank acknowledged
  on `345` and mode `3` on `346`. The engine's volume walks the same steps; its close, attach and
  first key read `-2`, which is the offset of the door's own walk-out. `korb2` into `doman`,
  `juui1` into `rugi` and `dolk` into `map01` have the same `55` vsyncs from the attach to mode
  `3`, and the engine's attach is within three of each.
- **A door behind sub-op 6** changes no sound. `map01`'s Genesis Tree record into `vozz` and
  `koin2`'s door into `kor` cross their load with the source open and playing, and neither side
  closes, attaches or keys.
- **Paged dialogue** keeps the pager's pace, given the pager's rest and press rules
  ([mes](../formats/mes.md#between-two-boxes-the-collapse-and-the-rest)). `garmel`'s pre-Zeto cue
  rings on retail's vsync and its commit three off, `kor5`'s late cues ring on it too, and a
  three-page town talk reaches every page wait within a vsync over three talks. A mash amplifies
  any difference in phase before a box, so these films also test the field frame-cost model:
  `nilboa`'s intro pairs its thirteen cues within two vsyncs.
- **Inn stay.** It stops and replays the track. `retock`'s stay arms the timed release on vsync
  `142`: the volume walks `107 -> 16`, the sequence stops on `240`, replays on `356` and keys its
  first chord on `372`. The frames during the rest clip's read run four vsyncs each. The last of
  them is the frame that its `Pause` falls in (`734` hblanks on a `--cd-trace` recording, the
  `Pause` `2.5` vsyncs in), so the replay's own frame runs four as well. The engine prices that
  frame from where the read stood when the frame opened, on the re-price too
  (`World::field_cost_open_xa_left`), and both stays' stops, replays, chords and confirm cues read
  `0`.
- **Placed emitter at a door.** Rim Elm's shore loop (cue voices `18..20`) falls silent on vsync
  `32` as the player walks into a house, and the engine's within a vsync of it.
- **Start of a random fight.** The start cue is stored during the battle intro.
  `karisto_sol_pre_encounter` leaves mode `3` on vsync `39` and stores `0x1F` on `46`; the
  engine's intro stores it on `43`. The film reads the engine's battle cue queue while the intro
  runs the frame, because the cue goes through that queue and not through the ring.
- **A chest, a picker confirm and a shop's cancel** read `0` each (`chest_open_trace_pcsx` `0x2D`
  and `0x2C`, `retock_inn_stay_prompt` `0x20`, `shop_arms_root_retock_retail` `0x37`). The shop's
  cancel is Circle; Triangle closes it in the port only.

#### `garmel`: the pre-Songi box

Both cues of this box ring eight vsyncs late in the engine. Retail's box opens on vsync `118`
under a press, and its frames there cost `263` to `269` hblanks. The opening call (state `2`)
therefore spends that press, the page skips on the next (`0x0D` on `126`) and turns on the one
after (`0x19` on `132`, the collapse from `134`). The engine's pass grid is retail's through the
film, but it reads the first press a frame later, types the page through (`0x0D` on `128`, the
wait on `134`) and turns on the press at `140`.

[Which call reads a press](../formats/mes.md#between-two-boxes-the-collapse-and-the-rest) depends
on the cost of the frame before, against `263`, and retail's two frames there read `263` exactly.
The engine prices those frames `250..251`, a hblank under the `252` that takes the vblank; the
interpreter's work for them is `252..254` (`captures/film-retail/_w80-s1/songi_box`). With the
work outside the passes at its measured figure (`LEGAIA_FIELD_COST_OTHER_MEASURED=1`, [the derived
model](../subsystems/engine/derived-frame-cost.md)) both cues ring on retail's vsync.

#### The end of an emitter's loop

The engine's `cv` column holds each cue voice sounding for two rows after its envelope reaches
zero, to match what retail's column reads. Retail's `cv` is the voice record's `+0x06`, the `ENVX`
that the flush read last (`FUN_80065BAC`). A key-on raises it as it is staged, a key-off leaves it
(`FUN_80067480` clears `+0x00`, `+0x04` and the held mark), and the release that the key-off
stages is written at the next blank's flush.

Example: `map01`'s revival frees its emitter's part on the pass at vsync `556`. The tone's linear
release (`ADSR2` `0x5FCD`) runs `22.3` vsyncs, and the record reads zero on `580`, the pass plus
`24`. The engine's voice reads zero `22` rows past the same pass. The two rows are the flush's
read and the one flush by which the port's voice writes run ahead of retail's. That lead applies
to the whole driver: a ring cue, an emitter and a score note key in one flush, as retail's do, so
a cue keeps its place against the score.

What remains on the emitter rows is pass phase: `kor5`'s two off edges read `-3` and `-4` at step
`3`, and `map01`'s `-2` is behind retail's four-vsync frame at `543`.

## The game frame's phase

A save state is taken on one vsync of a game frame that is several vsyncs long, and the length of
the next frames depends on what earlier frames cost. The film copies both from the state, along
with a few values that set the price of a frame. As above, only the harness does this.

| Value | Off switch |
|---|---|
| [Phase](#phase-of-the-saved-frame): the vsync of the frame | - |
| [Frame step](#frame-step): the ring of recent frame times | `LEGAIA_RC_NO_FRAME_RING=1` |
| [Cost level](#cost-level) that the model is anchored on | `LEGAIA_RC_NO_COST_ANCHOR=1` |
| [Walk-region box](#walk-region-box) | `LEGAIA_RC_NO_REGION_BOX_SEAT=1` |
| [Score position](#score-position) | `LEGAIA_RC_NO_SCORE_SEAT=1`, `LEGAIA_RC_NO_SCORE_HANDOVER=1` |
| [Party HUD countdown](#party-hud-countdown) | `LEGAIA_RC_NO_HUD_SEAT=1` |
| [Field Move option](#field-move-option) | `LEGAIA_RC_WALK_RUN=0` / `=1` |

### Phase of the saved frame

Retail's pass runs once every frame step of vsyncs. The frame pacer `FUN_80016B6C` waits each
frame out with libetc `VSync(step)` (`jal 0x8005FB84` at `0x800171C0`), which stores the vblank
count on return (`0x800797D4`, `0x8005FC8C..0x8005FCA0`). The vblank counter `0x8007A894` less
that store is therefore the vsync of its frame that the state holds (`RetailObs::vsync_phase`),
and the next pass opens `step - phase` vsyncs into the film.

The engine side sets its game-tick accumulators to match (`actor_vsync_accum` and the same counter
of the CLUT bank): `phase - 1`, and on a phase of `0` it holds the first vsync. Placements off
retail, before and after:

| Film | Phase | Own phase | State's phase |
|---|---|---|---|
| `conc_field_card_boot` | `0` | `12` | `0` |
| `conc2_field_route_walk` | `0` | `14` | `0` |
| `dolk2_market_noa` | `1` | `9` | `1` |
| `koin1_field_route_walk` | `2` of a step-`3` frame | `5` | `3` |
| `town01_field_card_boot` | - | `5` | `0` |

### Frame step

The step is measured, and is not a constant of the scene. `FUN_80016B6C` puts each frame's time in
hblanks into a sixteen-entry ring (`DAT_80084098`, cursor `gp+0x440`). The step is the longest
entry against the `0xF0` / `0x1FE` / `0x2D0` rungs (the costs at which a frame takes one more
vsync), raised to the floor `DAT_8007B9D8`, which the field init stores as `2` on every field
scene and every world map (`0x801D6990`). A state saved a few frames after a slow stretch
therefore runs on at the raised step until those samples leave the ring.
`garmel_zeto_appears_rising` holds ten clamped samples (`700`) behind six of about `450`: retail
runs ten more frames at `3` and then `2` for the rest of the film.

The film copies that ring (`RetailObs::frame_cost_seat`, `World::seed_frame_cost_history`): the
history, its cursor, the step bytes `0x1F800392` / `0x1F800393` from the scratchpad, and the
newest sample as the cost of every frame that follows. The engine then resolves each next step by
the ported rule and waits the step of the frame that just ran, as the pacer's `VSync(0x1F800392)`
does before it stores the new one. A newest sample that reads the clamp under a step of `4` is a
frame past the `0x2D0` rung, and is costed there (`map01_tree_revival_cutscene` holds `4`).
`LEGAIA_RC_NO_FRAME_RING=1` keeps the state's step for the whole film.

A cost that changes after the save is not in the ring. `doman_field_card_boot` (`432..449` hblanks
at the save) and `korout_field_door_hop` (`471..496`) start under the `0x1FE` rung and cross it
inside their films, after which retail steps `3`. `field_walled_collision_pin` (`700..718`)
crosses `0x2D0` and steps `4`.

### Openings that no sample dates

A film with `--seat step` runs the engine on the recording's own frames, and works out where each
frame opened from its time in the ring. The ring clamps at `700`, so a film that starts on heavy
frames gives no date for them. `recorded_frames` then tries each possible opening and keeps the one
that leads to the first measured sample behind the clamp. Where several do, the frame behind the
first decides: one that runs past its own step waits for nothing, so the next opens on the row
after its sample. `conc3_ceremony` and `genesis_map01` were off for this reason alone.

### Cost of a music install

Installing a track costs frame time, and an install that retail had finished before the save must
not be charged to the film.

- A swap that the seed's replay started and retail had finished at the save (its requested and
  loaded index `0x8007BAB8` / `0x8007BA9C` agree, `RetailObs::bgm_swap_in_flight`) charges no
  frame (`World::forgo_bgm_install_price`). `vozz_genesis_tree_gala_at_tree` would otherwise step
  `3` for sixteen frames where retail steps `2`.

- An install that the seed's replay runs while the cost model is off charges nothing either
  (`World::tick_bgm_swap`), because the model is only turned on for the film, after the seed. The
  replay of `nilboa_delilas_family_after_pose` installs `2028` before the state's own swap to the
  next track. Charged on the film's second frame, it would make the film step `3` where retail
  steps `2` until its own commit.

### Cost level

The engine prices a field frame from what it draws ([the field frame-cost
model](../subsystems/engine/field-frame-cost.md#the-field-frame-cost-model)). A film anchors that
price on the state's measured cost (`World::anchor_field_frame_cost`): each frame costs the ring's
level plus the change that the model prices since the start, so the ring gives the level and the
model gives the changes. Without an anchor (`LEGAIA_RC_NO_COST_ANCHOR=1`) the model runs as it
does in play.

The level is not the newest sample, because one frame's time includes its own interrupts (a
score's note burst, a CD completion), which the model prices as they come.

| Level | Used when | Example |
|---|---|---|
| median of the ring's newest eight samples under the clamp | by default | `kor4_field_route_walk`'s newest reads `485` where the frames after the save measure `471..480`. `doman_field_card_boot`'s `rand()` run reads `118` of `139` on the median, `102` on the newest |
| second lowest of those eight | the score's note term is on ([below](#score-position)), since the model then prices every burst itself and interrupts only lengthen a frame | `kor4`'s median `483` is `11` hblanks over the `472` that its frames settle at once the save's CD read ends; on it the six-note vblank at vsync `167` crossed the `0x1FE` rung that retail's stays under |
| the newest sample | `LEGAIA_RC_ANCHOR_SAMPLES=1` | - |
| another rank | `LEGAIA_RC_ANCHOR_RANK=<n>`, a probe | - |

No film's step changes because of the anchor: the model's change over `doman_field_card_boot` and
`korout_field_door_hop` stays under the `0x1FE` rung that retail's crosses.

The anchor is taken once the camera and the fog pool match the state's, with the sheets that a
walk over a copy of the pool emits counted, because an installed snapshot carries none. Anchored
on an empty sheet list, `retona_field_card_boot` read its `45` sheets as a cost rise on the first
walk.

A still keeps the state's measured step for its whole seed and settle, the image child too
(`LEGAIA_FIELD_FRAME_COST=0`): the model is the estimate that play uses where no capture says what
a frame costs.

#### Emulator core of the state and of the film

The ring was measured on the CPU core that saved the state, and a film may be recorded on the
other. PCSX-Redux's interpreter charges a cycle for each data access (`Memory::read32` and the
writes in `src/core/psxmem.cc`), where the recompiler loads and stores a constant address through
a direct pointer and charges nothing (`recompileLoad` in `src/core/DynaRec_aa64/instructions.cc`).
States that a breakpoint script saved ran on the interpreter (Lua breakpoints fire only there),
and the films run on the recompiler (`run_probe.sh --fast`).

Played from `korb3_field_walk` with the walk film's own script and pad (recordings
`captures/film-retail/_w80-s2f/korb3_core_{timing,fast}`), the interpreter (`--timing`) measures
`436..446` hblanks a frame and the recompiler `430..441`, `5..7` more frame for frame. The state's
ring reads `438..447`, so anchored on it `korb3_p2_2` stands `7` over its recording's level and
prices `korb3`'s BGM swap read past the `0x1FE` rung.

The sound films run anchored, and `field-sound-films.py --play-cost` runs them on play's own price.
It goes with `--propose` and not with `--check`, because the committed sound baselines hold anchored
runs. Play's price is the closer gate for the door and cutscene films: their rows that fall by a
vsync under the anchor hold their baseline without it. The field films are the exception, for
`kor5_raise`'s sake, whose widest cue gap is larger on play's price.

The cutscene films run without an anchor, on the price play uses (`LEGAIA_RC_NO_COST_ANCHOR=1`);
`cutscene-films.py --state-anchor` puts the state's back.
`cutscene-films.py --film-anchor` (`LEGAIA_RC_ANCHOR_FILM`) takes the anchor from the film's own
frames by the same rank: the samples of the film's opening frames before the player is placed,
with the frame in flight at the save left out. It is opt-in, because it helps some cutscene films
and hurts others (camera vsyncs off retail):

| Film | State's ring | Film's frames |
|---|---|---|
| `korb3_p2_2` | `481` | `302` |
| `uru_p2_32` | `592` | `487` |
| `uru_p2_30` | `27` | `607` |
| `uru_p2_34` | `549` | `791` |

`uru_field_run`'s ring was saved on the interpreter and reads `7` hblanks over the recompiler's
films ([the cutscene
films](../subsystems/cutscene/film-pacing-notes.md)). On the
films' own level the model prices their heavy beats `10..13` under, which the ring's level hides.

### Walk-region box

The decoration pass, the ground clamp and the actor cull read the box that the last re-centre
latched (`FUN_800180EC`), which is not always the box of the player's tile. The film copies it
from the state's scratchpad (`0x1F800384..87`, `RetailObs::region_box`) before the anchor.

Example: `kor5_post_43a_checkpoint` was latched in the temple (`[20, 79, 43, 99]`) and its player
was moved outside after. The entry's latch at his tile (`[5, 0, 60, 62]`) drops the whole temple
from the frame's counts, which then price `91` hblanks against the ring's `220`. With the state's
box, the engine counts the six models that retail's walk draws and prices `232`.

### Score position

With `WorldToggles::field_cost_score_notes` on (`LEGAIA_FIELD_COST_SCORE_NOTES=1`), the film plays
the state's score to price its note bursts (`World::note_score_vsync`). It steps the track that
the state's libsnd record holds, vsync by vsync, until the engine's sequencer is where the record
is (the event that its read cursor waits on, with the same `+0x90` left), and from there one
vblank a tick (`score_seat::score_timeline`; `pcm_retail` aligns a score the same way). `engine.cost.csv` writes each tick's count
(`score_notes`), which the frame models read.

The bursts then land on retail's vsyncs. `doman_field_card_boot`'s frames that span a `4`- or
`5`-note vblank measure `10..22` hblanks over their neighbours at `156`, `182`, `208` and `235` on
both sides, and so does `korout_field_door_hop`'s nine-note one at `139`.

The copied position applies to the state's score only. When the world's own score record stops the
slot's occupant (a timed release's expiry, a commit's release of a held score;
`AudioState::bgm_slot_stops`) or starts a score from its top (an install, a replay off the pause
bit), the session's `ScoreShadow` takes over. It counts the notes that the film plays from there,
and none between a stop and the next install, as retail's slot is silent then. Two films show it:

- `koin1b` `P2[5]`'s record installs a new score at vsync `3645`, whose first section keys `8`
  notes at `3746` and costs retail's frame `60` hblanks.
- `korb3` `P2[2]`'s release fades and stops its score at `792`, and retail's slot is silent until
  the commit's install at `1130`.

With `LEGAIA_FIELD_COST_COUNTED_PATHS=1` the shadow is seated on the state's sequence itself and
follows the slot through parks, latches, commits and replays, so neither rule above applies.

`LEGAIA_RC_NO_SCORE_HANDOVER=1` keeps the state's score to the film's end. With the second-lowest
anchor, the term raises or keeps every film on the `rand()` ratchet: `doman_field_card_boot` reads
`139` of `139` (`118` without it), `korout_field_door_hop` `142` of `142` (`83`), and `kor4` stays
at `97`.

### Party HUD countdown

The field party HUD runs in the film as it does in a play host. It starts from the state's own countdown (`_DAT_801F348C`,
`RetailObs::hud_countdown`) and the position pair that it compares the player's against
(`_DAT_801F3488` / `_DAT_801F348A`, `RetailObs::hud_cached`, `FieldPartyHud::seat`), so its panel
goes up on retail's vsync and the frame that builds it is charged for it
(`World::note_field_hud_drawn`).

A panel that the state's own frame builds is set before the anchor, so that the anchor includes it
in the level. Anchored without it, `stone_field_route_walk` counted its readout twice and stepped
`4` past the `0x2D0` rung (`221` clip-cursor rows off).

### Field Move option

A held pad walks at the speed of the Field Move option that the state was saved under
(`0x800846CC`, Walk `0` / Run `1`, which the walk XORs with the run button,
`World::field_run_active`). The film copies it (`RetailObs::field_move_run`); most of the
library's states were saved under Run. On the engine's Walk default a film walks `8` units a vsync
where retail walks `12` (`stone_field_route_walk`, `balden_field_route_walk`,
`tunnelc_field_route_walk`). That looks like a speed defect but is a difference of input.

With the option copied, the distance per vsync matches retail's on step-`2` and step-`3` scenes
alike (`stone`, `kor3`, `koin6`, `balden`, `deroa`, `tunnelc` under Run; `first_town_interactive`,
`bubu2`, `uru2`, `nilboa` under Walk). `--run` / `LEGAIA_RC_WALK_RUN=1` forces Run and `=0` Walk.

### Pacer columns

The retail recorder writes the pacer's side of each vsync: `ring_cur` (the slot that the next
frame stores to), `frame_cost` (the newest frame time) and `step` (`0x1F800393`).
`LEGAIA_RC_WALK_COST=1` writes the engine's beside it: each tick's `World::field_frame_features`,
step and price in `engine.cost.csv`, whose last columns count the models drawn and the objects and
primitives that a raised `+0x42` sends through the clip arm, and the state's own ring in
`engine.ring.txt`. The columns from `emitter_cycles` on name one term each: the player's walk, the
party panel, the dialogue box, and the scroller, cycler, light and other parts by what they did. A
row is what the next price would read, so on the vsync a frame opens it describes that frame ahead
of its tick. The model is fitted on those two files.

<a id="the-clone-log"></a>

### The clone log

`LEGAIA_CLONES=1` makes the recorder write `walk_film_clones.csv`: every live after-image
(op `4C 14`) on every vsync, in list order, with its position, angles, clip cursor, fade
fraction and colour. `LEGAIA_RC_WALK_CLONES=1` writes the engine's `engine.clones.csv` in
the same columns. Yaw is kept as the node has it, so compare it modulo `0x1000`.

<a id="where-a-film-parts"></a>

## Finding the cause of a difference

When the `rng` column of a film parts, some routine drew more or fewer random numbers than
retail's.
[`autorun_field_rand_callers.lua`](../../scripts/pcsx-redux/autorun_field_rand_callers.lua) finds
the routine: it counts the calls of the `rand()` thunk `FUN_80056798` by return address, a vsync
at a time, and writes the fog pool beside them (`fog_pool.csv`, the rows that
`LEGAIA_RC_WALK_FOG=1` writes on the engine side). Run it on the film's state up to the vsync on
which the column parts. The field's callers:

| Return address | Consumer | Draws |
|---|---|---|
| `0x801D61CC`, `0x801D61E8`, `0x801D6200` | the ambient emitter `FUN_801D6058`, scene arm | `72` a pass: twenty-four candidates, three draws each |
| `0x801D6214`, `0x801D622C`, `0x801D6238` | the same arm's bursts | one for a burst's size, two for each of its points |
| `0x801D629C..0x801D6560` | the fog spawner `FUN_801D629C` | five for a record it seats, two for one the overworld depth test drops, none for one it rejects |
| `0x801D371C`, `0x801D4600` | the move-VM extension `FUN_801D362C`: an ambient part's random operand | one an op |
| `0x80038C74`, `0x80039080` | the scripted-motion VM `FUN_80038158`: a wanderer's stream | one a decision |

### Films that part before their end

Read with that probe at the first parted pass, each film that still parts before its end has one
of two causes:

| Cause | Films | Kind |
|---|---|---|
| A wanderer's stream is at another phase than the state's: at the save, flat `21` is in its prologue's turn `38 80 3C` (`+0x54` at `39` of `60`) and its stream defers to it ([below](#a-turn-in-flight-at-the-save)) | `doman_field_card_boot` | engine (the turn) and seed |
| The measured step changes inside the film | `korout_field_door_hop`, `field_walled_collision_pin` | retail's frame time |

With the [frame-step ring](#frame-step) copied, the pass clock is the cause only in the last row.
Every other film whose emitter draws each pass opens its passes on retail's vsyncs up to the pass
on which it parts.

### Rules behind the films that agree

Agreement counts are draws, out of the film's total.

| Rule | Films |
|---|---|
| The ambient parts are walked before the placements, within a pass ([field-ambient-fx](../subsystems/field-ambient-fx.md#the-part-pool-and-the-halted-part-free)). In the other order each wanderer draws the value that retail gives a part | `koin6_field_route_walk` (`13` to `91` of `91`), `balden_field_route_walk` (`58` to `150` of `150`); every placement in both holds retail's heading and seat for the whole film |
| The fog emitter is centred on the camera translation, not on the player ([field-ambient-fx](../subsystems/field-ambient-fx.md#mechanism-4---the-ambient-particle-emitter)) | `taiku2_field_door_hop` (`51` to `150` of `151`), `rikuroa2_field_door_hop` (`46` to `150`), `rikuroa_field_cave_exit_arrival` (`71` to `150`), `map01_tree_revival_cutscene` (`2` to `76` of `76`), `s2_rimelm_town01` (`5` to `17` of `18`) |
| A part spawned by op `0x25` makes its first run inside the op, so its draws fall between its parent's ([field-ambient-fx](../subsystems/field-ambient-fx.md#fan-out-and-loops)) | `uru2_field_door_hop` (`1` to `100` of `101`), `jagaroom_field_door_hop` (`4` to `38` of `38`), `vozz_ozma_hatching_crawl` (to its end) |
| The fog walk uses the smoothed camera offset that the state holds ([below](#fog-walk-inputs)) | `teien_field_run` (`38` to `100` of `101`) |
| A touch an object hands to a placement stands every stream on the touch pass; on the next pass the placement's record raises the engaged bit at its own node, so the streams ahead of it still run (`World::ambient_engage_handed_free`) | field-sound `inn_stay` (`447` to `515` of `516`; the keeper takes the inn counter's touch on vsync `503` and starts its record on `505`) |
| A fog record whose draw is in progress at the save is still allocated ([below](#fog-walk-inputs)) | `son_arrival_from_doman` (`4` to `13` of `17`, up to the scene load; [the rand ratchet](#the-rand-ratchet) counts across it) |

The probe's `spawner_calls.csv` (every spawner entry with its tile, the walk-region box and the
emitter's span) identified the emitter's centre: on `taiku2` the box and span matched on both
sides, and the tiles did not.

The spawn order matters on `uru2` because its splash (record `0x6A2`'s `25 0C`) tests a flag for
its second spawn, and three random picks choose the flag. With the child run after the parent's
whole pass, the picks moved and the second spawn went the other way.

#### Fog walk inputs

**Camera offset.** The fog walk subtracts the smoothed camera offset `_DAT_8007BCAC` from a
record's height before the player-box test that ages the record twice (`FUN_8003F3FC`,
`0x8003F64C..0x8003F710`). The film copies the word (`RetailObs::fog_offset`;
`LEGAIA_RC_NO_OFFSET_SEAT=1` keeps the seed's). The seed's short settle leaves it at the per-scene
initialiser's `0x3C`, still easing down, while `teien_field_run` holds `0`. With `0x3C`, slot
`79`, at height `-112` under the standing player, misses the box, ages at half retail's rate and
stays up a pass longer, so the pool is full when retail's spawner places a point.

**Record being drawn.** The walk clears a record's alive byte `+5` at `0x8003F734`, after its age
and drift are stored, and ORs each half's on-screen result back in (`0x8003F79C`, `0x8003F7DC`). A
record left at zero goes back on the free stack at `0x8003F800`. An allocated record with the byte
at zero is therefore the one that the walk was drawing at the save (`retail_fog_in_flight`), and
the film lists it as up and already walked. `son_arrival_from_doman` holds slot `52` that way, the
live word at `46`, the walked survivors below it. Dropped because of its alive byte, it would
leave the engine's pool one short of retail's cap.

<a id="a-turn-in-flight-at-the-save"></a>

### A turn in progress at the save

A placement's own budgeted turn (`38 <op0> <op1>`, `op1 & 0x7F` non-zero) raises its halt bit. The
walk kernel `FUN_8003774C` turns the actor from the next tick (its case `0x38`, landing when the
budget less `+0x54` is at most the frame step) and clears the bit as it lands. The actor tick runs
the kernel before the ambient stream (`0x8003BD50`, `0x8003BD98`), and a stream whose `+0x8A & 1`
is set waits while the bit is up (`0x800381BC..0x800381C8`).

The port arms the kernel's leg for a placement's own op (`World::arm_npc_rotate_leg`), and a
landed turn clears the bit. Without the turn the bit would stay up, and `doman`'s flat `21` would
never wander.

If the state holds a turn in progress, the film copies how far it has gone
(`RetailObs::held_turns`, `World::seed_npc_turn`), because the seed's own run arms and lands it
long before. `LEGAIA_RC_NO_TURN_SEAT=1` keeps the seed's. Flat `21`'s first draw then lands at
vsync `101` against retail's `103`, a frame early, so the film parts there. If the placement
stayed frozen, the film would agree to `103`, but only because it would never draw.

## Menus and shops in a film

Menu and shop states are filmed as a play host runs them. The differences from a walking film, all
in the harness:

- **Select opens the menu.** Retail's menu accept opens the menu on Select as on Triangle
  (`FUN_801D01B0`, `0x801D0258..0x801D0284`). The hosts leave Select to their settings chord, so
  the film's session takes retail's mask (`RETAIL_MENU_BUTTONS`; `LEGAIA_RC_NO_SELECT_MENU=1`
  keeps the hosts').
- **The menu overlay runs.** A shop or prize-counter state opens its screen on a menu-overlay
  runtime that the film steps: the field is frozen under a suspending screen, the pad is pumped
  for the screen's edges, and a screen that the field VM opens takes its first step on no edge.
  `LEGAIA_RC_NO_OVERLAY=1` ticks the field alone.
- **The screen is settled before the film starts.** A shop state's screen is run past its fade and
  the menu overlay's load hold before the first vsync, as retail's film opens on the settled
  screen. Its sounds go to the film's `cues` column. The pause menu's own sounds come from the
  host and follow [the hosts' rule](#sound-cues).
- **The merchant's talk stays open.** A shop state is saved during the merchant's talk, with its
  record parked on the op `0x49` that opened the shop (`retock`'s Arms Shop keeper, flat `59`,
  cursor `91`). The film restores that talk (`retail_engaged_talk`, `World::seed_engaged_talk`),
  so the record resumes past the op when the shop closes and keeps the scene's wanderers standing,
  as retail's does.

Without the talk, `shop_leave`'s ten wanderers walk off at vsync `122` and the keeper never turns
into his closing line. With it, one row of the keeper's turn is off, because of the film's
game-frame phase.

Camera and position rows off retail: the `conc` menu film opened on Select reads `0` (`556`
without these steps), and the `retock` shop film `0` (`336`) with its seven cues paired.

`LEGAIA_RC_WALK_FADES=1` writes `engine.fades.csv`, a row a tick: whether a menu-overlay screen
holds the field black (`covered`), and each full-screen fade quad as `abr:RRGGBB`. Retail's side of
the same question is the film's screenshots (`LEGAIA_SHOT_EVERY=1` with `LEGAIA_SHOT_FROM` /
`LEGAIA_SHOT_TO`), whose mean level dates each step of a ramp. On `shop_leave` retail's screen is
black through vsync `136` and all but black on `137` and `138`, takes a step every second vsync from
`139` and stands clear on `151`; the engine's rows are uncovered from tick `138` and read `0` on
`150`.

<a id="what-the-menu-sound-set-reads"></a>

### Menu sound set

[`film-sets/menu-sound.txt`](../../scripts/ci/film-sets/menu-sound.txt) films shops, the prize
counter, item and spell use, a picker and the doors that a menu leads to. It is a report and not a
gate. The shop films (buy, sell, equip, back), the prize counter, the quiz, the town's pause menu
and a walked door after a menu visit pair every cue on retail's vsync. The score's read position
stays within one vsync of retail's on every film, so no screen holds the music, skips it or starts
it over; past the two doors' loads it is the load's own offset (`4` and `6` vsyncs). Notes on the
others:

- **Item and spell use.** Retail's column shows a cue `0` beside each use. The apply screens call
  `FUN_80035BD0(0)` on the slot that the picker's `0x36` went to and push `0x25` (or the refusal
  `0x23`) into the next, and descriptor `0` is silent outside a battle ([the closed
  slot](../formats/sfx-table.md#the-ring-is-two-arrays-aged-by-one-function-and-drained-by-another)).
  The port drops the pick instead of rewriting it, so these rows read retail-only (`menu_use` `1`,
  `menu_incense` `4`, `menu_heal` `7`) and nothing sounds different. An item's two applies
  (`FUN_801D8308`, `FUN_801D7FF8`) overwrite on the confirm's call and push `0x25` from the next
  call's sub-state (`0x801D84B8`, `0x801D8120`), one vsync later at the menu's step `1`. The port
  keys it there too (`PauseItemsSession::use_cue_pending`, both hosts), and `menu_use` pairs its
  `0x25` at `0`. A spell's cast and the Incense Yes push theirs on the confirm's call.
- **Picker answer.** It rings on the confirm's vsync. `doman`'s quiz pushes its confirm `0x20` and
  the record's `0x206` on one vsync: the commit stores the pager's `0` / `3` / `6` / `9` as a
  page's press does, so the dialog SM takes the option's jump (`FUN_80038050`, `0x27..0x2A`) and
  runs the branch in the same call (`FUN_80039B7C`, `0x80039BB4..0x80039C8C`). The port's talk and
  prop runners also continue into the branch on the commit's call, and the film pairs all seven
  cues at `0`.
- **Door of Light.** The engine is three vsyncs early from the load on. The old score's ramp, the
  close, the attach and the new score's first key all read `-3` (retail's close on vsync `609`),
  which is the film's offset when mode `2` opens.
- **Door of Wind.** The lift is priced one rung low. Of the forty-four game frames between the
  door's cue and the wind's loop, retail runs nine at four vsyncs and the port runs every one at
  three, so the loop, the close, the attach and the first key read `-9`. The frames are otherwise
  the same; the missing cost is the overworld's during the lift.

## Cutscene films

A cutscene can be filmed from any state of its scene. `--poke V:X:Z` places the player at a world
position on vsync `V` on both sides (`LEGAIA_POKE`, `LEGAIA_RC_WALK_POKE`), so a beat opens
through its own walk-on tile and its own flag gates, with nothing else written. The recorder takes a
fourth field, `V:X:Z:H`, for the heading. `--page N` presses Cross once the pager has been on a state
that waits for the pad for `N` vsyncs; `LEGAIA_PAGE_TO` is the recorder's last vsync for those
presses, for a screen a scripted pad then drives. Do not page on a
fixed grid: a press every eight vsyncs aliases with frames of four, and `korb3` `P2[2]` looked
like a softlock under it.

```bash
scripts/ci/cutscene-films.py                                  # every beat with a cached retail side
scripts/ci/cutscene-films.py --only jiji_p2_7 --ops           # one beat, each op its lag changes on
scripts/ci/cutscene-films.py --record --iso DISC              # record the retail sides the cache lacks
```

The set is [`film-sets/cutscene.txt`](../../scripts/ci/film-sets/cutscene.txt), with the retail
side in `captures/film-retail/cutscene/<film>/`. `--set FILE` scores another list, with its
recordings under `--cache DIR`:
[`cutscene-story.txt`](../../scripts/ci/film-sets/cutscene-story.txt) holds the long story scenes, and
the full gate runs it as `cutscene-story-films` against
[`cutscene-story-baseline.json`](../../scripts/ci/cutscene-story-baseline.json).
A line of a list may end with a pad schedule, which both sides press. `--library` and `--manifest`
name another save-state library and its manifest, for a state that is not catalogued yet. A list
other than the set is held to a baseline of its own, named with `--baseline FILE`; without one it is
a measurement.

A film places the player at `X Z`. `X Z:H` gives a heading too, which also moves the camera's focus
and opens the map window. A film that starts from a state saved in the frame's prologue
(`FUN_8001698C`) owes that frame's passes, so the engine opens it one vsync in
(`RetailObs::frame_owed`).

`--seat step,rand` runs the engine on the recording's own frames, to tell what a mismatch comes
from:

- `step` opens every engine game frame on the vsync retail opened it, dated by the pacer's ring
  cursor, at the recorded length. It also ends a movie, and the load behind it, on retail's vsyncs.
- `rand` writes retail's random seed before each tick.

A mismatch that goes away is a frame-cost or a random-stream error. One that stays is in the script
order, the camera or the actors. `--check` refuses a seated run.

The report has one row per film:

| Column | Counts |
|---|---|
| ops | retail's stops of the record's program counter (`+0x9E`) the engine makes; a stop of one vsync inside a frame is counted for retail only |
| last, widest | the engine's lag in vsyncs on the last op both made, and the largest |
| camera off | vsyncs on which any of the eight camera words differs, by any amount |
| place, turn, clip | rows of the cast, at the same op, more than `32` units or `64` of `4096` off, or on another clip |
| cues | the cue ring's pushes: retail's, paired, the engine's own |

A lag that grows through a record comes from the [frame
cost](../subsystems/engine/derived-frame-cost.md): retail runs the frame at step `3` where the
model prices `2`. A lag that jumps on one op comes from that op.

A beat's first vsyncs include the placing of the player. If the new position has another floor
height the player glides to it, and retail's follow ease takes one step from the old shot before
the record holds the camera.

### The cutscene ratchet

The set is checked against [`cutscene-baseline.json`](../../scripts/ci/cutscene-baseline.json),
and the [full gate](build-and-test-speed.md#the-full-gate) runs it as `cutscene-films`:

```bash
scripts/ci/cutscene-films.py --check --out target/cutscene   # engine side against the cache, then the baseline
scripts/ci/cutscene-films.py --propose /tmp/cs.json          # a candidate baseline
scripts/ci/cutscene-films.py --self-test
```

A film's row holds:

- the stops that the engine makes (`made`, which may not fall),
- the lag on the last op that both made (`last`, whose magnitude may not rise),
- the widest lag and the camera's off vsyncs (which may not rise),
- whether both sides visit the same scenes.

`--check` never records, and it needs every film of the set. It fails on a film with no cached
recording, no engine film or no op made, and on one scored against another recording than the
baseline's (a digest of the retail `walk_film_actors.csv`). A looser value needs a
[`baseline-loosenings.toml`](../../scripts/ci/baseline-loosenings.toml) entry. The run prints the
set's totals: the summed `|last|`, the summed widest and the camera's share of off vsyncs.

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
`cutscene-sound-films` on the recordings the [cutscene ratchet](#the-cutscene-ratchet) already keeps,
which carry the music and cue columns:

```bash
scripts/ci/field-sound-films.py --set scripts/ci/film-sets/cutscene-sound.txt \
    --cache captures/film-retail/cutscene --baseline scripts/ci/cutscene-sound-baseline.json --check
```

It hears what the script ratchet cannot: a beat whose program counter keeps retail's time over the
wrong track.

A film's row has the groups below (`level` only where an emitter sounds on a recording with the
`av` column). Each group holds the edges that retail made, how many the
engine paired (`paired`, which may not fall), the widest offset of a pair in vsyncs, and the edges
that only the engine makes (`widest` and `engine_only`, which may not rise).

| Group | Edges |
|---|---|
| `cues` | the ring's pushes |
| `heard` | `close`, `stop`, `attach`, `key` |
| `word` | `word`, `swap`, `side`, `ack` |
| `emitter` | `amb_on`, `amb_off` |
| `cuekey` | the cue-slot voices keyed, one edge a voice |
| `score` | the vsyncs on which retail's read cursor moves, and the widest lag |
| `level` | the vsyncs on which an emitter voice sounds, and the widest difference in register units |

The films run headless, `--jobs` at once, and read the same from run to run.

`--check` never records, and it needs every film of the set. It fails on:

- a film with no cached recording or no engine film;
- an engine film shorter than the set's length;
- an engine film that never reaches a scene that the retail film reaches (retail's scene sequence
  must be contained in the engine's);
- a film scored against another recording than the baseline's (a digest of the retail
  `walk_film.csv`).

It prints `[skip]` when no recording of the set is on the machine. `--propose` writes a candidate,
each group at the better of baseline and measurement, and `--bless` writes the same into the
committed file. A lower value needs a
[`baseline-loosenings.toml`](../../scripts/ci/baseline-loosenings.toml) entry ([ratchet
integrity](ratchet-integrity.md)).

## Picture films

The other films on this page compare words. A picture film compares what the two sides draw: every
frame retail puts on screen while the player walks, opens a menu or plays a minigame, against the
port's frame of the same pass, at the native 320x240 in PSX mode.
[`motion.txt`](../../scripts/ci/film-sets/motion.txt) names the films and
[`motion-films.py`](../../scripts/ci/motion-films.py) runs them:

```bash
scripts/ci/motion-films.py --iso <scratch disc> --record    # film retail's side of the films with no recording
scripts/ci/motion-films.py --only town_menu --worst 3       # one film, its three worst passes as pictures
scripts/ci/motion-films.py --propose /tmp/motion.json       # score the set, write a candidate baseline
scripts/ci/motion-films.py --check                          # score the set against the baseline
scripts/ci/motion-films.py --selftest
```

`--set FILE` runs another film list, to record and score films that are not in the committed set; it
is refused with `--check`. [`ending.txt`](../../scripts/ci/film-sets/ending.txt) lists the
epilogue and the credits' vignettes for it. A film that names a `card=` is recorded against a copy of that library
card, so a film may write a save.

`--cues` compares sounds instead of pictures: the cues retail pushes into its ring, off recordings made
with `--audio`, beside the ones the window's own screens ask for (`cues.csv`).
[`save-cues.txt`](../../scripts/ci/film-sets/save-cues.txt) is the Save screen's list. It is a report,
not a gate.

Recordings are kept in `captures/film-retail/motion/<name>/`. The engine needs a build with the
`oracles` feature; `LEGAIA_ENGINE_BIN` names another binary. `--record` never overwrites a recording.

### Which pass drew a frame

The RAM on a vsync belongs to the newest pass, and the frame on screen to an older one. The pacer
`FUN_80016B6C` puts the display on the page the last `DrawOTag` drew (`PutDispEnv` at `0x80017230`),
then draws the table this pass built (`DrawOTag` at `0x80017288`).
[`film_frames.lua`](../../scripts/pcsx-redux/lib/probe/film_frames.lua) counts both calls, so every
kept frame carries the number of the pass that drew it.

| File | Row |
|---|---|
| `passes.csv` | a pass: the vsync it was drawn on, and the words it was drawn with |
| `frames.csv` | a new picture: its vsync, its pass, and where it lies in `frames.raw` |
| `frames.raw.gz` | the 15-bit frames |

The two breakpoints need the interpreter, so these films are recorded without `--fast`.

### The engine's side

The headless film seats a session and steps it without drawing. The play window can draw that same
session: under `LEGAIA_DIAG_FILM_WINDOW` it trades its own session for the seated one
([`film_window.rs`](../../crates/parity/src/retail_compare/film_window.rs)) and writes the same three
files, `LEGAIA_DIAG_FILM_WINDOW_OUT` naming the directory. `LEGAIA_DIAG_FILM_WINDOW_FOG` adds the fog
pool of each pass, as `LEGAIA_FILM_FOG=1` does on retail's side.

A walking film runs on retail's recorded passes, frame steps and `rand()` words
(`LEGAIA_SEAT_WALK_OPENS`, `LEGAIA_SEAT_WALK_STEP`, `LEGAIA_SEAT_WALK_RAND`), so a picture is judged
apart from the pacing, which the [frame-cost gates](#the-frame-cost-gates) score. A pass runs at the step
on the row before it opened, because the pacer stores the next frame's step on the row this one's work
ends: read off its own row, every fall in the step cost the film a vsync of motion, and the credits'
photo panel (`end_son`, `end_stati`) shrank a pass behind retail's. Three waits are read
from the same recording: the menu overlay's CD read, a scene load, and the frames of the overworld's
[map display](../subsystems/world-map/map-display.md#frame-rate). The save state also supplies the
blended pose of each ambient part in the keyframe mode (`World::seat_ambient_part_keyframes`), the
parts a script added since the scene opened (`World::stand_up_ambient_parts`), the CLUT walkers'
accumulators, frame indices and palette rows (`ClutWalkAnim::seat`), and the floor ladder's
oscillators, so the mist, the sea and a bobbing jetty start on retail's frame. The options menu's
values, an open text balloon and a yield the script still owes are read from it too. The `rand()` seat ends with the
frame that stores the battle mode, because the battle intro seeds its tiles from the word that frame
leaves. The play counter `0x80084570` is seated once, at the film's start: the list arrows and the
carets blink on its bits.

### Menus, shops and notices

The pause menu's screens, the shops, the prize counter, the inn, a chest and the field's notices are
walking films too. Most open from a state that stands on the screen; two options in `motion.txt` reach
the rest from an ordinary field state, on both sides:

- `poke=V:X:Z:H:BOX` stands the player at a counter, a lift or a tile on vsync `V`. `BOX` is the
  walk-region box retail's RAM holds from then on (four bytes from `0x1F800384`, in hex), which the
  camera's clamp reads; without it the engine clamps to the box of the place it left.
- `ram=ADDR:WIDTH:VALUE,..` writes words into the state before the first pass: a coin total, or the
  story flag a talk tests. The recorder takes them as `LEGAIA_RAM_POKE`, the engine as
  `LEGAIA_SEAT_WALK_RAM`, which are applied to the state's RAM ahead of the seat.

A film can also open on a minigame's last frame and play on in the field, as a settled arena contest does.
`pair=field` scores only its field passes, each side dated from its own first one, because the two loads
between differ by a few vsyncs.

A state on the save grid also needs its memory card: `card=FILE` copies a card image from
`saves/library/cards/` into the film's own save directory, and the engine reads it before the film
opens.

A poked film keeps the camera and the ambient effects of the place it was poked from until the scene
moves them, so its field pixels differ while its windows can be compared. Read the frames around a
window before the film's mean.

### Pairing and score

- **Walking films.** Pass `n` opens on the vsync pass `n - 1` was drawn on, and is paired with the
  engine's pass that opened on that vsync. Behind a scene load, passes are dated from the first frame
  the new scene steps.
- **Minigame films.** The engine runs a minigame on its own clock, so passes pair on the frame of the
  minigame's own words, by the keys [`minigame-film.py`](minigame-film.md#reading-it) uses.

No offset is searched for on either side. A pass that only one side has is counted (`alone`), and is
not scored.

| Column | Meaning |
|---|---|
| `exact` | mean share of pixels with the same 15-bit colour, over the first 224 rows |
| `step` | the same, allowing one shade a channel |
| `worst` | the lowest `step` of any pass, with its vsync |
| `identical` | passes with every pixel equal |
| `words off` | passes whose player, camera or heading word differs, by word (walking films) |

Read `words off` first: a camera word that differs moves the whole picture, and the fault is the
camera's or the seat's. With no word off, `--worst N` writes `retail | engine | difference`
for the lowest passes.

A baseline row may not fall by more than `0.002` on a share, or at all on the paired and identical
passes. The row carries a digest of its recording, so a film cannot be scored against another one.
Without a baseline or a recording the check prints `[skip]`.

## The rand ratchet

This ratchet measures how long a film's `rng` column agrees with retail's, which shows whether the
field makes retail's random draws at retail's times.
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

The ratchet runs only the engine side, several films at once. The child is headless and a film
takes a fraction of a second, so the whole cache runs in seconds. It skips when the cache is
absent. The count is the same from run to run and at any `--jobs`.

### How agreement is counted

Each side's word column is reduced to its changes, one entry a draw burst. Up to three leading
entries are dropped from either side, which absorbs the vsync of its frame on which the state was
saved. The entries are then compared in order up to the first that differs. `agree` is that run's
length and `draws` is the number of entries in the retail film, so a film that agrees to its end
reads `agree == draws`.

The engine film is ticks `0..frames-1` against retail's vsyncs `1..frames`, so a draw on retail's
last vsync has no engine row to meet. A run that reaches the end of the engine's film also counts
the retail entries past its last tick.

Two kinds of retail entry have no engine counterpart and still agree when the next one does:

- **An entry read while a frame's pass was still drawing.** The next entry falls in the same frame
  (the pacer ring cursor `cursor` unchanged), and the entry agrees when that frame's closing entry
  matches the engine's. The engine runs a frame's pass on the tick that opens it and writes the
  word after it. On `garmel_zeto_appears_rising`'s vsync `11`, for example, the emitter has drawn
  and the part walk's one draw lands on vsync `12`; the film agrees to its end (`146` of `146`).

- **Entries inside a scene change.** Retail's departing frame draws its pass and stores game mode
  `2`, and the field init draws the new scene's entry spawns some tens of vsyncs into its reads,
  with nothing else running between (`doman_arrival_from_korb2` at vsync `143`, `87` after the
  departure at `56`). The engine loads the destination on the tick that departs and holds the
  init's vsyncs after it, so both land on one tick and only the init's closing word has a
  counterpart. A run of retail entries read under mode `2` agrees when its last matches the
  engine's entry. `s2_rimelm_town01` (`18` of `18`), `son_arrival_from_doman` (`17` of `17`) and
  `doman_arrival_from_korb2` (`22` of `22`) agree to their ends this way. The last one's first
  pass in `doman` draws on the vsync on which the scene opens
  ([field-ambient-fx](../subsystems/field-ambient-fx.md#mechanism-4---the-ambient-particle-emitter)).

### What `--check` does with each film

- A baselined film fails when its `agree` falls, or when it produces no engine film.
- A cached state that the engine writes no film for (one saved inside a scene change,
  `doman_arrival_from_korb2`) has no baseline row and is listed as `[no film]`.
- A film whose retail side holds another number of entries was re-recorded, and is listed but not
  scored.
- A state captured on a patched disc (`resident_patch` in `scripts/scenarios.toml`) is run and
  reported and never baselined.

`--propose` writes a candidate, each film at the better of baseline and measurement. A lower value
needs a [`baseline-loosenings.toml`](../../scripts/ci/baseline-loosenings.toml) entry ([ratchet
integrity](ratchet-integrity.md)). The [full gate](build-and-test-speed.md#the-full-gate) runs the
check as `walk-film-rand`.

An early part is not always a defect. An engage, a touch or a CD load that the engine answers at
once separates the two runs permanently, and the count stops there; [finding the cause of a
difference](#where-a-film-parts) gives the cause for each film. What the ratchet catches is a
routine moved onto the wrong clock: every film that draws through it falls.

## NPC talks

The [retail comparison](retail-compare.md) scores where each placement stands and faces at the
instant a state was saved. [`npc-talks.py`](../../scripts/ci/npc-talks.py) covers what happens when
the player talks to one: who answers, how the talker turns, what its record does to its heading and
animation while the pages run, and what the placement goes back to afterwards.

```bash
scripts/ci/npc-talks.py --record                       # retail side, only the talks the cache lacks
scripts/ci/npc-talks.py                                # engine side, then the table
scripts/ci/npc-talks.py --only bubu1_field_door_hop:25 # one talk
scripts/ci/npc-talks.py --check                        # against the baseline
scripts/ci/npc-talks.py --propose /tmp/talks.json      # a candidate baseline
```

`scripts/ci/film-sets/npc-talks.txt` lists the talks, one for each touchable placement of the field
states. Both sides stand the player beside the placement, turn him to face it, press Cross once and
page through the talk. The recorder is
[`autorun_field_talk_sweep.lua`](../../scripts/pcsx-redux/autorun_field_talk_sweep.lua); it loads the
state again for every talk, tries each side of the placement in turn, and presses on the vsync after
the game's frame pacer moves, so the press reaches the pad read at the same point of a frame each
time. The recordings are kept in `captures/film-retail/npc-talks/` and `npc-talks-region/`.
time. The recordings are kept in `captures/film-retail/npc-talks/`, `npc-talks-region/` and
`npc-talks-casts/`.

A line `<scene>@<story>` of the list is a [cast](npc-casts.md): the scene entered fresh under another
state's story. Those lines cover placements that stand on no story the library was saved on. `--plan`
keeps the lines the list has, adds the library states that reach further placements, and then the casts.
Some talks of a cast belong to placements a player never meets: `ropeway`, `ropeway2` and `koin3` stand
developer flag switches (one-row pickers under flag `0x1A`), and `opdeene` is only entered in the prologue.

A placement outside the walk region (`0x1F800384..87`) is culled, and the touch probe skips a culled
actor. The recorder opens the region to the whole map, and it does so from the entry of the pad
controller `FUN_801D01B0`: the ground pass keeps the low corner in registers while it draws and
writes it back at its tail (`FUN_801F76F4`), so a write from inside the pass is undone and nobody
answers.

`kor3` hangs once every cell of its map is drawn, so its talks are recorded with
`LEGAIA_TALK_REGION=6`, which opens that many tiles either side of the player. The poke in the
recording names the four bytes, and the engine side opens the same region.

Most listed talks without a recording are placements whose record is parked: the byte behind the
spawn section's `21` jumps back to it (`21 26 FE FF`), and a touch says nothing. A few more have text
but stay silent from all four sides, out of the probe's reach behind a counter or above the floor. The
recorder logs each try in `talks.log` with the actor's flags and place, the player's, the camera focus
and the region.

The recorder moves the player to the touch and the camera's focus with it (`0x80089118` /
`0x80089120`), and the engine side does the same. A focus left behind draws and prices another view
than the recording's.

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
| `press` | The vsync of the press, moved by the distance the two boxes opened apart |

A `+` joins two inputs taken together. A row with a cause stays in the count of differing talks. `rand` is a wandering placement on another
random draw. `step` is a frame the engine paces differently from retail, which is work for the
[frame-cost model](#the-frame-cost-gates). `press` is a press on the vsync a game frame opens, read
one frame apart. A row without a cause is an engine or seating difference that is still open.

`lag` counts the vsyncs a placement runs behind retail on the same path. The recorder leaves a shop
or a coin counter that a record opens on screen, and so does the engine's film, so the rest of such a
talk is not compared.

A placement may also take the same poses in the same order with one frame of pacing somewhere between
them. That is a `lag` too, as long as no pose is more than eight vsyncs from retail's.

`--walks` compares the bystanders over the whole of each talk instead of at its end. It films every
talk on retail's random words and frame steps, and reports each placement that walked or turned and did
not take retail's path pose by pose: every seat, heading and animation, in order, within eight vsyncs.
With those two inputs the same, the walk speed, the turn rate, the route and the pauses are the port's
own. Talks whose frames fall differently around the press leave a few placements a step apart.

The score of a talk ends eight vsyncs before its recording does, and a record that acts on that
vsync can read as a difference. `town0b` 91 is the Genesis Tree's awakening (`P1[55]`): its record
turns the player to heading `0` at `CC F8 51` (`0x176`), on vsync `512` in the engine and `513` in
retail, with the score closing at `512`.

`ropeway_field_route_walk` 66 is the Cursed Book on a second reading (`P1[44]`). Retail's record
stops at `B7 0F 87 02` (`0x20D`): it aims a walk at object `15`, that state holds no actor `15`, and
the dispatcher returns the same PC for a target it cannot find (`0x801DE8B4..0x801DE8DC`), so the talk
never ends. The engine skips the op and finishes the talk.

### Which core a talk is recorded on

The recorder arms a Lua breakpoint, so the talks run on PCSX-Redux's interpreter with the debugger hook, where the cutscene and walk films run on the recompiler ([emulator core](#emulator-core-of-the-state-and-of-the-film)).
The port's frame price is calibrated on the recompiler films, so a talk in a scene near a threshold can step another way than retail with no term of the price wrong:

| Talk | Retail's ring | Retail's code on the interpreter's clock | Port |
|---|---|---|---|
| `rayman_field_door_hop:27` | `529..534`, step `3` | `514..530` (`509..513` on the recompiler's) | `507`, step `2` |
| `geremi_field_door_hop:36` | `493..507`, `534` at its peak | - | `495` |

A talk near a threshold does not repeat on retail either. The same talk recorded twice reads its press, box and step changes on other vsyncs, while a talk away from the threshold repeats exactly (vsyncs of the press, the box and its close):

| Talk | Recording | Again on the interpreter | On the recompiler |
|---|---|---|---|
| `kor4_field_route_walk:14` | `51 / 55 / 169` | `53 / 56 / 171` | `52 / 55 / 168..171` |
| `kor4_field_route_walk:16` | `51 / 55 / 349` | `50 / 54 / 345` | `52 / 55 / 334..338` |
| `geremi_field_door_hop:31` | `52 / 55 / 135` | `51 / 54 / 132` | - |
| `garmel_field_card_boot:42` | `52 / 54 / 114` | the same | the same |
| `koin6_field_route_walk:11` | `50 / 52 / 186` | the same | the same |

A difference of a vsync or two on the first kind is the recording's, not the engine's. The recorder also runs on the recompiler (`run_probe.sh --fast`): with no breakpoint it writes the walk region again each vsync until two game frames have opened on it. Its player file carries the pacer's ring cursor and newest frame time (`ring_cur`, `frame_cost`), as a walk film's does. Grade `capture`.

Two more differences come from the state. `koin1_field_route_walk`'s ring reads about `503` where its frames cost `455..468` once the film runs: retail replaces the ring in sixteen frames and steps `2` from vsync `56`, and the anchored port keeps the old level. Without the anchor `:23`, `:24` and `:25` agree. Over the whole set the anchor still helps more talks than it hurts, so it stays.
`conc3_mist_night_free_displayed` steps `3` for sixteen frames in retail because its first frame after the load measures `513`; the port prices it `500`, and the two frames behind it within `2`.

A recording made before the recorder waited for the pad controller's entry can hold a smaller region than its poke names, since the ground pass wrote the old corner back. `vozz_field_card_boot:11` is one: retail draws the smaller region at step `4` in it, the engine the whole map at `5`. Recorded again, retail takes step `5` as well and the talk agrees. Grade `capture`.

### Walkers with the player in their way

[`npc-blocks.py`](../../scripts/ci/npc-blocks.py) stands the player in front of a placement that
walks, leaves him there while it comes up, and then holds him into it on the pad. Both sides run on
retail's random words and frame steps. It compares the path of every placement that walked or turned,
and the player's own, pose by pose: the wait of a blocked walker, the pause a touch cuts short, and the
way the player slides round a body.

```bash
scripts/ci/npc-blocks.py                       # every entry of film-sets/npc-blocks.txt
scripts/ci/npc-blocks.py --only bubu1_field_door_hop:37
scripts/ci/npc-blocks.py --record --iso DISC   # record what is missing
scripts/ci/npc-blocks.py --check               # against the baseline
```

The set holds up to three placements a state, the ones that walk furthest in the talk recordings. The
recordings are in `captures/film-retail/npc-blocks/`. A film whose first frames have another length
than retail's draws its random words on other frames, and every wanderer in it then takes another
path; that is work for the [frame-cost model](#the-frame-cost-gates).

## The frame-cost gates

The [field frame-cost model](../subsystems/engine/field-frame-cost.md#the-field-frame-cost-model) is
scored on the pacer columns of its own idle films, and
[`field-cost-films.py`](../../scripts/ci/field-cost-films.py) runs every gate:

```bash
scripts/ci/field-cost-films.py record            # film the states the cache lacks
scripts/ci/field-cost-films.py score             # engine side + every gate
scripts/ci/field-cost-films.py score --only 'doman*' -v
```

| Gate | What it scores |
|---|---|
| films | each retail game frame priced off the engine's counts at that vsync, run through the ring from the state's own, against retail's step; the `fit` and `extra` sets apart |
| unanchored step | the engine's own step a vsync, run as play runs it (`LEGAIA_RC_NO_COST_ANCHOR=1`), against retail's |
| states | the price of the engine's first frames on each state against the rung of the state's saved ring, and the rms of price against the ring's median; a ring whose median is the clamp `0x2BC` on a state saved at step `4` holds frames past the `0x2D0` rung, each of which stepped `4`, and scores against `4` |

The films gate pairs a retail push with the engine row of the last vsync of the frame that the
push closes, because a push stores the frame that just ended, and that row includes a mid-frame
revision of the frame's price (a score burst's charge, `World::charge_score_vblank`). The game
tick that fires on the push's vsync opens the next frame. Paired with that tick,
`doman_field_card_boot`'s five-note burst at vsync `235` would be scored on the following frame's
price.

### Films and states

The films are listed in [`film-sets/field-cost.txt`](../../scripts/ci/film-sets/field-cost.txt)
and the states in
[`film-sets/field-cost-states.txt`](../../scripts/ci/film-sets/field-cost-states.txt). A film is
`--pad 900-901:L2` for `300` vsyncs on the PCSX-Redux recompiler, or on the interpreter when the
recompiler hangs (`rim_elm_queen_bee_battle`). The `extra` set is scored over its first `150`. The
price scored is the engine's own (`engine.cost.csv`'s `cost`), cycler uploads included. Re-filmed,
the retail side reads the same step on every game frame and the same cost on all but a few, which
are a hblank or two apart.

Some states are left out:

- States captured on a patched disc are neither filmed nor scored on their rings. The scorer
  refuses a `resident_patch` state, whose resident `SCUS` differs from the disc's.
  `rikuroa_pre_caruban`, `rikuroa_post_caruban`, `rikuroa_post_genesis_tree`, `dolk2_market_noa`
  and `cort_evolved_approach_cutscene` carry the shiny-Seru or rename patches;
  `baka_fighter_entry_pretransition`, both `casino_ticket_counter` states and
  `karisto_sol_pre_encounter` carry the new-game seed code.
- A state saved inside a load (`doman_pre_entry_card_boot` and two more) parks the pacer for the
  whole film and scores no frame.

### Cache directories

The retail films are in `captures/film-retail/field-cost/<state>/` (`walk_film.csv`,
`walk_film_actors.csv`, `manifest.txt`), beside the cast-sequence films of the same cache, and the
rand ratchet's are in `captures/walk-film-retail/`. Never delete either directory in a disk
cleanup: the gates have no other retail side, and filming it again costs a full `record` run. The
engine side is run again on every `score` under `target/field-cost-films/`, which is disposable.

See also [`retail-compare.md`](retail-compare.md), [`cast-sequence-oracle.md`](cast-sequence-oracle.md).

<a id="what-it-has-settled"></a>

## Findings

These rules of retail were measured with the film, and the engine follows them. The sections below
have the films and numbers behind each one. "Rows off" counts the vsyncs of a film on which the
two sides differ.

| Rule | Film |
|---|---|
| The follow camera and a cutscene glide move once per game frame, and not on every vsync | `bylon_mist_gala_goes_ahead`, `vozz_genesis_tree_gala_at_tree` |
| A player carried by a script counts as standing still for the camera | `tower_field_walk` |
| A wall slide turns the player on the pass that moves him | `kor3_field_route_walk` |
| A placement stands on its header tile from the start of the scene | `koin1_field_route_walk` |
| A talk turns the talker to the player, stops the other wanderers, and restores the heading at its end | `town01_field_card_boot`, `retock_innkeeper_talk_open` |
| A script that waits for the player's walk continues on the pass after the walk ends | `tower_field_walk` |
| Placements do not move during the battle intro | `rim_elm_queen_bee_battle` |

### Camera and glides

- The follow ease runs once a game pass ([`encounter.md`](../formats/encounter.md#from-the-block-to-the-live-camera-compose-ease-snap)).
- A player carried by a script counts as standing still for the camera, whose focus then trails
  him by a pass (same page).
- A carried player's height glides. The walker legs leave `+0x16` to the
  [settle](../subsystems/field-locomotion.md#vertical-settle--ledge-hop---fun_801d1ba0--fun_801d1878),
  so `tower_field_walk`'s scripted stair walk reads `-32, -8, 0` a pass on both sides, where a
  step snap would land it in one. Over its 61 passes the camera rows off are pitch `1`, eye Y `4`,
  eye Z `1` (`33`, `35`, `34` with a snap). The leg itself advances on the game-frame grid (`8` a
  pass, not `4` a vsync), in a prop run as in a timeline, so the follow focus trails it a whole
  pass: focus Z reads `7` rows off, eye Y `1` (`54` and `35` a vsync at a time).
- While the player is locked, the camera reads his let-through flag (`0x1F800394 & 0x10000`) as
  the player's tick saw it. `FUN_801D1344` tests it at `0x801D1704` and pins the focus onto the
  carried player before the objects' records run, so a record's `2F 10` on the pass after the last
  leg lands (vsync `215` in `tower_field_walk`, recorded on retail) still leaves the focus on the
  landing. Read after the record's slice, the flag would stop the focus a pass short for the rest
  of the film: `101` camera rows off, against `2`. Those two come from the snap after the warp,
  where the record snaps on the player before the kernel steps him that pass.
- After `kor3`'s stair warp the camera is on the destination block. With the state's queued first
  pass replayed (`--pad "0-3:LEFT,3-120:UP" --run`) the engine walks retail's path into the kind-0
  tile, lands a vsync apart, and has retail's shot from the landing on ([the timed
  warp](../subsystems/field-locomotion/timed-warp.md)). The player turns on the landing too: the
  room selector's `4C 2x` runs under the landed sentinel and turns him by the octants it moves, to
  retail's `2048`.
- `concnow_field_door_hop`'s `_DAT_8007BCAC` climbs on both sides, because the door-hop record's
  `4C 49 0A 00 F0 00` is a 240-step ramp
  ([menuctrl](../subsystems/script-vm-menuctrl.md#sub-9s-tristate)). The two climb at different
  rates (about `1.0` and `0.7` a vsync) to different ends (`266`, `234`). The end is the footing
  that the op read, on another phase of the floor bob, and a ramp's rate is its span over the same
  240 steps.
- `kor_field_route_walk`'s displayed frame is the pose of two passes back, filmed over the passes
  before the save by `autorun_walk_route.lua` with `LEGAIA_FILM_SCENE`
  ([retail-compare](retail-compare/divergence-arrival.md#the-walk-film-before-the-save)).

#### Rate and start of a cutscene glide

A cutscene glide steps once a game frame. The mover `FUN_801DC0BC` adds `DAT_1F800393` to its
progress once a frame, and every pose holds until the next frame. The engine credits the step on
the frame's opening vsync (`FrameClock::count_credited_frame`), while the follow ease keeps
counting vsyncs toward its passes.

Whether the first step falls on the frame that arms the glide depends on where the arm runs. The
mover is linked at the tail of list `0`, and the walk over the list reads each node's next pointer
before the node's tick ([retail-compare](retail-compare.md#mid-script-states)):

| Armed by | First step | Films (arming vsync / first camera move) |
|---|---|---|
| the system script | the arming frame | - |
| a record context that is the last node of list `0`, or a placement's record (list `2`) | the next frame | `bylon_mist_gala_goes_ahead` record `45` (`62` / `64`), `vozz_genesis_tree_gala_at_tree` (`434` / `436`), `nilboa_delilas_family_pose` (`176` / `178`) |
| a record with another node behind it in list `0` | the arming frame | `taiku2_field_door_hop` `P2[0]`, its own `34 01` fade actor behind it (`112` / `112`) |

A node behind the record counts only if it was linked on an earlier frame, since the walk read the
record's next pointer before the record ran. `uru` `P2[35]` raises four emitters and a colour
tween and glides in one slice, and its camera first moves a frame after the arm (`uru_p2_34`,
`1918` / `1922`). Two kinds of node do count:

- A floor-ladder oscillator (`4C 90`, `FUN_801DDE34`), for as long as it lives. The pool links it
  at the tail of list `0`, and it never retires by itself. `uru` `P2[31]` swings two rungs at
  `+0x4DB`, arms its `45 0B .. 90 01` glide two hundred frames later and moves the camera on the
  arming vsync `2270`. `retail-exec actor-ticks` on the film's state at `2268` shows both
  `FUN_801DA930` nodes behind the walk-on record's driver and the fresh mover after them
  (`FieldTerrain::floor_tier_bob_behind_records`).
- A scripted arc's helper and watcher, while they fly and for two frames after they land
  ([script-vm](../subsystems/script-vm/opcodes-actor-ctrl.md#0x43-sub-01ab---scripted-arc-jump)).

The rule applies to glides only. A snap staged ahead of a glide in the same slice leaves the glide
its own place in the walk, so the glide's mover first steps on the next frame: `uru` `P2[34]`'s
`45 07 .. 00 00` then `45 07 .. 30 02` at `+0x1A1` hold pitch `140` on the arming vsync `332` and
`141` from `334`.

The field camera follows the rule (`World::glide_armed_after_walk`). If the glide advanced once a
vsync, `son_field_door_hop`'s camera would be between two of retail's poses on the vsyncs between,
and the glide armed inside the film would trail retail's by `step - 1` frames for its whole
flight. Camera rows off retail:

| Film | Rows off |
|---|---|
| `bylon_mist_gala_goes_ahead`, `son_field_door_hop`, `taiku2_field_door_hop`, `vozz_genesis_tree_songi` | `0` |
| `concnow_field_door_hop` | `3` (its `rng` column agrees to the end, `100` of `100`) |
| `chapter2_garmel_pre_zeto` | `189` |
| `vozz_genesis_tree_gala_at_tree` | `364`, most of them a frame-step change at `524` |
| `garmel_zeto_defeat_pre_line` | `614` |

### Player movement and headings

- The d-pad remap reads the [authored octant](../subsystems/field-locomotion/per-frame-flow.md#gp0x2d8-is-authored-not-computed).
- A wall slide turns the player on the pass that steps him. The controller's heading stores
  (`0x801D04C4..0x801D0548`) run once a game frame, and the port does the same under the retail
  walk. A 110-vsync film of `kor3_field_route_walk` under a held Left (`--pad 0-100:LEFT`) has
  retail's position, heading, yaw, eye and focus on every vsync, through the three turns of the
  skid along the stair rail. Written on every vsync, each turn would show two vsyncs early.
- A held walk's clip runs at retail's rate: `kor_field_route_walk` steps `16` a pass through the same ten frames on both sides.

### Placements and wanderers

**Headings.** Over the cached films every placement holds retail's heading word. Read vsync
against vsync with no tolerance, the films of the rand ratchet (`walk-film-rand.py --keep`, each
film's `engine.actors.csv` against the cache's `walk_film_actors.csv`) part on three placements.
Each is a turn whose steps fall one vsync ahead of retail's for its length, because of the length
of a frame: `doman_field_card_boot`'s flat `21` (a `128`-a-frame ramp from vsync `235`, behind a
frame on which retail spends three vsyncs and the port two) and `son_arrival_from_doman`'s flats
`15` and `16` (one step at `223`).

**Turns in place.** Placements that turn without moving under an idle pad do so on both sides, at
retail's rate. An engine-side sweep of every field state (`LEGAIA_RC_WALK_PAD` with an empty pad,
600 ticks) finds no others; the rest that turn often are wanderers.

| Film | Flats | Result |
|---|---|---|
| `kor3` films | 15, 20 and the rest | retail's headings for a whole film, no spin |
| `rugi_field_card_boot` | `40..=43` (`64` a pass) | retail's heading on every vsync of 300 |
| `cave01_attached_light` | `4..=8` | retail's heading on every vsync of 300 |
| `vell_fog_field` | `12` (`42` or `43` a pass) | one vsync ahead, from the pass parity of the seed |

**Ambient streams.** Their turns run at retail's rate and differ only in phase.
`rikuroa_field_card_walk`'s flat `16` and `balden_field_route_walk`'s flat `26` repeat retail's
ramps a fixed number of vsyncs early, which is the wait that their streams were inside at the
capture.

**Idle clips.** On retail every placement that a prologue seats with `4C 51` or pokes with `22`
starts its clip on the same pass
([motion-vm](../subsystems/motion-vm.md#the-draws-are-the-worlds-stream)).
`town01_field_card_boot`, `vozz_field_card_boot` and `garmel_field_card_boot` show each such
clip's placements on one cursor, as the engine's are.

**Start tile.** A placement with a motion stream and no talk or menu record stands on its header
tile from the scene's start, as the spawner `FUN_8003A1E4` seats every partition-1 placement
(`0x8003A328..0x8003A354`). Started at the origin, `koin1`'s floating flat `57` would walk from
`(0, 0)` and stand at `(4, 0)` where retail's floats along `(9408..9632, 8512)`, with its wander
drawing on the wrong box. `koin1_field_route_walk`'s `rng` agrees to its end (`35` of `35`) and
both `koin1` films read `off retail 0`.

#### Idle films

An idle film presses nothing inside its 300 vsyncs (`--pad 900-901:L2`). These films read
`off retail 0`: `retock`, `taiku`, `nilboa`, `jou`, `deene`, `dohaty`, `noaru`, `chitei2`,
`korb2`, `jouind`, `garmel`, `vozz` and `retona`.

`conc_field_card_boot`, `conc2_field_route_walk` and `town01_field_card_boot` also read `0` once
[the game frame's phase](#the-game-frames-phase) is copied. On the seed's own phase, every
placement that parted in the `conc` films and `dolk2_market_noa` turned or stepped at retail's
rate one vsync early, and in `koin1_field_route_walk` one vsync late.

What remains is `dolk2` flat `70` (below) and wanderers: `doman` flats `21` / `23`, `koin1` flats
`17` / `55` / `60`, and seven in `town01_field_card_boot`, each first off after `40` vsyncs or
more.

#### `geremi`: a placement that follows a wanderer

The scene's system script (`P1[0]`) loops back to `CC 35 85 00 00 37` every pass. This is a
zero-budget face-at whose terminal snap (`0x80037EF8..0x80037F04`) turns placement `53` onto the
bearing of placement `55`, a wanderer. In `geremi_field_door_hop` retail's heading is that bearing
one pass late on every vsync of the film, and the engine's tracks its own `55` the same way. The
`facing` channel's `.99` there comes from `55`'s `rand()` history.

#### `dolk2`: a placement moved by an earlier cutscene

`dolk2_market_noa`'s flat `70` stands `64` units off retail's position on every row, because the
film starts from the scene's spawn and does not replay what an earlier cutscene did. The placement
(`P1[41]`) has its header on tile `(73, 119)`. The spawner `FUN_8003A1E4` seats it at
`tile * 128 + 0x40` (`0x8003A328..0x8003A354`) and stores the seat tile `(z - 0x40) >> 7` into
`+0x8D` (`0x8003A514..0x8003A534`), which gives `(9408, 15296)`, tile `119`, the engine's seat.

The state's node holds `(9408, 15232)` with `+0x8D = 120`, a tile that the spawner cannot write
from that header. The scene's `P2[7]` runs the context (`CC 46 51 49 78 ..`, an NPC run to
`(73, 120)`) and moves it with its move programs, so the position is what that beat left. The
state is also a resident-patch capture, outside the retail set.

#### `son`: the last turn of a beat

A beat's last turn holds when the engine plays the beat. `son` `P2[5]` turns Luctes (flat `10`)
onto `0x600` at `(2432, 7936)`, and the engine film from the mid-beat checkpoint ends on the same
heading and position. A checkpoint after the beat is seeded through the card load, whose entry
places him on his record's `0xE00`, so its facing miss comes from the seed. The comparison sets
the beat's turn ([retail-compare](retail-compare.md#the-seeding-model)).

### Talks

- **Turning.** A talk turns the addressed placement to the player and restores its heading at the
  end, on both sides. `town01_field_card_boot` (`4-8:UP`, then Cross every `50` vsyncs) snaps flat
  `47` onto the player's bearing as the box opens and writes its `+0x5A` back as the last page
  closes, on both talks of the film. The engine's edges land four vsyncs before retail's, which is
  the film's input latency on every press (the opening tap turns the player four vsyncs apart
  too).
- **Reopening.** The pad controller waits out the [touch
  hold](../subsystems/field-locomotion/timed-warp.md#the-touch-hold) that a talk's last page
  leaves, so a mashed talk reopens on retail's pass. The field sound film `npc16_talk` (Cross
  every `8` vsyncs for `800`) opens and closes the talk on flat `52` at retail's vsyncs `143`,
  `247`, `279` and `383`. Without the hold the engine would reopen at `127`, on the talker's first
  turn back, and the film's `rand()` column would part there and not at `423`.
- **Touch mailbox.** A post in the mailbox stays valid across the save, and the film copies it
  onto the named placement's stream (`World::seed_ambient_touch_mailbox`;
  `LEGAIA_RC_NO_MAILBOX_SEAT=1` keeps the seed's empty slot). `town01_npc16_dialogue_first_page`
  holds `DAT_80073F1C = 0x34` from its first vsync, a post for flat `52` made before the capture.
  Retail's flat `52` consumes it at vsync `421` as its wander retires into `05 78`: the wait's
  touch-wake head ([motion-vm](../subsystems/motion-vm.md#the-touch-post---fun_8003d038)) cuts it
  short and the next leg starts at `423`. With the post copied, the `npc16_talk` film's `rand()`
  column agrees on all `799` rows with every placement on retail's seat and heading.
  `autorun_field_rand_callers.lua` under the film's pad (`LEGAIA_PAD_SCRIPT`, `LEGAIA_CTX_LOG=1`)
  shows this, and that retail ticks flat `73` ahead of `52`, as the engine does.
- **Restored heading.** A wanderer's turn after a talk starts from the restored heading. A state
  saved inside a talk holds the talker's touch save in `+0x5A` (the one placement whose record
  runs, `+0x10 & 0x100`), and the film copies it (`retail_talk_facing_save`,
  `World::seed_talk_facing_save`) so that the talk's end restores it. Talk films with Cross every
  `40` vsyncs over `town01_npc16_dialogue_first_page`, `koin3_gold_card_guard_talk`,
  `casino_ticket_counter_dialog`, `retock_innkeeper_talk_open` and `town01_tetsu_topic_prompt`
  then hold every talker on retail's heading through the talk and after it.
- **Resuming.** The wanderers resume after the last page on retail's pass, because the streams
  tick behind the talk's teardown
  ([motion-vm](../subsystems/motion-vm.md#the-draws-are-the-worlds-stream)).
  `town01_npc16_dialogue_first_page` (Cross every `40` vsyncs from `20`) reads `off retail 0`,
  every placement on retail's seat, heading, clip and cursor for its `360` vsyncs, and
  `koin3_gold_card_guard_talk` and `koin1_field_route_walk` read the same.
- **Other wanderers.** A talk stops every wanderer that defers to it, and not only the talker, so
  under an open box the others neither walk nor draw; the player counts as engaged for the whole
  run ([motion-vm](../subsystems/motion-vm.md#the-0x8a-byte-is-a-suppression-mask-not-an-enable)).
  `retock_innkeeper_talk_open`'s `rng` agrees `150` of `150` and `retock_inn_stay_prompt`'s `150`
  of `151`. Over the idle set the placement rows off retail's heading read `7449` (`13452` if only
  the talker is held), and off its seat `8607` (`15950`).

### Scripts that move the player

- **Wait after a leg.** A record's wait restarts when a player leg that it armed lands, because
  the landing clears the record's `+0x54`
  ([script-vm](../subsystems/script-vm/opcodes-yield-state.md#0x37--0x41--0x47-yield-family-motion-ops)).
  `tower_field_walk`'s lift glides the player, fades and waits `4A 3C`, and retail moves the
  player `60` vsyncs after the glide lands, not after the fade begins. The engine makes the move
  on retail's vsync: player position off `16` vsyncs, camera `101`, `rng` `52` of `150`.
- **Record waiting on a leg.** It moves on the pass after the leg lands. In the object's tick the
  runner steps the record ahead of the walk kernel (`FUN_8003BC08`: runner at `0x8003BD34`, kernel
  at `0x8003BD50`), so on the landing pass the record still finds the leg in flight.
  `tower_field_walk`'s lift record walks the player, lands and walks him on. The engine resumes it
  on the next pass, and the player is at retail's position on every vsync of the film; resumed on
  the landing pass, each later leg would start a pass early.
- **Arrival through a door.** In the retail-faithful mode it opens on retail's vsync and pass. The
  field init holds the mode-`2` vsyncs that it reads
  ([cutscene](../subsystems/cutscene/credits-hold.md)), the first tick after it opens a game
  frame, and a walk-on record spawned from that frame takes its first slice in it.

Three films of arrivals:

| Film | What agrees |
|---|---|
| `juui1_vortex_exit_flash` | flats `9..=11` are on retail's seats under the closing flash: their compass walks run on past the record's `3F`, on which the port ends the record ([script-vm](../subsystems/script-vm/opcodes-yield-state.md#0x37--0x41--0x47-yield-family-motion-ops)) |
| `rugi_flyin3` (`juui1_vortex_exit_flash` into `rugi`) | it resumes at retail's `337` with the turners (flats `40..=43`) on retail's heading to vsync `782`. The seek-ahead in its arrival record `P2[72]` holds for the drive's seek, so the party is placed at retail's `348` |
| `son_arrival_from_doman` | it takes the arrival record's seat on the first mode-`3` vsync, and the position rows agree from the arrival on. Retail's first two frames there run `4` vsyncs, the first past the `0x2D0` rung on the arrival record's camera re-centre, which the model prices ([engine](../subsystems/engine/field-frame-cost.md#one-off-work-a-frames-tick-runs)) |

### Random draws

The `rng` column, read as draws per vsync (step the LCG from one row's word to the next), shows a
routine that runs on the wrong clock: every retail draw is on a pass vsync, so an engine draw
between passes is a defect. Two routines that have to follow the pass clock are easy to get wrong:

- The ambient move-VM parts, which must not tick on a counter of their own
  ([field-ambient-fx](../subsystems/field-ambient-fx.md#the-part-pool-and-the-halted-part-free)).
- The fog pool. Walked every vsync with `dt = 1`, it frees an aged-out record a vsync early, so
  the next pass's spawner draws a burst that retail does not
  ([renderer](../subsystems/renderer/vram-passes.md#field-fog-sheets-fun_8003f348)).

With both on the pass clock, an idle film of `deroa_field_door_hop` agrees draw for draw over its
whole 300 vsyncs.

### Battle intro

Field placements stand still during the battle intro. Its init rebuilds the actor lists and stores
game mode `9` (`FUN_801CE8CC`), so no placement's driver `FUN_8003BC08` runs until the fight.
Until the mode-`8` store the field frame runs whole. A random fight and a scripted fight's op `3E`
both store it on the frame after, and `vozz_genesis_tree_songi`'s ambient emitter draws a whole
pass there (`84` words, vsync `1852..1854`).

`rim_elm_queen_bee_battle` (an interpreter film) holds the seed `0xE49D91B4` from the intro's
seeding (vsync `92`) to the battle's first draw (`234`). The engine's wanderers stand still
through that window too, so the fight opens on retail's seed; if they moved they would draw twenty
times.

The intros differ in length. The engine's starts at the trigger, where retail spends six vsyncs in
mode `8` loading the intro overlay. With the load pauses kept, the engine's fight is on [the battle load](../subsystems/battle-stage-camera/intro.md#the-battle-load) as retail's is, from mode
`21` (vsync `235`) to its first steady pass at `363`.

#### Random draws through the battle load

A `--rand-callers` recording of `rim_elm_queen_bee_battle` lists retail's draws through the load:

| Draws | Return address | Vsync |
|---|---|---|
| species order | `0x80055CE4` | `233` |
| four discards by the frame driver | `0x80046D34` | `263..267` |
| idle phases, one and four | `0x8005154C`, `0x800518D8` | `277` and `318` |
| formation roll | `0x80051EF0`, `0x80051F14`, `0x80051F6C` | `361` |
| the round's five initiative rolls | `0x801DA7F8` | `545`, behind that pass's discard and ahead of the pick's tie draw (`0x801DAD14`) |

Without the opening order described next, the engine deals the same nine setup words in one tick
and reaches retail's seed at its first steady pass (`0xD3638576` on both), but only because two
differences cancel there: it has already drawn the initiative rolls, and it has not run the four
discards. The initiative keys are then rolled from other words. The engine also runs `96` intro
passes to that round start, where retail runs `91` after its four. Grade `capture`.

`WorldToggles::battle_opening_rand_order` puts the draws in retail's order, and the engine then
draws this state's stream site for site through the first round's picks. Three rules make up the
order. Grade `disassembly`.

- The loader's words come after the sweep's discards. The frame driver draws at the head of every
  pass (`0x80046D2C`) and seats the fight on its first pass at entry counter `0x84` or more
  (`jal 0x800513f0` at `0x80046F74`), so the discards of the passes that open at `0x80`, `0x82`,
  `0x83` and `0x84` come first.
- The seeder runs at the round start. The plain arm stores `0x14` and seeds a pass later
  (`0x801D0ED8`).
- A back attack seeds on the pass on which its timer expires. State `0x0B`'s `ctx[+0x290] == 1`
  arm runs the sweep and the seeder there (`0x801D0E78..0x801D0E8C`). This is the pass that the
  engine ran over.

How many discards come before the loader depends on the first pass's step, which the intro's
completion frame leaves. The engine prices that frame (the battle track's attach and the intro
style's work) and opens on retail's step on all three filmed entries ([open
thread](../subsystems/battle-stage-camera/camera-opening.md#the-openings-rand-order)):

| Entry | Step | Discards |
|---|---|---|
| `vozz_genesis_tree_songi` | `4` | two |
| a `noaru` random fight | `1` | five |
| the Queen Bee | `2` | four |

The sweep and name-hold passes, which retail runs at `3` for thirty passes after the load on a
party of three, are priced and match retail's `63` from the loader to the round start. Grade
`disassembly` + `capture`.
