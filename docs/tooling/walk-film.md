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

Output goes under `captures/`: it reads retail RAM and stays out of the repository.

Both sides write headings in retail's space: retail's `+0x26` raw, and the engine's player and placements half a turn (`2048`) round from the engine's own `0` = `+Z` word. Compare headings modulo `4096`, because retail keeps an unwrapped word (`5958`, `-1024`).

The retail side records on PCSX-Redux's recompiler (`--fast`). On some states the recompiler hangs: `rim_elm_queen_bee_battle` leaves the CPU in a BIOS handler on its first vsync, and the game appears frozen for 700 vsyncs. A film whose frame-pacer ring cursor (`0x8007B758`) never moves over its last 60 vsyncs is re-recorded on the interpreter, which runs the state on into its fight; `--interp` forces the interpreter.

The engine side is seeded as in the [retail comparison
corpus](retail-compare/seeding.md), with the camera on the state's pose and the options that
both play hosts turn on: the compass bias, the edge wall probes,
terrain follow, solid and living NPCs. `--run` sets the Field Move option to Run;
read it off the retail side's step (a run step is `24` at frame step `2`, a walk
step `16`), since the seed has no host to mirror it.

## Reading it

A retail pass is a row where the player or camera changed. The engine walks one
vsync at a time and eases on the pass grid, so each retail pass pairs with the last
engine row at the same position, and the summary counts the camera fields that differ.
Look at the pairing count first: if it is low, the two walked different paths.

### Columns

Both sides also write the player's clip: retail's bound record `+0x5E`, cursor
`+0x68` and rate `+0x6A`, the engine's bound clip, cursor and
`locomotion.player_clip_rate`. These columns show how the pose moves. Both cursors step once a pass by the step times the frame step, and
draw after the step, so a row where the two frame grids agree reads the same
cursor on both sides.

The retail actor rows end on the draw walk's inputs for each placement: the view depth `+0x34` the walk `FUN_8001ADA4` wrote on the last frame (the `MVMVA` of the origin at `0x8001AE20`), the near-reject exemption `+0x52`, the draw kind `+0x56` and the cull radius `+0x58`, so the film shows a model that the walk drops by its near reject (depth under `0xA1` on the kind-`1` arm). `LEGAIA_SHOT_EVERY=<n>` (with `LEGAIA_SHOT_FROM` / `LEGAIA_SHOT_TO`) keeps a screenshot every `n` vsyncs (`shot_<vsync>.raw`, [`raw2png.py`](../../scripts/pcsx-redux/raw2png.py)), and `LEGAIA_SAVE_AT` states taken through a beat seat a scratch manifest's rows for the image channel.

Each side writes its talk state too: retail's dialogue byte `*(0x801C6EA4) + 0x62` (`talk`), each placement's talk save `+0x5A` and record cursor `+0x9E`, and the engine's `World::dialogue_owns_input`. A placement's clip is on both sides as well: retail's `+0x5C` / `+0x68` / `+0x6A` in `walk_film_actors.csv`, the engine's bound cursor (`FieldNpcState::clip_cursors`) in `engine.actors.csv`.

### Pad input

A span names any pad button on both sides (`UP`, `CROSS`, `L1`, `TRIANGLE`, `START`, ...); spans that overlap hold their buttons together, so `10-90:UP,10-90:RIGHT` is a diagonal.

`LEGAIA_RC_WALK_PAD=<file>` (`tick,0xMASK` rows, one per change of the held word, a `LEGAIA_DIAG_TICK_DIGEST` run's engine pad) drives the engine side in place of the spans, the same rows `autorun_field_walk_film.lua` takes as `LEGAIA_PAD_FILE`; a press that retail has to see is widened to two vsyncs on the retail side only. The engine also writes `engine.draws.csv` (`tick,flat,draws`, each ambient channel's `rand()` draws), against a retail breakpoint on `0x80056798`. The film runs the fog pool's render step as a play host does (`NativeSession::fog_render_tick`), since the live count it writes gates the next tick's fog spawns and their draws, and it starts from the state's fog records (`retail_fog_live`, the records with no step back to the displayed frame).

A retail pass reads the pad the probe set one vsync earlier, and a pass is on a game frame, so a pad file made from an engine digest replays on retail two vsyncs early (each row's `tick - 2`, one-vsync presses widened); `retail - 1` of a draw then pairs with the engine tick.

### Sound cues

Both sides log the cue ring. Retail's `cues` column is the ring's four ids (`0x8007B6D8`, `-1` empty), and an id that newly fills a slot is a push (the ager empties a played slot the frame after, so a re-push shows as a new fill). The engine's is the ids its producers handed out that tick, read off a tap on `World::take_sfx_ring_ops` (`World::open_sfx_ring_tap`), since the session drains the ring for its director inside the tick. The report pairs each retail push with the engine's nearest push of the same id and prints the offset in vsyncs.

The hosts key the pause menu's blips on their own (`AudioDirector::queue_ui_cue`), so they are not on the engine's ring.
They key them off the edge the menu reads (`BootSession::pause_menu_edge` after the slide gate): in the retail-faithful mode a confirm sounds two vsyncs after the press and a cursor step three, and nothing sounds before the wipe spawns the menu.
The session's own menu step keys the blip by the same rule (`field_menu_dispatch::pause_frame_blip`, read back with `BootSession::take_pause_menu_blip`), and the film puts it in the column with a confirm for an open that is not the field VM's, where retail's ring carries them (`LEGAIA_RC_NO_MENU_CUES=1` leaves them out).
The menu films from `town01_field_card_boot` and `conc_field_card_boot` pair every retail push on its vsync, the open's `0x20` included, and a Down under the open wipe sounds on neither side.

## State copied from the save

The engine side starts from a memory-card load, which does not contain everything that
happened since the player entered the scene. The film copies the following values from the
state's RAM. They are harness seats: only the harness sets them. Most can be turned off with an
environment variable, to see their effect.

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

With the retail pad pipeline, the film restores the pad that the state's last frame latched (`RetailObs::pad_buffer`, libpad's buffer at `0x800840F8` inverted, `World::seat_retail_frame_pad`), because the frame after the save reads it before the film's own pad. `kor3_field_route_walk` steps once more under the route walk's Left before turning under the film's Up, and so follows retail onto its warp pad; `tower_field_walk`'s `rng` agrees to its end (`52` to `150` of `150`).

This applies only to a state saved inside the frame pacer's wait (`RetailObs::vsync_phase` past `0`), whose next pass opens on the film's first vsyncs, on the buffer as saved. A state saved on the vblank its frame opened on has built that frame's pad already and reads the film's next; `kor_field_route_walk` and `kor4_field_route_walk` (phase `0`) stand still on retail. With the pad restored they would step once and every camera row would differ (`298` of `299` each, `0` without it).

### Encounter steps

Both sides write the region roll's step counter as `enc` (retail's `_DAT_8007B5FC`, the engine's `World::encounter_step_counter`), and the engine side takes it from the state's RAM, because a card load does not carry the steps left before a fight. A film from `karisto_sol_pre_encounter` (counter `14`) rolls its fight on retail's first tile crossing, and a `map02_field_door_hop` walk drains `42` a crossing on both sides.

### Script waits

For a state saved inside a record's `4A` wait, the wait is set to retail's `+0x54` (`ScriptGate::seat_wait`). Otherwise the gate meets a wait once the engine's count reaches retail's, and the count climbs by the frame step, so at step `4` it could be up to three past and the wait would end a game frame early (`concend_field_door_hop`'s `P2[0]` `4A 78`, which bound flat `8`'s clip `26` at vsync `73` against retail's `77`; clip rows off retail `227` to `0`).

### Open doors

The film takes each placed object's script-owned collision-exempt bit `+0x10 & 1` from the state's RAM (`RetailObs::object_exempt`, `World::seed_object_prop_exempt`): a door the state holds open (`mei_house_door_pcsx`, `0x08008881`, its clip at the open end) stops blocking from the first step. With a solid door, the film's first step would touch it and run its record before retail's walk-on.

Bit 1 of the same word is not copied. It is the visibility cull that `FUN_801D79E8` rewrites every actor tick, so in a state it depends on the camera's window and not on the door: `s4_rimelm_door_transition` holds the house's inner door (`town01` record 32) at `0x08008882` from the street, and retail's word reads `0x08008880` from the vsync the outer door's warp lands. With the bit copied, the inner door would never block or be touched again, and the film would walk the player through it to the far wall where retail takes the warp back out at vsync `286`.

### Clip cursors

The film takes every drawn actor's clip cursor from the state's RAM (`RetailObs::object_clips_ram`, through `World::seed_object_prop_clip`), so the columns compare how each pose moves from retail's own phase. A placement the state holds on another clip than the seed's entry bound is bound to the state's clip first: `town01`'s ambient villagers are on their standing move `11` in the state while the entry bound their walk `12`.
The clip is the actor's move request `+0x5C`, and an ambient stream's VM holds its own copy of that word, so the copy is written too (`World::script_npc_move`). Otherwise the stream's next tick would ask for the seed's move and replace the clip. `retock_innkeeper_talk_open`'s innkeeper (flat `50`) then holds retail's clip `8` under the open talk, where the seed's stream would bind its `9` a tick in (clip rows off `299` to `0`).

The clip's control word `+0x62` is written to the channel's context together with the cursor, because the advance reads it there every tick. With the cursor alone, a clip that retail holds at its end (`+0x62 & 2`) would clamp back a frame on the next tick (`chapter2_garmel_pre_songi` clip `23`, `239` to `224`). Kingdom maps are included, because their placements run through the same driver (`map01`'s parked flats `15..=17`). Over the idle set the placements' cursors then agree on nine rows in ten, against about a fifth without it. The remaining differences are a wanderer changing clips on its own stream, a cursor bound off the seat's record, and the clamped one-shots a scene entry plays to their end.

The engine side binds the scene's actors as a play host does (`scene_actors::bind_scene_actors`), which also hands the session's headless frame tail the scene's clip banks (`SceneHost::headless_clip_banks`). The clip cues need these banks. Without them the player's scene picks would not resolve, and an ambient walker would keep its entry clip for the whole film, because its switches between walking and standing would be dropped.

### Wanderers and the random seed

The engine side takes every wanderer's ambient stream and the world seed from the state's RAM (`retail_compare::retail_ambient_streams`,
`World::seed_ambient_stream`), and `engine.csv` carries the seed word in its
`rng` column against retail's `walk_film.csv` `rng`. While the player walks freely, the two agree draw for draw until an engage or a touch separates the runs. A stream that has not started in the state (no variant selected, `+0x86` zero, its cursor at the
head), as one deferred to its placement's halt since the scene's entry, is
restarted from its head: `doman_field_card_boot`'s flat `21` sits under its
prologue's budgeted `38 80 3C` until vsync `20`, and its first draw then lands on retail's vsync `103`. The seed's own run leaves the stream a wait ahead.

### Fog

The film uses the live count that the state's last render step wrote (`_DAT_8007BCA8`, `RetailObs::fog_live_count`), because the first pass's spawner reads it. A state saved between a pass's spawns and its render step holds more records up than that count (`field_walled_collision_pin`: 73 against 66).

A state saved inside a frame, after its actor pass and before its render pass, holds that frame's new fog records before their first step: records at age `0`, more of them than the live count. Retail's first step past such a save is that frame's fog walk, so the film runs one walk at the frame step before its first tick (`pending_fog_walk`).

For a state saved inside the walk itself, only the rest of the walk is run. The walk zeroes the live word before it starts and adds each survivor as it passes it, in slot order (`0x8003F398`, `0x8003F3C8`), so a table that already holds fog sheets, under a word smaller than the records up, shows how far the walk got: the first `live` records up have taken the frame's step and the rest have not. `vell_fog_field` holds `24` up under the word `14`, and its first vsync steps the ten records past the fourteenth and none before them; the film walks just those (`PendingFogWalk::From`). Walking all `24` would free every aged-out record one pass early, and the spawner would find a free slot that retail's does not have (`rng` agreement `29` to `150` of `151`).

The pool alone does not always show this, because a frame whose emitter spawned nothing leaves no age-`0` record, so the film also reads the table the frame is building: the frame opener `FUN_8001698C` points scratchpad `0x1F8003F4` at it and clears it, and a table that holds packets but no fog sheet (`retail_frame_table`) was saved before the render pass reached its fog stage (`bylon_mist_gala_goes_ahead`, which spawns nothing over its cap). Without the walk every record would age and be freed a pass behind retail's, and the first spawn after a record faded out would find a full pool where retail's has room. `LEGAIA_RC_WALK_FOG=1` writes `engine.fog.csv`, the live count and every record's `slot:age:rate:x:z:y` a tick.

### Morph envelopes

Each placed object's op-`0x4B` morph envelope is on both sides as well: retail's `+0x62`, `+0x7C` and lane weights `+0xA0..` in `walk_film_actors.csv` (`morph_*`), the engine's lane weights in `engine.morphs.csv`, keyed by the bind record. The phase of a pulse depends on the time since it was armed, so the film takes each object's envelope from the state's RAM (`RetailObs::morphs_ram`, `World::seed_field_morph`); `jou_field_card_walk`'s mounds then agree weight for weight ([field-ambient-fx](../subsystems/field-ambient-fx.md#two-objects-on-one-mesh)).

### Ambient parts

The film takes each live ambient part's program from the state (`retail_part_vm`, `World::seat_ambient_part_vm`): the PC `+0x70`, the wait `+0x54`, the loop PCs and counters `+0x88..+0x8E` and `+0x5C`, paired with the engine's parts record by record in list order. A part's waits run on the game pass from its spawn, so the pass of its next `rand()` op depends on the time since the scene entry. The seed's settle leaves `koin1`'s parts on other PCs and waits than the state's (`0x5EE` at PC `20`, wait `96`, against retail's `38`, `24`).

Each part's position `+0x14..+0x18` is taken as well, because the frame-cost model's draw walk prices a sprite part by it. With the seed's positions, `doman_arrival_from_korb2`'s thirty-nine sparks, all behind the camera on retail, would be priced as drawn, `43` hblanks too much. Banks and render state stay the engine's. `LEGAIA_RC_PART_DIAG=1` prints both sides' parts.

If the state holds more live parts of a record than the seed created, the missing ones are added as copies of the engine's first part of that record, each with its own program: `map02_field_door_hop`'s spawner `0x148` holds eighteen `0x1D6` children against the seed's eight, and each child's random-operand op (`0x801D371C`) draws on its own pass, so the film's `rand()` agrees to its end. If the engine holds more, the surplus is removed from the end of the list: `garmel_zeto_appears_rising` holds twenty-nine of the spark record `0x728` against the seed's thirty-six, and without the surplus the film prices `318` against retail's `312` (`332` with it).

## The music's columns

`--audio` also compares the music. The cue ring shows what a script asked for, and these columns show what the sound driver did: a track swap's walk, a door's close and re-attach, the first note of the new track, a side-band bank load.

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
| Engine | `word`, `track`, `playing`, `swap`, `vol` | the host's track word, the director's attached track and its sequence's volume, the swap walk in flight |
| Engine | `mk`, `ck`, `mv`, `cv`, `fired` | the tick's key-ons and the sounding voices by bus, and the cue ids the scheduler keyed |
| Engine | `side_req`, `side_ack` | `World::side_band_pair` |
| Engine | `pager` | the typing box's window phase as that state (`WindowPhase::retail_state`), `1` with no box |

The engine side opens its session with the hosts' audio director behind a detached output (`LEGAIA_RC_WALK_AUDIO`), settles it as the audio sweep settles one, and steps the audio frame once a tick (`audio_sweep::film_frame`), pulling one video frame of samples through the mix so the sequencer and the voices run on their own clock. Without the flag the film runs as before and the engine's music columns read `-1`.

The report pairs edges, each retail edge with the engine's nearest of the same kind:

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
| `cuekey` | a cue-slot voice record newly sounding | key-ons on the cue bus |

The two `key` columns name one flush. Retail's calc stages the note-on, raising the voice record's `+0x6`, and the next calc's head flush writes the KON (`jal 0x80065BAC` at `0x80062FDC`); the film samples ahead of each vsync's calc, so the record shows on the flush's vsync. The port writes its KON at the end of the vsync the note-on fired in, the same flush, so its key-on row is a vsync before it ([open threads](../reference/open-rev-eng-threads.md)).

Retail's attach is the play flag and not the open word: the poller opens the source on its install pass and plays it on the next ([audio](../subsystems/audio/bgm-swap.md#the-swap-takes-a-settle-and-a-read)), and pairing the open with the engine's attach hides a frame. A cue-slot record drops for a vsync and returns inside one cue, so a bit that was up within the last three rows is the same key. A retail cue with no ring push on the engine's side pairs with the scheduler's key of that id, and the cue column is read sixteen vsyncs past the field's end, where the battle-start cue lands.

Two stretches are left out of the pairing. What the field init does inside its load (the word and the side-band request its entry slice stores, the poller's pairs parting and levelling, all in game mode `2`) is one black hold on screen, so only the close, the attach and the first key are paired there, on both sides. And a film that runs on into a fight is scored up to the vsync retail leaves the field's modes (`2`, `3`, the menu overlay's `0x17`): the battle's own cues ride another queue.

A film paged with a Cross mash reads a dialogue's pace as well as its sound: a box the engine closes a few vsyncs sooner takes the mash's earlier press, so the offset of every cue behind it steps by the mash period. Read a boxed film's cue order and count first, and its offsets against the last box.

[`film-sets/field-sound.txt`](../../scripts/ci/film-sets/field-sound.txt) names the set and [`field-sound-films.py`](../../scripts/ci/field-sound-films.py) runs it, the retail side cached under `captures/film-retail/_w69-field-sound/`. Its table is one row a film: the cue pushes (retail's count, paired, widest offset, retail-only, engine-only), then the heard edges (`close`, `stop`, `attach`, `key`), the script-side ones (`word`, `swap`, `side`, `ack`) and the emitter's (`amb_on`, `amb_off`) the same way.

What the set shows:

- A committed swap plays three passes after its commit. `kor5` `P2[5]` closes
  the old track on vsync `41`, opens the source on `47` and plays on `50` at
  frame step `3`; `garmel`'s pre-Songi commit closes on `32` and plays on `38`
  at step `2`. The engine's attach and its first key-on read `0` on both.
- A mid-scene side-band load is counted in game frames. `nilboa`'s Delilas intro
  requests `2093` on vsync `313`: its opening passes fall on frames of `4`, `3`
  and `3` vsyncs, the read runs `323..379`, and the acknowledge lands on `383`,
  `70` vsyncs after the store. The record behind its barrier then stores the
  track word on `395` and rings its hop cues on `603` and `605`; the engine
  reads `-1`, `0`, `0` and `0`.
- A walked door that restarts the music fades it under the load. `korout` into
  `kor`: mode `2` on `105`, the sequence's volume stepping `107 -> 1` from `108`
  to `214`, the source closed on `235`, the new track playing on `291`, its
  first key on `307`, the side-band bank acknowledged on `345` and mode `3` on
  `346`. The engine's volume walks the same steps; its close, attach and first
  key read `-2`, the door's own walk-out. `korb2` into `doman`, `juui1` into
  `rugi` and `dolk` into `map01` hold the same `55` vsyncs from the attach to
  mode `3`, and the engine's attach is within three of each.
- A door behind sub-op 6 changes no sound. `map01`'s Genesis Tree record into
  `vozz` and `koin2`'s door into `kor` cross their load with the source open and
  playing on both sides, and neither side closes, attaches or keys.
- A boxed beat keeps the pager's pace. With the pager's rest and press laws
  ([mes](../formats/mes.md#between-two-boxes-the-collapse-and-the-rest))
  `garmel`'s pre-Zeto cue rings on retail's vsync and its commit three off,
  `kor5`'s late cues on it too, and a three-page town talk reaches every page
  wait within a vsync over three talks. A mash amplifies any frame of phase
  ahead of a box, so these films also hold the field frame-cost model to retail:
  `nilboa`'s intro pairs its thirteen cues within two vsyncs. `garmel`'s
  pre-Songi box is the open case: it opens on vsync `118` under a press,
  retail's frames there cost `263` to `269` hblanks, so the opening call (state
  `2`) spends that press, the page skips on the next (`0x0D` on `126`) and turns
  on the one after (`0x19` on `132`, the collapse from `134`). The engine's pass
  grid is retail's through the film, but it reads the first press a frame later,
  types the page through (`0x0D` on `128`, the wait on `134`) and turns on the
  press at `140`: both cues ring eight vsyncs late. [Which call reads a
  press](../formats/mes.md#between-two-boxes-the-collapse-and-the-rest) is the
  frame before's cost against `263`, and retail's two frames there read `263`
  exactly. The engine prices those frames `250..251`, a hblank under the `252`
  that takes the vblank; the interpreter's work for them is `252..254`
  (`captures/film-retail/_w80-s1/songi_box`). With the work outside the passes
  at its measured figure (`LEGAIA_FIELD_COST_OTHER_MEASURED=1`, [the derived
  model](../subsystems/engine/derived-frame-cost.md)) both cues ring on retail's
  vsync.
- An inn stay stops and replays its track. `retock`'s stay arms the timed
  release on vsync `142`: the volume walks `107 -> 16`, the sequence stops on
  `240`, replays on `356` and keys its first chord on `372`. The frames under
  the rest clip's read run four vsyncs each, the last of them the frame its
  `Pause` falls in (`734` hblanks on a `--cd-trace` recording, the `Pause` `2.5`
  vsyncs in), so the replay's own frame runs four as well. The engine prices
  that frame from where the read stood as the frame opened, on the re-price too
  (`World::field_cost_open_xa_left`), and both stays' stops, replays, chords and
  confirm cues read `0`.
- A placed emitter follows the player through a door. Rim Elm's shore loop (cue
  voices `18..20`) falls silent on vsync `32` as the player walks into a house,
  and the engine's within a vsync of it.
- An emitter's off edge is read off the driver's envelope, two rows behind the
  voice. Retail's `cv` is the voice record's `+0x06`, the `ENVX` the flush read
  last (`FUN_80065BAC`): a key-on raises it as it is staged, a key-off leaves it
  (`FUN_80067480` clears `+0x00`, `+0x04` and the held mark), and the release it
  stages is written at the next blank's flush. `map01`'s revival frees its
  emitter's part on the pass at vsync `556`, the tone's linear release (`ADSR2`
  `0x5FCD`) runs `22.3` vsyncs, and the record reads zero on `580`, the pass
  plus `24`. The engine's voice reads zero `22` rows past the same pass, so its
  `cv` column holds each cue voice sounding two rows past its envelope's zero:
  the flush's read, and the one flush the port's voice writes run ahead of
  retail's. That lead is the whole driver's: a ring cue, an emitter and a score
  note key in one flush, as retail's do, so a cue stands where it does against
  the score. What the emitter rows keep is pass phase: `kor5`'s two off edges
  `-3` and `-4` at step `3`, `map01`'s `-2` behind retail's four-vsync frame at
  `543`.
- A rolled fight stores its start cue in the intro. `karisto_sol_pre_encounter`
  leaves mode `3` on vsync `39` and stores `0x1F` on `46`; the engine's intro
  stores it on `43`. The film reads the engine's battle cue queue while the
  intro owns the frame, since that cue rides it and not the ring.
- **A chest, a picker confirm and a shop's cancel ring on retail's vsync** (`chest_open_trace_pcsx` `0x2D` and `0x2C`, `retock_inn_stay_prompt` `0x20`, `shop_arms_root_retock_retail` `0x37`): offset `0` each. The shop's cancel is Circle; Triangle closes it in the port only.

The first pass differs by construction: a state saved mid-walk has one more
pass of the old pad queued, as `kor3_field_route_walk`'s first row does.

The placement report keys on the flat MAN index: the channel slot past the
partition-0 count of the scene the film stands in, re-read when a film crosses
a scene change. A wanderer's heading and seat
are `rand()` history, so one that parts from retail after a few dozen vsyncs is
not a finding by itself; a placement off retail from the first row is.

## The game frame's phase

Retail's pass runs once every frame step of vsyncs, and a state is saved on one vsync of that frame. The frame pacer `FUN_80016B6C` waits each frame out with libetc `VSync(step)` (`jal 0x8005FB84` at `0x800171C0`), which stores the vblank count on return (`0x800797D4`, `0x8005FC8C..0x8005FCA0`), so the vblank counter `0x8007A894` less that store is the vsync of its frame the state holds (`RetailObs::vsync_phase`), and the next pass opens `step - phase` vsyncs into the film.
The engine side seats its game-tick accumulators to match (`actor_vsync_accum`, the CLUT bank's twin): `phase - 1`, and on a phase of `0` it holds the first vsync. `conc_field_card_boot` (phase `0`) read `12` placements off on the seed's own phase and reads `0`, `conc2_field_route_walk` (`0`) `14` to `0`, `dolk2_market_noa` (`1`) `9` to `1`, `koin1_field_route_walk` (phase `2` of a step-`3` frame) `5` to `3`, `town01_field_card_boot` `5` to `0`. A harness seat.

The step is not a constant of the scene either. `FUN_80016B6C` measures it: each frame's time in hblanks goes into a sixteen-entry ring (`DAT_80084098`, cursor `gp+0x440`), and the step is the longest entry against the `0xF0` / `0x1FE` / `0x2D0` rungs, raised to the floor `DAT_8007B9D8`, which the field init stores as `2` on every field scene and every world map (`0x801D6990`). So a state saved a few frames after a slow stretch runs on at the raised step until those samples leave the ring. `garmel_zeto_appears_rising` holds ten clamped samples (`700`) behind six of about `450`: retail runs ten more frames at `3` and then `2` for the rest of the film.

The film seats that ring (`RetailObs::frame_cost_seat`, `World::seed_frame_cost_history`): the history, its cursor, the step bytes `0x1F800392` / `0x1F800393` off the scratchpad, and the newest sample as the cost of every frame that follows. The engine then resolves each next step by the ported law and waits the step of the frame that just ran, as the pacer's `VSync(0x1F800392)` does before it stores the new one. A newest sample reading the clamp under a step of `4` is a frame past the `0x2D0` rung, and the seat costs it there (`map01_tree_revival_cutscene` holds `4`). A harness seat; `LEGAIA_RC_NO_FRAME_RING=1` holds the state's step for the whole film.

A BGM swap the seed's replay started that retail had finished at the save (its requested and loaded index `0x8007BAB8` / `0x8007BA9C` agree, `RetailObs::bgm_swap_in_flight`) installs no frame's price in the film (`World::forgo_bgm_install_price`): the install was retail's before the state. A harness seat; `vozz_genesis_tree_gala_at_tree` priced the seed's install on its first frame and stepped `3` for sixteen frames where retail steps `2`.

An install the seed's replay runs while the model is off arms no price either (`World::tick_bgm_swap`): the model is turned on for the film after the seed, and `nilboa_delilas_family_after_pose`, whose replay installs `2028` before the state's own swap to the next track, priced that install on the film's second frame and stepped `3` from there where retail steps `2` until its own commit.

What the seat cannot know is a cost that changes after the save. `doman_field_card_boot` (`432..449` hblanks at the save) and `korout_field_door_hop` (`471..496`) sit under the `0x1FE` rung and cross it inside their films, retail stepping `3` from there on; `field_walled_collision_pin` (`700..718`) crosses `0x2D0` and steps `4`.

The engine prices a field frame off what it draws ([the field frame-cost model](../subsystems/engine/field-frame-cost.md#the-field-frame-cost-model)), and a film anchors that price on the state's measured cost (`World::anchor_field_frame_cost`): each frame costs the ring's level plus the change the model prices since the seat, so the model carries the film's changes and the ring its level.
The level is the median of the ring's newest eight samples under the clamp, not the newest alone: one frame's time carries its own interrupts (a score's note burst, a CD completion), which the model prices as they come, and `kor4_field_route_walk`'s newest reads `485` where the frames after the save measure `471..480`.
Anchored on the newest, `doman_field_card_boot`'s `rand()` run read `102` of `139`; on the median `118`. A harness seat; `LEGAIA_RC_ANCHOR_SAMPLES=1` takes the newest sample.
Under the score's note term (below) the model prices every burst itself, so the anchor is the frame that carried the fewest: the second lowest of the eight. Interrupts only lengthen a frame, and `kor4`'s median `483` stands `11` hblanks over the `472` its frames settle at once the save's CD read ends; on it the six-note vblank at vsync `167` crossed the `0x1FE` rung retail's stays under. `LEGAIA_RC_ANCHOR_RANK=<n>` takes another rank, a probe. No film's step moves under the anchor: the model's change over `doman_field_card_boot` and `korout_field_door_hop` stays under the `0x1FE` rung that retail's crosses.
The ring is on the clock of the CPU core that saved the state, and a film is recorded on another. PCSX-Redux's interpreter charges a cycle for each data access (`Memory::read32` and the writes in `src/core/psxmem.cc`), where the recompiler loads and stores a constant address through a direct pointer and charges nothing (`recompileLoad` in `src/core/DynaRec_aa64/instructions.cc`). States a breakpoint script saved ran on the interpreter (Lua breakpoints fire only there), and the films run on the recompiler (`run_probe.sh --fast`).
Played from `korb3_field_walk` with the walk film's own script and pad (recordings `captures/film-retail/_w80-s2f/korb3_core_{timing,fast}`), the interpreter (`--timing`) measures `436..446` hblanks a frame where the recompiler measures `430..441`, frame for frame `5..7` more, and the state's ring reads `438..447`: anchored on it, `korb3_p2_2` stands `7` over its recording's level and prices `korb3`'s BGM swap read past the `0x1FE` rung.
`cutscene-films.py --film-anchor` (`LEGAIA_RC_ANCHOR_FILM`, the samples of the film's opening frames before the walk-on poke, the frame in flight at the save left out) takes the anchor off the film's own frames by the same rank. It is opt-in: on the cutscene set it takes `korb3_p2_2`'s camera to `302` vsyncs off (from `481`) and `uru_p2_32`'s to `487` (from `592`), and raises `uru_p2_30` (`27` to `607`) and `uru_p2_34` (`549` to `791`). `uru_field_run`'s ring was saved on PCSX-Redux's interpreter core and reads `7` hblanks over the recompiler's films ([the cutscene films](../reference/open-rev-eng-threads.md#the-cutscene-films-that-end-off-retail)); on the films' own level the model prices their heavy beats `10..13` under, which the ring's level hides.
The anchor is taken once the camera and the fog pool stand on the state's, with the sheets a walk over a copy of the pool emits counted: an installed snapshot carries none, and anchored on an empty sheet list `retona_field_card_boot` read its `45` sheets as a cost rise on the first walk. A harness seat; `LEGAIA_RC_NO_COST_ANCHOR=1` runs the model unanchored, as play does. A still holds the state's measured step for its whole seed and settle, the image child too (`LEGAIA_FIELD_FRAME_COST=0`): the model is play's estimate where no capture says what a frame costs.

The walk-region box is seated off the state's scratchpad (`0x1F800384..87`, `RetailObs::region_box`) before the anchor. The decoration pass, the ground clamp and the actor cull read the box the last re-centre latched (`FUN_800180EC`), not the box of the player's tile, and a state can hold one no tile of its player's would latch: `kor5_post_43a_checkpoint` was latched in the temple (`[20, 79, 43, 99]`) and its player poked outside after, so the entry's latch at his tile (`[5, 0, 60, 62]`) dropped the whole temple from the frame's counts, which priced `91` hblanks against the ring's `220`. Seated, the engine counts the six models retail's walk draws and prices `232`. A harness seat; `LEGAIA_RC_NO_REGION_BOX_SEAT=1` keeps the box the entry latched.

With `WorldToggles::field_cost_score_notes` up (`LEGAIA_FIELD_COST_SCORE_NOTES=1`), the film plays the state's score to price its note bursts (`World::note_score_vsync`): the track the state's libsnd record holds, stepped vsync by vsync until the engine's sequencer stands where the record does (the event its read cursor waits on, with the same `+0x90` left), and on from there a vblank a tick (`score_seat::score_timeline`). The bursts land on retail's vsyncs: `doman_field_card_boot`'s film frames that span a `4`- or `5`-note vblank measure `10..22` hblanks over their neighbours at `156`, `182`, `208` and `235` on both sides, and `korout_field_door_hop`'s nine-note one at `139`.
`engine.cost.csv` writes each tick's count (`score_notes`), the count the frame models read. A harness seat of the score's position; `LEGAIA_RC_NO_SCORE_SEAT=1` plays none.

The seat holds the state's score only. Once the world's own score record stops the slot's occupant (a timed release's expiry, a commit's release of a held score; `AudioState::bgm_slot_stops`) or starts a score from its top (an install, a replay off the pause bit), the session's `ScoreShadow` counts the notes the film plays from there, silent between a stop and the next install as retail's slot is. `koin1b` `P2[5]`'s record installs a new score at vsync `3645`, whose first section keys `8` notes at `3746` and costs retail's frame `60` hblanks; the seat still counted the old score there. `korb3` `P2[2]`'s release fades and stops its score at `792`, and retail's slot is silent until the commit's install at `1130`. `LEGAIA_RC_NO_SCORE_HANDOVER=1` keeps the seat to the film's end.
On the low anchor the term is pure gain on the `rand()` ratchet: `doman_field_card_boot` reads `139` of `139` (`118` off), `korout_field_door_hop` `142` of `142` (`83`), and no film falls (`kor4` holds `97`).

The field party HUD a play host ticks runs in the film too, seated on the state's own countdown (`_DAT_801F348C`) and the position pair it compares the player's against (`_DAT_801F3488` / `_DAT_801F348A`, `RetailObs::hud_cached`, `FieldPartyHud::seat`), so its panel goes up on retail's vsync and the frame that builds it pays for it (`World::note_field_hud_drawn`). A panel the state's own frame builds is seated before the anchor, so the anchor takes it as part of the level: anchored without it, `stone_field_route_walk` counted its readout twice once the kernel drew it and stepped `4` past the `0x2D0` rung, `221` clip-cursor rows off. A harness seat; `LEGAIA_RC_NO_HUD_SEAT=1` starts the kernel unseated.

A held pad walks at the speed of the Field Move option the state was saved under (`0x800846CC`, Walk `0` / Run `1`, which the walk XORs with the run button, `World::field_run_active`). The film seats it (`RetailObs::field_move_run`); most of the library's states were saved under Run. Left on the engine's Walk default, a film walked `8` units a vsync where retail walked `12` (`stone_field_route_walk`, `balden_field_route_walk`, `tunnelc_field_route_walk`), which read as a speed defect and is an input mismatch.
Seated, the distance per vsync matches retail's on step-`2` and step-`3` scenes alike (`stone`, `kor3`, `koin6`, `balden`, `deroa`, `tunnelc` under Run; `first_town_interactive`, `bubu2`, `uru2`, `nilboa` under Walk). A harness seat; `--run` / `LEGAIA_RC_WALK_RUN=1` forces Run and `=0` Walk.

The retail recorder writes the pacer's side of each vsync (`ring_cur`, the slot the next frame stores to; `frame_cost`, the newest frame time; `step`, `0x1F800393`), and `LEGAIA_RC_WALK_COST=1` writes the engine's beside it: each tick's `World::field_frame_features`, step and price (`engine.cost.csv`; its last columns count the models drawn and the objects and primitives a raised `+0x42` sends through the clip arm) and the state's own ring (`engine.ring.txt`). Those two files are what the model is fitted on.

<a id="where-a-film-parts"></a>

## Finding the cause of a difference

[`autorun_field_rand_callers.lua`](../../scripts/pcsx-redux/autorun_field_rand_callers.lua) counts the calls of the `rand()` thunk `FUN_80056798` by return address, a vsync at a time, and writes the fog pool beside them (`fog_pool.csv`, the rows `LEGAIA_RC_WALK_FOG=1` writes on the engine side). Run on a film's state up to the vsync its `rng` column parts on, it names the consumer that drew more or fewer times there. The field's callers:

| Return address | Consumer | Draws |
|---|---|---|
| `0x801D61CC`, `0x801D61E8`, `0x801D6200` | the ambient emitter `FUN_801D6058`, scene arm | `72` a pass: twenty-four candidates, three draws each |
| `0x801D6214`, `0x801D622C`, `0x801D6238` | the same arm's bursts | one for a burst's size, two for each of its points |
| `0x801D629C..0x801D6560` | the fog spawner `FUN_801D629C` | five for a record it seats, two for one the overworld depth test drops, none for one it rejects |
| `0x801D371C`, `0x801D4600` | the move-VM extension `FUN_801D362C`: an ambient part's random operand | one an op |
| `0x80038C74`, `0x80039080` | the scripted-motion VM `FUN_80038158`: a wanderer's stream | one a decision |

Every film that parts before its end parts on one of two causes, read off that probe at the first parted pass:

| Cause | Films | Kind |
|---|---|---|
| A wanderer's stream on another phase than the state's: flat `21` stands under its prologue's turn `38 80 3C` at the save (`+0x54` at `39` of `60`) and its stream defers to it ([below](#a-turn-in-flight-at-the-save)) | `doman_field_card_boot` | engine (the turn) and seat |
| The measured step changing inside the film | `korout_field_door_hop`, `field_walled_collision_pin` | retail's frame time |

`koin6_field_route_walk` and `balden_field_route_walk` parted on the tick order inside the pass: the ambient parts are walked before the placements ([field-ambient-fx](../subsystems/field-ambient-fx.md#the-part-pool-and-the-halted-part-free)), and with the parts ticked after them each wanderer drew the value retail hands a part. Both now agree to their ends (`13` to `91` of `91`, `58` to `150` of `150`), and every placement in both holds retail's heading and seat for the whole film.

Five more films parted on the fog pool until the emitter took its centre from the camera translation rather than the player ([field-ambient-fx](../subsystems/field-ambient-fx.md#mechanism-4---the-ambient-particle-emitter)): `taiku2_field_door_hop` (`51` to `150` of `151`), `rikuroa2_field_door_hop` (`46` to `150`), `rikuroa_field_cave_exit_arrival` (`71` to `150`), `map01_tree_revival_cutscene` (`2` to `76` of `76`) and `s2_rimelm_town01` (`5` to `17` of `18`). The probe's `spawner_calls.csv` (every spawner entry with its tile, the walk-region box and the emitter's span) named it: on `taiku2` the box and span matched on both sides, and the tiles did not.

Three more parted on the ambient parts. A spawner part's op `0x25` child runs its spawn-time first run inside the op ([field-ambient-fx](../subsystems/field-ambient-fx.md#fan-out-and-loops)), so its draws land between the parent's; run after the parent's whole pass, `uru2`'s splash (record `0x6A2`'s `25 0C`) moved the three picks that choose the flag its second spawn tests, and the second spawn went the other way. With the child run in the op, `uru2_field_door_hop` agrees from `1` to `100` of `101`, `jagaroom_field_door_hop` from `4` to `38` of `38` and `vozz_ozma_hatching_crawl` to its end.

Two more parted on the fog pool's seat, each a history the state holds and the seed had not taken:

- **The camera offset.** The fog walk takes the smoothed camera offset `_DAT_8007BCAC` off a record's height before the player-box test that ages it twice (`FUN_8003F3FC`, `0x8003F64C..0x8003F710`). The seed's short settle left the offset on the per-scene initialiser's `0x3C`, still easing down, while `teien_field_run` holds `0`; slot `79`, at height `-112` under the standing player, missed the box, aged at half retail's rate and stayed up a pass longer, so the pool was full when retail's spawner seated a point. The film seats the word (`RetailObs::fog_offset`; `LEGAIA_RC_NO_OFFSET_SEAT=1` keeps the seed's), and the film agrees from `38` to `100` of `101`.
- **The record in flight.** The walk clears a record's alive byte `+5` at `0x8003F734`, after its age and drift are stored, and ORs each half's on-screen result back in (`0x8003F79C`, `0x8003F7DC`); a record left down goes back on the free stack at `0x8003F800`. An allocated record with the byte down is the one the walk was drawing at the save (`retail_fog_in_flight`). `son_arrival_from_doman` holds slot `52` that way, the live word at `46`, the walked survivors below it; read by its alive byte, the seat dropped it, and the engine's pool ran one short of retail's cap. The seat now lists it, walked, and the film agrees from `4` to `13` of `17`, up to the scene load ([the rand ratchet](#the-rand-ratchet) counts across it).

The pass clock is the cause only in the last row: with the ring seated, every other film whose emitter draws each pass opens its passes on retail's vsyncs up to the pass it parts on.

### A turn in flight at the save

A placement's own budgeted turn (`38 <op0> <op1>`, `op1 & 0x7F` non-zero) raises its halt bit, and the walk kernel `FUN_8003774C` turns the actor from the next tick (its case `0x38`, landing when the budget less `+0x54` is at most the frame step) and clears the bit as it lands; the actor tick runs the kernel before the ambient stream (`0x8003BD50`, `0x8003BD98`), and a stream whose `+0x8A & 1` is up defers while the bit stands (`0x800381BC..0x800381C8`).
The port arms the kernel's leg for a placement's own op (`World::arm_npc_rotate_leg`) and a landed turn clears the bit; with no turn the bit would stand for good and `doman`'s flat `21` never wander.
A film seats a turn the state holds in flight as far along as retail's (`RetailObs::held_turns`, `World::seed_npc_turn`): the seed's own run arms and lands it long before. A harness seat; `LEGAIA_RC_NO_TURN_SEAT=1` keeps the seed's. Flat `21`'s first draw then lands at vsync `101` against retail's `103`, a frame early, so the film parts there; left frozen, the placement would agree to `103` only by never drawing at all.

## Menus and shops in a film

A film replays retail's pad, and retail's menu accept opens the menu on Select as on Triangle (`FUN_801D01B0`, `0x801D0258..0x801D0284`); the hosts leave Select to their settings chord, so the film's session takes retail's mask (`RETAIL_MENU_BUTTONS`; `LEGAIA_RC_NO_SELECT_MENU=1` keeps the hosts').
A shop or prize-counter state opens its screen on a menu-overlay runtime the film keeps and steps as a play host does: the field frozen under a suspending screen, the pad pumped for the screen's edges, a screen the field VM opens taking its first step on no edge. A shop state's screen is settled past its fade and the menu overlay's load hold before the film's first vsync, as retail's film opens on the settled screen; its blips go to the film's `cues` column.
A shop state is saved under the merchant's talk, its record parked on the op `0x49` that opened the shop (`retock`'s Arms Shop keeper, flat `59`, cursor `91`); the drive seats that talk behind the arm (`retail_engaged_talk`, `World::seed_engaged_talk`), so the record resumes past the op when the shop closes and holds the scene's wanderers stood, as retail's does. Unseated, `shop_leave`'s ten wanderers walked off at vsync `122` and the keeper never turned into his closing line; seated, one row of the keeper's turn is off, the film's game-frame phase.
Harness seats; `LEGAIA_RC_NO_OVERLAY=1` ticks the field alone. The `conc` menu film opened on Select reads `0` camera and position rows off (`556` before), the `retock` shop film `0` (`336`) with its seven cues paired. The pause menu's own blips are a host's; the film's column carries them by the hosts' rule (above).

<a id="what-the-menu-sound-set-reads"></a>

### Menu sound set

[`film-sets/menu-sound.txt`](../../scripts/ci/film-sets/menu-sound.txt) films shops, the prize counter, item and spell use, a picker and the doors a menu leads to, report only. The shop films (buy, sell, equip, back), the prize counter, the quiz, the town's pause menu and a walked door behind a menu visit pair every cue on retail's vsync. What the others read:

- A use overwrites the picker's pick. Retail's column shows a cue `0` beside
  each use: the apply screens call `FUN_80035BD0(0)` on the slot the picker's
  `0x36` went to and push `0x25` (or the refusal `0x23`) into the next, and
  descriptor `0` is silent outside a battle ([the closed
  slot](../formats/sfx-table.md#the-ring-is-two-arrays-aged-by-one-function-and-drained-by-another)).
  The port drops the pick instead of rewriting it, so the rows read retail-only
  (`menu_use` `1`, `menu_incense` `4`, `menu_heal` `7`) and nothing sounds
  differently. An item's two applies (`FUN_801D8308`, `FUN_801D7FF8`) overwrite
  on the confirm's call and push `0x25` from the next call's sub-state
  (`0x801D84B8`, `0x801D8120`), a vsync on at the menu's step `1`; the port keys
  it there too (`PauseItemsSession::use_cue_pending`, both hosts), and
  `menu_use` pairs its `0x25` at `0`. A spell's cast and the Incense Yes push
  theirs on the confirm's call.
- A picker's answer rings on the confirm's vsync. `doman`'s quiz pushes its
  confirm `0x20` and the record's `0x206` on one vsync: the commit stores the
  pager's `0` / `3` / `6` / `9` as a page's press does, so the dialog SM takes
  the option's jump (`FUN_80038050`, `0x27..0x2A`) and runs the branch in the
  same call (`FUN_80039B7C`, `0x80039BB4..0x80039C8C`). The port's talk and prop
  runners go on into the branch on the commit's call, and the film pairs all
  seven cues at `0`.
- A Door of Light is three vsyncs early from its load on. The old score's ramp,
  the close, the attach and the new score's first key all read `-3` (retail's
  close on vsync `609`), the offset the film already holds when mode `2` opens.
- A Door of Wind's lift is priced a rung low. Of the forty-four game frames
  between the door's cue and the wind's loop, retail runs nine at four vsyncs
  and the port runs every one at three, so the loop, the close, the attach and
  the first key read `-9`. The frames are the same frames; the cost is the
  overworld's under the lift.

## Cutscene films

A cutscene can be filmed from any state of its scene. `--poke V:X:Z` stands the
player at a world position on vsync `V` on both sides (`LEGAIA_POKE`,
`LEGAIA_RC_WALK_POKE`), so a beat opens through its own walk-on tile and its own
flag gates with nothing else written, and `--page N` presses Cross once the
pager has stood `N` vsyncs on a state that waits for the pad. A press on a fixed
grid does not do: every eight vsyncs aliases with frames of four, and `korb3`
`P2[2]` read as a softlock under it.

```bash
scripts/ci/cutscene-films.py                                  # every beat with a cached retail side
scripts/ci/cutscene-films.py --only jiji_p2_7 --ops           # one beat, each op its lag changes on
scripts/ci/cutscene-films.py --record --iso DISC              # record the retail sides the cache lacks
```

The set is [`film-sets/cutscene.txt`](../../scripts/ci/film-sets/cutscene.txt),
the retail side `captures/film-retail/cutscene/<film>/`. The report is a row a
film:

| Column | Counts |
|---|---|
| ops | retail's stops of the record's program counter (`+0x9E`) the engine makes; a stop of one vsync inside a frame is retail's alone |
| last, widest | the engine's lag in vsyncs on the last op both made, and the largest |
| camera off | vsyncs on which any of the eight camera words differs, by any amount |
| place, turn, clip | rows of the cast, at the same op, more than `32` units or `64` of `4096` off, or on another clip |
| cues | the cue ring's pushes: retail's, paired, the engine's own |

A lag that grows through a record is the [frame cost](../subsystems/engine/derived-frame-cost.md):
retail runs the frame at step `3` where the model prices `2`. A lag that jumps
on one op is that op.

The set is held to
[`cutscene-baseline.json`](../../scripts/ci/cutscene-baseline.json), and the
[full gate](build-and-test-speed.md#the-full-gate) runs it as `cutscene-films`:

```bash
scripts/ci/cutscene-films.py --check --out target/cutscene   # engine side against the cache, then the baseline
scripts/ci/cutscene-films.py --propose /tmp/cs.json          # a candidate baseline
scripts/ci/cutscene-films.py --self-test
```

A film's row holds the stops the engine makes (`made`, which may not fall),
the lag on the last op both made (`last`, whose magnitude may not rise), the
widest lag and the camera's off vsyncs (which may not rise), and whether both
sides visit the same scenes. `--check` never records and owes every film: one
with no cached recording, no engine film or no op made fails, and so does one
scored against another recording than the baseline's (a digest of the retail
`walk_film_actors.csv`). A looser value needs a
[`baseline-loosenings.toml`](../../scripts/ci/baseline-loosenings.toml) entry.
The run prints the set's totals: the summed `|last|`, the summed widest and the
camera's share of off vsyncs.

The beat's first vsyncs carry the poke: a player stood on another floor height
glides to it, and retail's follow ease takes one step from the old shot before
the record holds the camera.

## The field sound ratchet

The sound set is held to
[`field-sound-baseline.json`](../../scripts/ci/field-sound-baseline.json), and the
[full gate](build-and-test-speed.md#the-full-gate) runs it as `field-sound-films`:

```bash
scripts/ci/field-sound-films.py --check --out target/field-sound   # engine side against the cache, then the baseline
scripts/ci/field-sound-films.py --propose /tmp/fs.json             # a candidate baseline
scripts/ci/field-sound-films.py --self-test
```

A film's row has four groups, the table's columns: `cues` (the ring's pushes),
`heard` (`close`, `stop`, `attach`, `key`), `word` (`word`, `swap`, `side`,
`ack`) and `emitter` (`amb_on`, `amb_off`). Each holds the edges retail made,
how many the engine paired (`paired`, which may not fall), the widest offset of
a pair in vsyncs and the edges the engine makes alone (`widest` and
`engine_only`, which may not rise). The films run headless, `--jobs` at once, and
read the same from run to run.

`--check` never records, and it owes every film of the set: a film with no
cached recording or no engine film, an engine film shorter than the set's
length, one that never reaches a scene the retail film reaches (retail's scene
sequence must sit inside the engine's), or one scored against another recording
than the baseline's (a digest of the retail `walk_film.csv`) fails. It prints
`[skip]` when no recording of the set is on the machine. `--propose` writes a
candidate, each group at the better of baseline and measurement, and `--bless`
writes the same into the committed file; a lower value needs a
[`baseline-loosenings.toml`](../../scripts/ci/baseline-loosenings.toml) entry
([ratchet integrity](ratchet-integrity.md)).

## The rand ratchet

How far a film's `rng` column agrees with retail's is one number for "the field runs
retail's draws on retail's clock", and
[`walk-film-rand.py`](../../scripts/ci/walk-film-rand.py) holds it to
[`walk-film-rand-baseline.json`](../../scripts/ci/walk-film-rand-baseline.json), a
film at a time:

```bash
scripts/ci/walk-film-rand.py --check                     # every cached film, engine side only
scripts/ci/walk-film-rand.py --only 'kor*' --keep        # a few films, engine CSVs kept
scripts/ci/walk-film-rand.py --propose /tmp/rand.json    # a candidate baseline
```

The retail side is a cache of recordings, `captures/walk-film-retail/<state>/`:
`walk_film.csv`, `walk_film_actors.csv` and the `manifest.txt` that names the pad and
the length, one idle film (`--pad 900-901:L2 --frames 300`) for each field state. A
film is added by recording it into that directory (`walk-film.py <state> --pad ..
--frames .. --out captures/walk-film-retail/<state>`). The ratchet runs only the
engine side, several films at once (the child is headless, and a film is a fraction
of a second, so the whole cache runs in seconds), and skips when the cache is absent.
The count is the same from run to run and at any `--jobs`.

Each side's word column is reduced to its changes, one entry a draw burst. Up to
three leading entries are dropped from either side, which absorbs the vsync inside its
frame the state was saved on, and the entries are compared in order up to the first
that differs: `agree` is that run's length, `draws` the retail film's entries. A film
that agrees to its end reads `agree == draws`. The engine film is ticks `0..frames-1`
against retail's vsyncs `1..frames`, so a draw on retail's last vsync has no engine row
to meet: a run that uses the engine's film up counts the retail entries past its last
tick.

A retail entry its own game frame moves on from agrees when that frame's closing entry
matches the engine's. Its vsync read the word while the frame's pass was still drawing:
the next entry falls in the same frame (the pacer ring cursor `cursor` unchanged), as on
`garmel_zeto_appears_rising`'s vsync `11`, where the emitter has drawn and the part
walk's one draw lands on vsync `12`. The engine runs a frame's pass on the tick that
opens it and writes the word after it, so the entry has no engine counterpart; the
film's words agree with retail's to its end (`146` of `146`).

The entries a scene change folds together agree the same way. Retail's departing
frame draws its pass and stores game mode `2`; the field init then draws the new
scene's entry spawns some tens of vsyncs into its reads (`doman_arrival_from_korb2`
at vsync `143`, `87` after the departure at `56`), with nothing else running between.
The engine loads the destination on the tick that departs and holds the init's vsyncs
after it, so the departing pass and the entry draws land on one tick, and only the
init's closing word has an engine counterpart: a run of retail entries read under mode
`2` agrees when its last matches the engine's entry. `s2_rimelm_town01` and
`son_arrival_from_doman` agree to their ends that way (`18` of `18`, `17` of `17`),
and so does `doman_arrival_from_korb2` (`22` of `22`), whose first pass in `doman`
draws on the vsync the scene opens on
([field-ambient-fx](../subsystems/field-ambient-fx.md#mechanism-4---the-ambient-particle-emitter)).

A baselined film fails `--check` when its `agree` falls, or when it produces no
engine film. A cached state the engine writes no film for (one saved inside a scene
change, `doman_arrival_from_korb2`) has no baseline row and is listed as `[no film]`. One whose retail side holds another number of entries was re-recorded
and is listed, not scored. A state captured on a patched disc (`resident_patch` in
`scripts/scenarios.toml`) is run and reported and never baselined. `--propose` writes
a candidate, each film at the better of baseline and measurement; a lower value needs
a [`baseline-loosenings.toml`](../../scripts/ci/baseline-loosenings.toml) entry
([ratchet integrity](ratchet-integrity.md)). The [full gate](build-and-test-speed.md#the-full-gate)
runs it as `walk-film-rand`.

A film that parts early is not by itself a defect: an engage, a touch or a CD load
the engine answers at once separates the two runs for good, and the count stops
there ([finding the cause of a difference](#where-a-film-parts) names the cause film by film). The ratchet holds what agrees, so a consumer moved onto the wrong clock shows
as a fall on every film that draws through it.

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

A retail push stores the frame that just closed, so the films gate pairs it with the engine row of that frame's last vsync, which carries a mid-frame revision of its price (a score burst's charge, `World::charge_score_vblank`); the game tick that fires on the push's vsync opens the next frame. Paired with that tick instead, `doman_field_card_boot`'s five-note burst at vsync `235` was scored on the following frame's price.

The films are listed in
[`film-sets/field-cost.txt`](../../scripts/ci/film-sets/field-cost.txt) and the states in
[`film-sets/field-cost-states.txt`](../../scripts/ci/film-sets/field-cost-states.txt). A
film is `--pad 900-901:L2` for `300` vsyncs on the PCSX-Redux recompiler, or on the
interpreter when the recompiler wedges (`rim_elm_queen_bee_battle`); the `extra` set
is scored over its first `150`. States captured on a patched disc are neither filmed nor scored on their rings: the scorer refuses a `resident_patch` state, whose resident `SCUS` differs from the disc's (`rikuroa_pre_caruban`, `rikuroa_post_caruban`, `rikuroa_post_genesis_tree`, `dolk2_market_noa` and `cort_evolved_approach_cutscene` carry the shiny-Seru or rename patches, `baka_fighter_entry_pretransition`, both `casino_ticket_counter` states and `karisto_sol_pre_encounter` the new-game seed code). A
state saved inside a load (`doman_pre_entry_card_boot` and two more) parks the pacer
for the whole film and scores no frame. The price scored is the engine's own
(`engine.cost.csv`'s `cost`), cycler uploads included. Re-filmed, the retail side
reads the same step on every game frame and the same cost on all but a few, a hblank
or two apart.

The retail films live in `captures/film-retail/field-cost/<state>/` (`walk_film.csv`,
`walk_film_actors.csv`, `manifest.txt`), beside the cast-sequence films of the same
cache, and the rand ratchet's in `captures/walk-film-retail/`. Both are durable
references: never delete them in a disk cleanup, since the gates have no other retail
side, and a re-film costs a full `record` run. The engine side is re-run on every
`score` under `target/field-cost-films/`, which is disposable.

See also [`retail-compare.md`](retail-compare.md), [`cast-sequence-oracle.md`](cast-sequence-oracle.md).

<a id="what-it-has-settled"></a>

## Findings

These rules of retail were measured with the film, and the engine follows them. The sections
below give the films and numbers behind each one.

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
- A player carried by a script counts as standing still, and the camera's focus is a pass behind (same page).
- A carried player's height glides as retail's does. `tower_field_walk`'s scripted stair walk reads `-32, -8, 0` a pass on both sides once the walker legs leave `+0x16` to the [settle](../subsystems/field-locomotion.md#vertical-settle--ledge-hop---fun_801d1ba0--fun_801d1878); a step snap would land it in one, and the camera fields off over its 61 passes read pitch `1`, eye Y `4`, eye Z `1` (`33`, `35`, `34` snapped). The leg itself spends on the game-frame grid in a prop run as in a timeline (`8` a pass rather than `4` a vsync), so the follow focus trails it a whole pass as retail's does: focus Z off reads `7`, eye Y `1` (`54` and `35` a vsync at a time).
- A cutscene glide steps once a game frame. The mover `FUN_801DC0BC` adds `DAT_1F800393` to its progress once a frame and every pose holds until the next frame. Whether its first step lands on the arming frame depends on where the arm runs: the mover links at the tail of list `0` and the walk reads each node's next pointer before its tick ([retail-compare](retail-compare.md#mid-script-states)), so a glide the system script arms steps on its frame, and one a record context arms as list `0`'s last node, or a placement's record arms from list `2`, steps from the next.
  Films of `bylon_mist_gala_goes_ahead` (record `45` at vsync `62`, the camera first moving at `64`), `vozz_genesis_tree_gala_at_tree` (`434` / `436`) and `nilboa_delilas_family_pose` (`176` / `178`) show the second; `taiku2_field_door_hop`'s `P2[0]` glides from `112` with its own `34 01` fade actor linked behind it, and moves on `112`.
  A node behind the record counts only if it was linked on an earlier frame, since the walk read the record's next pointer before the record ran: `uru` `P2[35]` raises four emitters and a colour tween and glides in one slice, and its camera first moves a frame after the arm (`uru_p2_34`, `1918` / `1922`).
  A floor-ladder oscillator a record seated (`4C 90`, `FUN_801DDE34`) is such a node for as long as it lives: the pool links it at the tail of list `0` and it never retires on its own, so `uru` `P2[31]`, which swings two rungs at `+0x4DB`, arms its `45 0B .. 90 01` glide two hundred frames on and moves the camera on the arming vsync `2270`
  (`retail-exec actor-ticks` on the film's state at `2268`: both `FUN_801DA930` nodes behind the walk-on record's driver, the fresh mover after them; `FieldTerrain::floor_tier_bob_behind_records`).
  A scripted arc's helper and watcher are such nodes while they fly and for two frames after they land ([script-vm](../subsystems/script-vm/opcodes-actor-ctrl.md#0x43-sub-01ab---scripted-arc-jump)).
  The rule applies to glides only: a snap staged ahead of a glide in the same slice (`uru` `P2[34]`'s `45 07 .. 00 00` then `45 07 .. 30 02` at `+0x1A1`) leaves the glide its own place in the walk, and its mover first steps on the next frame (pitch `140` on the arming vsync `332`, `141` from `334`).
  The field camera follows the rule (`World::glide_armed_after_walk`): camera rows off retail read `0` on `bylon_mist`, `364` on the tree film (the rest a frame-step change at `524`), `189` on `chapter2_garmel_pre_zeto` and `614` on `garmel_zeto_defeat_pre_line`. Credited one a vsync, `son_field_door_hop`'s glides would stand between two of retail's poses on the vsyncs between, and the one armed inside the film trail retail's by `step - 1` frames for its whole flight.
  The step is credited on the frame's opening vsync (`FrameClock::count_credited_frame`): the camera fields off retail read `0` vsyncs on `son_field_door_hop`, `taiku2_field_door_hop` and `vozz_genesis_tree_songi`, and `3` on `concnow_field_door_hop`, whose `rng` column agrees to the end (`100` of `100`); the follow ease keeps banking vsyncs toward its passes.
- The camera reads the locked player's let-through (`0x1F800394 & 0x10000`) as the player's tick saw it. `FUN_801D1344` tests it at `0x801D1704` and pins the focus onto the carried player before the objects' records run, so the record's `2F 10` on the pass after the last leg lands (vsync `215`, recorded on retail) still leaves the focus on the landing. Read live after the slice, the focus would stop a pass short for good: `tower_field_walk`'s camera rows off retail read `2` (`101` read live), the two the post-warp snap leaves (the record snaps on the player before the kernel steps him that pass).
- `kor3`'s stair warp lands the camera on the destination block. With the state's queued first pass replayed (`--pad "0-3:LEFT,3-120:UP" --run`) the engine walks retail's path into the kind-0 tile, lands a vsync apart, and stands on retail's shot from the landing on ([the timed warp](../subsystems/field-locomotion/timed-warp.md)). The player turns on the landing too: the room selector's `4C 2x` runs under the landed sentinel and turns him by the octants it moves, to retail's `2048`.
- `concnow_field_door_hop`'s `_DAT_8007BCAC` climbs on both sides: the door-hop record's `4C 49 0A 00 F0 00` is a 240-step ramp ([menuctrl](../subsystems/script-vm-menuctrl.md#sub-9s-tristate)), which the engine also runs as a ramp. The two climb at different rates (about `1.0` and `0.7` a vsync) to different ends (`266`, `234`): the ends are the footing the op read on another phase of the floor bob, and a ramp's rate is its span over the same 240 steps.
- `kor_field_route_walk`'s displayed frame is its pass-two-back pose exactly, filmed over the passes before the save by `autorun_walk_route.lua` with `LEGAIA_FILM_SCENE` ([retail-compare](retail-compare/divergence-arrival.md#the-walk-film-before-the-save)).

### Player movement and headings

- The d-pad remap reads the [authored octant](../subsystems/field-locomotion/per-frame-flow.md#gp0x2d8-is-authored-not-computed).
- A wall slide turns the player on the pass that steps it. The controller's heading stores (`0x801D04C4..0x801D0548`) run once a game frame, and the port holds them to it under the retail walk. A 110-vsync film of `kor3_field_route_walk` under a held Left (`--pad 0-100:LEFT`) holds retail's position, heading, yaw, eye and focus on every vsync, through the three turns of the stair rail's skid; written on the vsyncs between, each turn showed two vsyncs early.
- A held walk's clip runs at retail's rate: `kor_field_route_walk` steps `16` a pass through the same ten frames on both sides.

### Placements and wanderers

- `kor3`'s placements, flats 15 and 20 among them, hold retail's headings for a whole film, with no spin.
- The placements that turn without moving under an idle pad turn on both sides. `rugi_field_card_boot`'s flats `40..=43` (`64` a pass) and `cave01_attached_light`'s flats `4..=8` hold retail's heading on every vsync of a 300-vsync film; `vell_fog_field`'s flat `12` turns at retail's rate (`42` or `43` a pass) one vsync ahead, because of the pass parity of the seed. An engine-side sweep of every field state (`LEGAIA_RC_WALK_PAD` with an empty pad, 600 ticks) finds no other placement that turns in place; the rest that turn often are wanderers.
- Over the cached films every placement holds retail's heading word. Read vsync against vsync with no tolerance, the films of the rand ratchet (`walk-film-rand.py --keep`, each film's `engine.actors.csv` against the cache's `walk_film_actors.csv`) part on three placements, each a turn whose steps fall one vsync ahead of retail's for its length: `doman_field_card_boot`'s flat `21` (a `128`-a-frame ramp from vsync `235`, behind a frame retail spends three vsyncs on and the port two) and `son_arrival_from_doman`'s flats `15` and `16` (one step at `223`). The cause is the length of the frame.
- An ambient stream's turns run at retail's rate and differ only in phase: `rikuroa_field_card_walk`'s flat `16` and `balden_field_route_walk`'s flat `26` repeat retail's ramps a fixed number of vsyncs early, the wait their streams were inside at the capture.
- `geremi_field_door_hop`'s flat `53` follows a wanderer. The scene's system script (`P1[0]`) loops back to `CC 35 85 00 00 37` every pass, a zero-budget face-at whose terminal snap (`0x80037EF8..0x80037F04`) turns placement `53` onto the bearing of placement `55`, a wanderer; retail's heading is that bearing one pass late on every vsync of the film, and the engine's tracks its own `55` the same way. The `facing` channel's `.99` there comes from `55`'s `rand()` history.
- A placement with a motion stream and no talk or menu record stands on its header tile from the scene's start, as the spawner `FUN_8003A1E4` seats every partition-1 placement (`0x8003A328..0x8003A354`). The engine seats it there too: started at the origin, `koin1`'s floating flat `57` would walk from `(0, 0)` and stand at `(4, 0)` where retail's floats along `(9408..9632, 8512)`, its wander drawing on the wrong box. `koin1_field_route_walk`'s `rng` agrees to its end (`35` of `35`) and both `koin1` films read `off retail 0`.
- Prologue-poked placements idle in step. On retail every placement a prologue seats with `4C 51` or pokes with `22` starts its clip on the same pass ([motion-vm](../subsystems/motion-vm.md#the-draws-are-the-worlds-stream)); `town01_field_card_boot`, `vozz_field_card_boot` and `garmel_field_card_boot` show each such clip's placements on one cursor, and the engine's do too.
- Town placements hold retail's headings and seats for a 300-vsync film in `garmel`, `vozz` and `retona` (`off retail 0`); `town01_field_card_boot`'s seven that part are wanderers, each first off after `40` vsyncs or more.
- An idle 300-vsync film (`--pad 900-901:L2`, nothing pressed inside the film) of `retock`, `taiku`, `nilboa`, `jou`, `deene`, `dohaty`, `noaru`, `chitei2`, `korb2` and `jouind` reads `off retail 0`. In `conc_field_card_boot`, `conc2_field_route_walk` and `dolk2_market_noa` every placement that parted turned or stepped at retail's rate one vsync early, and in `koin1_field_route_walk` one vsync late: because of the seed's pass parity. The film copies it ([the game frame's phase](#the-game-frames-phase)), and `conc`, `conc2` and `town01_field_card_boot` read `off retail 0`. The remaining differences are `dolk2` flat `70`, a vsync-one seat `64` units off retail's on every row, and wanderers (`doman` flats `21` / `23`, `koin1` flats `17` / `55` / `60`).
- `dolk2_market_noa`'s flat `70` was moved by an earlier cutscene. The placement (`P1[41]`) heads on tile `(73, 119)`, and the spawner `FUN_8003A1E4` seats it at `tile * 128 + 0x40` (`0x8003A328..0x8003A354`) and stores the seat tile `(z - 0x40) >> 7` into `+0x8D` (`0x8003A514..0x8003A534`): `(9408, 15296)`, tile `119`, the engine's seat. The state's node holds `(9408, 15232)` with `+0x8D = 120`, a tile the spawner cannot write from that header; the scene's `P2[7]` runs the context (`CC 46 51 49 78 ..`, an NPC run to `(73, 120)`) and moves it with its move programs, so the seat is what that beat left, and a film seeded from the scene's spawn does not replay it. The state is also a resident-patch capture, outside the retail set.
- A beat's last turn holds when the engine plays the beat. `son` `P2[5]` turns Luctes (flat `10`) onto `0x600` at `(2432, 7936)` and the engine film from the mid-beat checkpoint ends on the same heading and seat; a checkpoint after the beat seeds through the card load, whose entry stands him on his record's `0xE00`, so its facing miss comes from the seed. The comparison seats the beat's turn ([retail-compare](retail-compare.md#the-seeding-model)).

### Talks

- A talk turns and restores the addressed placement on both sides. `town01_field_card_boot` (`4-8:UP`, then Cross every `50` vsyncs) snaps flat `47` onto the player bearing as the box opens and writes its `+0x5A` back as the last page closes, on both talks of the film; the engine's edges land four vsyncs before retail's, the film's input latency on every press (the opening tap turns the player four vsyncs apart too).
- A mashed talk reopens on retail's pass. The field sound film `npc16_talk` (Cross every `8` vsyncs for `800`) opens and closes the talk on flat `52` at retail's vsyncs `143`, `247`, `279` and `383`, since the pad controller waits out the [touch hold](../subsystems/field-locomotion/timed-warp.md#the-touch-hold) a talk's last page leaves; without it the engine reopened at `127`, on the talker's first turn back, and the film's `rand()` column parted there rather than at `423`.
- A post in the touch mailbox stays valid across the save. `town01_npc16_dialogue_first_page` holds `DAT_80073F1C = 0x34` from its first vsync, a post for flat `52` made before the capture, and retail's flat `52` consumes it at vsync `421` as its wander retires into `05 78`: the wait's touch-wake head ([motion-vm](../subsystems/motion-vm.md#the-touch-post---fun_8003d038)) cuts it short and the next leg starts at `423`.
  The film seats the post on the named placement's stream (`World::seed_ambient_touch_mailbox`; `LEGAIA_RC_NO_MAILBOX_SEAT=1` keeps the seed's empty slot), and the `npc16_talk` film's `rand()` column agrees on all `799` rows with every placement on retail's seat and heading.
  Read with `autorun_field_rand_callers.lua` under the film's pad (`LEGAIA_PAD_SCRIPT`, `LEGAIA_CTX_LOG=1`), which also showed retail ticking flat `73` ahead of `52`, as the engine does.
- A wanderer's turn after a talk starts from the restored heading. A state saved inside a talk holds the talker's touch save in `+0x5A` (the one placement whose record runs, `+0x10 & 0x100`), and the film seats it (`retail_talk_facing_save`, `World::seed_talk_facing_save`) so the talk's end restores it; a harness seat. Talk films with Cross every `40` vsyncs over `town01_npc16_dialogue_first_page`, `koin3_gold_card_guard_talk`, `casino_ticket_counter_dialog`, `retock_innkeeper_talk_open` and `town01_tetsu_topic_prompt` then hold every talker on retail's heading through the talk and after it.
  The wanderers' resume after the last page lands on retail's pass once the streams tick behind the talk's teardown ([motion-vm](../subsystems/motion-vm.md#the-draws-are-the-worlds-stream)): `town01_npc16_dialogue_first_page` (Cross every `40` vsyncs from `20`) reads `off retail 0`, every placement on retail's seat, heading, clip and cursor for its `360` vsyncs, and `koin3_gold_card_guard_talk` and `koin1_field_route_walk` read the same.
- A talk stops every deferring wanderer, and not only the talker, so under an open box the others neither walk nor draw; with the player engaged for the whole run ([motion-vm](../subsystems/motion-vm.md#the-0x8a-byte-is-a-suppression-mask-not-an-enable)) `retock_innkeeper_talk_open`'s `rng` agrees `150` of `150` and `retock_inn_stay_prompt`'s `150` of `151`, and over the idle set the placement rows off retail's heading read `7449` (`13452` holding the talker alone), off its seat `8607` (`15950`).

### Scripts that move the player

- A record's wait restarts when a player leg it armed lands. `tower_field_walk`'s lift glides the player, fades and waits `4A 3C`; retail moves the player `60` vsyncs after the glide lands, not after the fade begins, the landing clearing the record's `+0x54` ([script-vm](../subsystems/script-vm/opcodes-yield-state.md#0x37--0x41--0x47-yield-family-motion-ops)). The engine lands the move on retail's vsync: player position off `16` vsyncs, camera `101`, `rng` `52` of `150`.
- A record waiting on a player leg moves on the pass after the leg lands. The runner steps the record ahead of the walk kernel in the object's tick (`FUN_8003BC08`: runner at `0x8003BD34`, kernel at `0x8003BD50`), so on the landing pass it still finds the leg in flight. `tower_field_walk`'s lift record walks the player, lands and walks him on; resumed on the landing pass, each later leg would start a pass ahead of retail's. The engine resumes it on the next pass, and the player stands on retail's position on every vsync of the film.
- A door's arrival opens on retail's vsync and pass. In the retail-faithful mode the field init holds the mode-`2` vsyncs it reads ([cutscene](../subsystems/cutscene/credits-hold.md)), the first tick after it opens a game frame, and a walk-on record spawned from that frame takes its first slice in it.
  `juui1_vortex_exit_flash` holds flats `9..=11` on retail's seats under the closing flash: their compass walks run on past the record's `3F`, which the port ends the record on ([script-vm](../subsystems/script-vm/opcodes-yield-state.md#0x37--0x41--0x47-yield-family-motion-ops)).
  `rugi_flyin3` (`juui1_vortex_exit_flash` into `rugi`) resumes at retail's `337` with the turners (flats `40..=43`) on retail's heading to vsync `782`, and the seek-ahead in its arrival record `P2[72]` holds for the drive's seek, so the party is seated at retail's `348`. `son_arrival_from_doman` takes the arrival record's seat on the first mode-`3` vsync, as retail does.
  Retail's first two frames there run `4` vsyncs, the first past the `0x2D0` rung on the arrival record's camera re-centre, which the model prices ([engine](../subsystems/engine/field-frame-cost.md#one-off-work-a-frames-tick-runs)); the film's position rows agree from the arrival on.

### Random draws

The `rng` column, read as draws per vsync (step the LCG from one row's word to the next), shows a routine that runs on the wrong clock. Every retail draw is on a pass vsync, so an engine draw between passes is a defect. Two were found this way: the ambient move-VM parts ticking on a counter of their own ([field-ambient-fx](../subsystems/field-ambient-fx.md#the-part-pool-and-the-halted-part-free)), and the fog pool walked every vsync with `dt = 1`, which freed an aged-out record a vsync early, so that the next pass's spawner drew a burst that retail does not ([renderer](../subsystems/renderer/vram-passes.md#field-fog-sheets-fun_8003f348)). An idle film of `deroa_field_door_hop` then agrees draw for draw over its whole 300 vsyncs.

### Battle intro

Field placements stand still under the battle intro. Its init rebuilds the actor lists and stores game mode `9` (`FUN_801CE8CC`), so no placement's driver `FUN_8003BC08` runs until the fight.
Until the mode-`8` store the field frame runs whole: a walked roll and a scripted fight's op `3E` both store it on the frame after, and `vozz_genesis_tree_songi`'s ambient emitter draws a whole pass there (`84` words, vsync `1852..1854`). `rim_elm_queen_bee_battle` (interpreter film) holds the seed `0xE49D91B4` from the intro's seeding (vsync `92`) to the battle's first draw (`234`); the engine's wanderers stand still through that window too (drawing, they would draw twenty times and open the fight on another seed), so it opens on retail's. The remaining differences are the opening's clock and one step in its order.
The engine's intro starts at the trigger, where retail spends six vsyncs in mode `8` loading the intro overlay, and with the load pauses kept its fight stands on [the battle load](../subsystems/battle-stage-camera/intro.md#the-battle-load) as retail's does from mode `21` (vsync `235`) to its first steady pass at `363`.
A `--rand-callers` recording of the state lists retail's draws through that load: the species order (`ra` `0x80055CE4`, vsync `233`), four frame-driver discards (`0x80046D34`, `263..267`), the idle phases (`0x8005154C` once and `0x800518D8` four times, `277` and `318`) and the formation roll (`0x80051EF0`, `0x80051F14`, `0x80051F6C`, `361`).
The engine deals the same nine setup words in one tick and stands on retail's seed at its first steady pass (`0xD3638576` on both).
It gets there with the round's five initiative rolls already drawn, though: retail rolls them (`0x801DA7F8`) on the round-start pass at `545`, behind that pass's discard and ahead of the pick's tie draw (`0x801DAD14`), and has run four discards under the load that the engine has not.
The two cancel at the first steady pass and the keys are rolled off other words; the engine also runs `96` intro passes to that round start where retail runs `91` after its four. Grade `capture`.
The four discards are the sweep's own passes, not the load's: the frame driver draws at the head of every pass (`0x80046D2C`) and seats the fight on its first pass at entry counter `0x84` or more (`jal 0x800513f0` at `0x80046F74`), so the loader's words stand behind the discards of the passes that open at `0x80`, `0x82`, `0x83` and `0x84`.
The pass the engine runs over is the back attack's: state `0x0B`'s `ctx[+0x290] == 1` arm runs the sweep and the seeder on the pass its timer expires (`0x801D0E78..0x801D0E8C`), where the plain arm stores `0x14` and seeds a pass later (`0x801D0ED8`). Grade `disassembly`.
With the three in (the loader's words behind the discards, the seeder at the round start, the back attack on the expiry pass) the engine draws this state's stream site for site through the first round's picks (`WorldToggles::battle_opening_rand_order`).
The count of discards ahead of the loader is the first pass's step, which the intro's completion frame leaves; the engine prices that frame (the battle track's attach and the intro style's work) and opens on retail's step on all three filmed entries: `vozz_genesis_tree_songi` on `4` (two discards), a `noaru` random fight on `1` (five), the Queen Bee on `2` ([open thread](../subsystems/battle-stage-camera/camera-opening.md#the-openings-rand-order)). The sweep and name-hold passes, which retail runs at `3` for thirty passes after the load on a party of three, are priced and match retail's `63` from the loader to the round start. Grade `disassembly` + `capture`.
