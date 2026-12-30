# Audio state sweep

Part of [audio](../audio.md): a tool that checks, for every retail save state in the library, that
the engine plays the same track, volume, tempo and cues.

The sweep reads libsnd's state out of each retail state's main RAM, so both emulators' states take
part. It seeds the engine into the state through the retail comparison corpus's seeding, with the
audio director on a device-less output and every settle tick running the hosts' audio frame
(`BootSession::step_audio_frame`). The [trace oracle](trace-oracle.md) compares one track's notes;
the sweep asks, state by state, whether the engine plays the **same** thing.

The driver is `scripts/ci/audio-sweep.py` (`--jobs` seeds states in parallel; the report is the
same at any count), the CLI `legaia-engine audio-sweep` and the module
[`legaia_parity::audio_sweep`](../../../crates/parity/src/audio_sweep.rs).

## What is read and scored

| Retail word | Reads |
|---|---|
| `_DAT_801CD2B8`, `*(0x801CD2C0 + slot * 4)` | open libsnd sequences, each record's `+0x04` score start, `+0x26` VAB id (`FUN_80062410` `0x8006244C`), `+0x58` volume, `+0x94` tempo, `+0x98` flags (`0x1` playing) |
| `0x8007051C + n * 0x10` | the sound-source records: `+0x8` open, `+0xA` the libsnd sequence `SsSeqOpen` returned (`FUN_80026410` `0x8002643C..0x80026464`); source `1` is the field BGM, `5` the battle track, `10` the ending theme |
| `0x801CDB50 + v * 0x36` | per-voice records: `+0x06` live envelope, `+0x10` owner (`0x21` the cue slot), `+0x18` VAB slot |
| `0x8007BAC8`, `0x8007BAB8` / `0x8007BA9C`, `0x8007B750` | the track word, the requested / loaded bank index (unequal while a swap is in flight), the sound flags |

A sequence's track is the `music_01` entry whose bytes carry its score and whose VAB header
matches the bank its id installed. Two entries can open on the same bytes and differ later, so of
the entries that open alike the track is the one that matches the sequence buffer furthest
(`TrackBank::score_reach`). `2015`, which `retock`'s states play, is `2014` with one tone's centre
note raised (`0x4C` to `0x50`), one channel-volume byte lowered and a note added `3276` bytes into
the score.

| Channel | Scores | Result |
|---|---|---|
| `track` | the field-BGM source's track (else the ending source's, else any playing track) is the engine's attached one | every walkable state |
| `playing` | that sequence is playing exactly when the engine's gate is open | every walkable state |
| `seq_vol` | its `+0x58` against the engine sequencer's volume, same track | every state on one track |
| `tempo` | its `+0x94` is a tempo its score writes, rounded as `FUN_80062410` rounds (`0x80062598..0x800625E4`) | every state on one track |
| `ambient` | the engine sounds as many SFX-bus voices as retail has cue voices ringing; on a PCSX-Redux state, looping voices only | every state with a cue voice; a PCSX-Redux state with a looping one |
| `battle_track` | the battle source's track is what `music_labels::battle_track_for_sound_set` (the rule `World::swap_to_battle_bgm` runs) picks from the state's own sound set and `DAT_8007B64B` | every battle state scored |

Battle states are not seeded (the battle half of the corpus is `retail_compare_battle`'s), so
their channel tests the rule on retail's inputs. Seventeen are not scored, and the report gives
the reason: thirteen forced entries that loaded no battle bundle (the field track plays on under
sound set `0`), and four inside the Gaza fight, whose intro zeroes the set it read (formation head
`0xA6`).

### When the volume is read

The engine's sequence volume is read where a state is saved: at the vblank, after the frame body
and before that vsync's `SsSeqCalc`, so the sweep reads it ahead of the tick's mix. A ramp reads
one calc apart on the two sides of that order; `nilboa_delilas_family_pose`, captured inside a
[timed release's](bgm-control.md#the-timed-release-is-a-scheduled-bgm-pause) fade, reads `83` on
both, where the reading after the mix is `82`.

<a id="the-sweep-on-menus-and-minigames"></a>

<a id="menus-the-front-end-and-the-minigames"></a>

## Menus and minigames

- **Menu states** are the field seed with their screen opened as the image corpus opens it
  (`pause_menu_drive`: the pause menu, a shop, the prize counter). The field is frozen under it,
  as retail's mode `0x17` swaps the field overlay out, and the audio frame alone runs on. The
  screen is set open and not pressed to, so no press cue rings, and a menu state scores no
  `ambient`.
- **Front-end states** (the title, the Continue grid and its card check) have no track word yet.
  The hosts score them with the title theme (`BootSession::start_title_bgm`), and nothing seeds
  them as a field.
- **Minigame states** take the image corpus's own seed (the departure's card load, the door warp,
  the phase's drive) and are read while the phase holds.

Two latches are lowered for a minigame seed, because retail raised them after the entry script had
chosen the track:

- A casino seat's latch (`0x4B6..0x4B8`) is its own record's, raised after `koin1`'s entry chose
  the floor's `2018`. Raised, the entry's `+0xEF..0x10C` arms park the track.
- The sign-up host raises `0x59B` or `0x59C` before the warp, after `koin3`'s entry started
  `2055`. An entry that reads one raised parks the track and spawns the contest's return record
  (`75 9B` / `75 9C`, then `35 00 10 01`, at P1[0] `+0x16D..0x185`).

### Results for menus and minigames

Every pause-menu, shop and prize state plays retail's track. The fishing venue's init stages its
own track, `2017` ([`minigame-fishing.md`](../minigame-fishing.md)).

The dance's count-in states (`minigame_dance_retail_ready`, `_go_in`, `_go_out`) hold the hall's
`2055` open on the field source and stopped. The dance init stops that source
(`FUN_800266E0(0x8007052C)` at `0x801CF3FC..0x801CF404` in `FUN_801CEF54`, PROT 0980) and raises
pause bit 1 (`0x801CF320..0x801CF328`), and the song attaches on the minigame source when the
count-in clears. The port's door warp pauses the hall's track the same way
(`World::pause_for_minigame_bgm`, the script pause's sub-op `2`).

`conc_pre_entry_card_boot` holds the title theme at sequence volume `127`, the other front-end
states at `107`. Its live audio level `_DAT_8007B910` reads `254` against the reference
`_DAT_8008457C`'s `215` (every other front-end state holds `215`), and every reader halves the
level into the sequence volume. The state was saved inside the Load's result line ([title theme
during a load](#the-load-fades-the-title-theme)). The sweep reads it under the port's own Load:
`RetailAudio::card_launch` reads the arm's hold and ramp words off the state, and the front-end
seed drives the save-select session through a Load to the same frame of its result line, so the
row reads `127` on both sides.

<a id="the-load-fades-the-title-theme"></a>

## Title theme during a load

While "Load successful." is on screen the title theme rises from sequence volume `107` to `127`
and then fades out over sixteen frames before the field loads. The line is the card manager's
`LaunchFade` arm (sub-mode `0x16` of `FUN_801DD35C`), which the New Game's black runs too. While
the title's entry word `_DAT_8007BB00` is up the arm stores the live level every frame
(`0x801DFA00..0x801DFA58`): `(0x1000 - ramp)` clamped to `0..=0xFFF`, times `0xFF` (`sll 8`,
`subu`), over `0x1000` (`sra 12`), with `ramp` the word `0x801EF154`. The ramp stays `0` through
the `0x5A` hold and then climbs `0x100` a frame.

A PCSX-Redux write watch from the Continue grid
([`autorun_continue_level_watch.lua`](../../../scripts/pcsx-redux/autorun_continue_level_watch.lua),
`load_grid_endgame_card`, Cross / Up / Cross) reads that store and no other until the scene's own:

| Vsync | Store | Level | Title sequence volume |
|---|---|---|---|
| `327` | sub-mode `0x16` begins | `215` | `107` |
| `328` | `0x801DFA58` (every frame to `434`) | `254` | `107` |
| `329..417` | | `254` | `127` |
| `418..433` | the ramp | `239`, `223` .. `15`, `0` | the level one frame back, halved |
| `435` | master mode `2` | `0` | `0` |
| `672` | `0x8003B6B4`, the MAN loader's rest | `215` | the field's track |

A press during the hold only starts the ramp early ([the result line](../save-screen.md)). The
pause menu's Load runs the same arm with the word down and stores nothing.

Port: the Continue's result line is the hold and the ramp
(`save_select::COMMIT_LOAD_RESULT_FRAMES`), and `ContinueScreen::music_level` is the store
(`save_select::launch_fade_music_level`). Both hosts pass it to
`AudioDirector::front_end_level_frame`, which applies it one frame back as the frame driver does,
and the scene entry returns the level to its rest value (`AudioDirector::rest_audio_level`).

### New Game

A New Game fades the theme through the same arm. The same probe from `title_menu_idle` (Up, Cross)
reads the store at `0x801DFA58` from the confirm's frame: `254` for `90` frames, the theme at
`127`, then the ramp to `0`. `LaunchGame` (sub-mode `6`) stops the title's source
(`FUN_800266E0(0x8007052C)`, `0x801DFB74`) on the launch frame, two vsyncs before master mode `2`,
and the level stays `0` until the MAN loader resets it. Nothing cuts the theme earlier.

The port enters the opening scene ahead of the black, so the director holds the opening's BGM
commands for it (`AudioDirector::begin_launch_hold`, from `BootSession::begin_new_game_launch`).
The title theme plays on under `World::launch_fade`, the audio frame stores the arm's level over
it, and the frame the fade ends on stops the theme (`AudioDirector::stop_launch_source`).

The field's load is silent as well. A key-on census of the same New Game
([`autorun_keyon_census.lua`](../../../scripts/pcsx-redux/autorun_keyon_census.lua), Up, Cross
from `title_menu_idle`) reads:

| Vsync | Event |
|---|---|
| `202` | master mode `2` |
| `418` | the MAN loader resets the level |
| `420` | the opening's track word `2063` |
| `582` | mode `3` |
| `595` | the opening's first note |

The track is first heard on the field's own frames, and the port's held commands wait for the same
point: the first audio frame with `World::field_init_hold` run out resets the level and runs them
(`AudioDirector::end_launch_hold`). In the faithful mode (`skip_load_holds` off, a `380`-vsync
hold) the title's release and reverb ring out under the black and the opening's first note sounds
`15` frames past the load. With the load skipped, it sounds right after the launch frame. Pinned by
`engine-session/tests/new_game_launch_audio_disc.rs`: `90` frames at `254`, then `239` .. `15`,
`0`, `0`, and a silent load.

## Cue timing in minigames

With `LEGAIA_SWEEP_LISTEN_TICKS=<n>` the minigame seed also times the cues. It listens `n` ticks
past the phase whatever the phase does, records each keyed cue on the listener's tick (`cue_ticks`
in the report), and runs the arms' own audio steps both hosts run each frame
(`sound_baka_announcer`, `sound_muscle_hub`). Against a retail key-on census from the same state
(`autorun_keyon_census.lua`, `cuekey` and `xa` rows):

| Cue | Engine, ticks past the phase | Retail, vsyncs into the state |
|---|---|---|
| the Baka Fighter attract card's announcer line (`XA33` channel `15`, `118` sectors) | `43` | `41` |
| the dance's `GO!` cue `0x201` (ring store `0x801CFBF4` a vsync before) | `69` | `61` |

Both phases are matched with a lead (the cabinet's intro clock, the READY counter less the display
lag), so these are upper bounds. The slot reels, the Muscle Dome's Welcome card and the fishing
shore key nothing on either side over `320` vsyncs.

## States that need their history

A state can hold music or a sound bank that its scene's entry script does not load. A card load
replays only the entry script, so the seed has to reproduce the earlier step.

### Doors

A state reached through a door can hold the music that a sub-op 6 door kept ([music across a
door](bgm-swap.md#a-door-keeps-its-music-only-behind-sub-op-6)). A manifest entry that names its
door (`arrival = { from = "kor4", door = 13 }`, `psx_ram_image::scenarios::ScenarioArrival`) is
seeded through it: the card load enters the door's scene, its entry settles,
`SceneHost::take_door_to` puts the player on the door's walk-on tile (or installs a door record no
tile spawns), and the session ticks until it holds the captured scene. These states are seeded
this way and match retail:

| State | Door |
|---|---|
| `s2_rimelm_town01` | from `opurud`, `P2[9]` |
| `koin6` / `koin4` | from `kor4`, `P2[13]` / `P2[9]` |
| `retockin_field_route_walk` | from `retock`, `P2[18]` |
| `station_field_door_hop` | from `ropeway`, `P2[27]` |
| `son_field_door_hop` | from the overworld `map03`, `P2[13]` |

With the sub-op 6 latch disabled the first three fail (the entry's own start replaces the kept
track), while `retockin` passes either way because its entry parks.

The replay runs through the destination's load hold (`World::field_init_hold`). The entry script
names its track behind that hold, so a sample inside it would still read the scene the door left. A
state inside a running record is timed by its script gate instead.

The room sweep (`autorun_room_sweep.lua`) stood the player on a scene's doors one by one, and its
`station_room_*`, `son_room_*` and `retockin_room_*` states name the door the capture first came
through. It reached some scenes by writing another name over a door's destination:

- `urudre2_room_*`, `urudre3_room_*`, `concnow_room_*` and `opstati_room_*` came through
  `tunnelb`'s `P2[36]`, which leads to `tunnelc` on the disc and raises sub-op 6. They hold
  `tunnelb`'s `2007`. The manifest names the door as the disc has it and the rewrite
  (`via = "tunnelc"`), and the engine keeps `2007` too.
- `son_room_arrival` came through `koin2`'s `P2[0]`, which leads to `kor`, and holds `koin2`'s
  `2005`.

Nobody hears `2007` in the dream scenes in play. `uru`'s own doors `P2[33]` and `P2[31]` raise no
sub-op 6. `urudre2` starts `2046`, and `urudre3` starts `2019` behind the flag `0x3F3` that `P2[31]`
sets (`engine-scene-host/tests/door_keep_bgm_disc.rs`).

### Doors inside a scene

An object's record can move the player within the scene and change the track on the way: sub-op 9
selects, `MoveTo` moves, sub-op `0xA` commits. The object is [bound to its record by a gate-0
trigger](../field-locomotion/trigger-block.md#kind-1-gate-0-object-binds) and runs when the player
walks into it. A state behind such a door names its tile (`tile = [25, 29]`), and the seed pushes the
player into the object from each side, with a press, until the record lands him where the state has
him.

| State | Record | Track |
|---|---|---|
| `uru_room_31_90`, `uru_room_119_91`, `uru_room_83_4` | `uru` `P0[16]`, `P0[18]`, `P0[20]` | `2025` |
| `geremi_room_83_29` | `geremi` `P0[14]` | `2046` |
| `retona_room_62_70` | `retona` `P0[3]` | `2025` |
| `town0c_room_32_83` | `town0c` `P0[31]` | `2004` |
| `retockin_room_105_7` | `retockin` `P0[14]`, behind `retock`'s door | `2021` |

### Where the entry script ran

An entry script can test the player's position. `koin1` and `doman` choose their track by a box test,
`balden2` retires the chests of the half of the map the player did not enter by, and `retona` installs
the camera of the region he entered in. A state saved in a room behind an inner door lies outside
those boxes. For the entry's first eight passes the comparison therefore puts the player on the
state's entry operand (`_DAT_80073EF4` / `_DAT_80073EF8`), and then on the state's own position. The
still comparison, the audio sweep and the [NPC casts](../../tooling/npc-casts.md) all do this.

A door the player used later can have undone what the entry did. After the eight passes, a system flag
that they raised and the state has clear is cleared again, and a visible-tile window that is not the
state's goes back to the field default.

### Credits

The credits vignettes keep their music across a scripted chain of scenes. Their entries park on
`0x1000`, so the track is the one the chain's earlier scenes started.

- `town0e`'s `P2[6]` (the ending's walk out of Rim Elm) selects and commits `2001` (sub-ops `9` /
  `0xA`), raises sub-op 6 and changes scene to `map01`, whose entry parks.
  `ending_vignette_rimelm_walkaway` plays `2001` under the word `0x1000`.
- `edteien`'s entry starts `2068` on the ending source, and its `P2[0]` raises sub-op 6 and
  changes scene to `edbylon`, which parks. `ending_vignette_biron` plays `2068` under the same
  word.

Both are seeded from the scene before (`arrival = { from = "town0e", door = 6 }`,
`arrival = { from = "edteien" }`) and match retail on every channel. The PCSX-Redux credits states
take the same arrivals where one hop reaches them (`credits_rimelm_walkaway_pcsx`, both
`credits_edbylon_*_pcsx`). The vignettes after `edbylon` are several parked scenes past
`edteien`'s start, which no one-door arrival replays, so they name the history
(`kept_bgm = 2068`); `engine-scene-host/tests/door_keep_bgm_disc.rs`'s credits-chain test pins
that the engine's own chain plays `2068` through every one of them. `town0e`'s `P2[6]` opens on a
line of text at `+0x61`, which the replay pages because `World::dialogue_owns_input` counts a
modal cutscene record's box.

### Cutscene transitions

`town0d_arrival_narration` keeps its music across a cutscene. `concend`'s `P2[0]` raises sub-op 6
(`35 00 00 06`) ahead of its scene change into `town0d`, and the narration there selects `2016`
with sub-op 9 and holds the commit, so retail still plays `concend`'s `2041` under the word `2016`
(flags `0x9`: bit 0 pending, bit 3 settled). Seeded through the cutscene
(`arrival = { from = "concend", door = 0 }`), the engine's own door logic keeps `2041` too; a card
load into `town0d` starts `2016` at once. The replay's deadline covers the record's `3293` frames
of `WaitFrames`.

### Side-band banks

A record's side-band request is also part of the history. `conc3`'s entry requests `2116`
(`36 01 80 44 08`), the inn's `P2[9]` requests `2070` at `+0xCD`, and the ceremony `P2[10]` plays
its runtime rows (`0x201` .. `0x214`, category `3`) out of `2070`'s bank until its own `2116` at
its end. A card load runs the entry and not `P2[9]`, so a resumed ceremony would play its cues
into a bank that holds none of their programs. When the seed resumes the gate's record it
therefore sets the pair to the one the state holds (`_DAT_8007BABC` / `_DAT_8007BAA0`, settled),
through op `0x36` sub `1`'s own handler (`World::seat_side_band_request`). The record's own
requests on its way to the gate replace it as retail's do.

### Swaps in flight

Retail holds a cutscene's new track from the sub-op 9 select to the commit
([`script-vm/opcodes-effects-music.md`](../script-vm/opcodes-effects-music.md#sub-op-9-selects-its-commit-starts-the-track)),
and the two `chapter2_garmel` states were saved inside that window. `kor5_post_436_organic` was
saved between a commit and the install (flags `0x19`, no field-BGM source open, requested `1009`
against loaded `1023`). The engine seeded there runs [the swap's
stages](bgm-swap.md#the-swap-takes-a-settle-and-a-read) and holds the committed track as retail's
poller does.

`kor5_p2_5_pre_raise` was saved between a select and its commit, with nothing sounding: the field
source holds `2028` open and stopped under a sub-op 9 select of `2033` (flags `0x0001`). The slot's
occupant is what the scene played before Gaza's fight. The commit closes the source whatever it
holds (`FUN_801DE840` `0x801E0264..0x801E02B8`: `FUN_800266E0`, `FUN_80026520`), so when both sides
are silent under a pending select, `track` compares the selected track.

### Genesis Tree scenes

`vozz_ozma_hatching_hover` plays `map01`'s `2000` under the word `2035`. Its arrival names
`map01`'s `P2[31]` and the flag `0x2C3` that `vozz`'s `P2[17]` cleared before the capture, so the
engine keeps `2000` too ([doors in overworld
records](bgm-swap.md#the-overworlds-story-cutscenes-are-door-records-too)).

`map01_tree_revival_cutscene` plays `2035`, kept by `vozz` `P1[7]`, under `map01`'s word `2000`. A
card-load seed has no arrival through a partition-1 record, so the scenario names that history
(`kept_bgm = 2035`); the seed starts the kept track after the entry's first slice and latches the
scene's word onto it once it sounds. Its `ambient` row is the revival's emitter on `0x22B`; the
`0x22A` one-shots `P2[31]` pushes (`36 00 80 2A 02` at `+0x152` and `+0x1AF`) ended long before
the state ([cue voices in PCSX-Redux
states](#a-pcsx-redux-state-vouches-only-for-its-looping-cues)).

Neither is a card load's music, because a save cannot be made inside either record. Across the
library's walkable states (the retail card boots among them) the seeded engine plays retail's
track on every other row.

The still corpus scores the track word alone, and reads `2035` on both `vozz` states by the script
gate. `P2[17]` cleared `0x2C3` before either capture, so the entry starts `2002`, and the resume
of the record replays the `Bgm 2035` of the entry arm that spawns it (`72 C3` at `+0x8C`, the
start at `+0x93`). The replay happens between two ticks; the corpus routes it at once, where a
session with no director would drop it as stale.

<a id="a-pcsx-redux-state-vouches-only-for-its-looping-cues"></a>

## Cue voices in PCSX-Redux states

Only looping cues are scored on a PCSX-Redux state, because its SPU records can show a one-shot as
sounding long after it ended. The records (the `spu` message's `channel` list: `on`, the `start`
and `current` pointers, the envelope) run on the host's audio clock ([envelope
channel](trace-oracle.md#the-envelope-channel-is-not-on-emulated-time)). Two states show it:

- **Fishing shore.** Over the `72` vsyncs between `minigame_fishing_retail_ready` and
  `minigame_fishing_retail_shore` the shore's cue voice on voice 20 moves `0x380` bytes through
  its sample, about five vsyncs of playback. A key-on census run from the ready state
  (`autorun_keyon_census.lua`) keys no cue voice in the `300` vsyncs after it. The shore's three
  cue voices are one-shots of `16` to `20` vsyncs, keyed before the ready state, and still `on` at
  `7FFF`.
- **`map01_tree_revival_cutscene`.** Voices 22 and 23 carry the `0x22A` that `P2[31]` pushes at
  `+0x1AF`. A census from `vozz_tree_grown` through `vozz` `P1[7]` and into `P2[31]` keys them
  `607` vsyncs before the teardown, which comes `554` vsyncs after the state. Their sample is
  `371` vsyncs long and ends without repeat, yet the state has them sounding.

### Looping samples

A sample's own end flags show whether it loops. A one-shot's ends in an end block without repeat
(flag `1`), which mutes the voice; a loop's ends in end and repeat (flag `3`). The channel reads
each counted voice's sample out of the state's sound RAM (`psx_pcsx_redux::SpuView`) and, on a
PCSX-Redux state, scores only the looping cues (`RetailAudio::cue_loop_sounds`) against the
engine's looping SFX voices over the same span (`EngineAudio::sfx_loop_voices_peak`). A state
whose cue voices are all one-shots leaves the channel unscored. On a mednafen state every sounding
voice counts.

The channel also counts records that agree on tone page, program, tone and VAB slot once
(`RetailAudio::cue_sounds`). `son_field_door_hop`'s records hold voices 22 and 23 at `7FFF`, where
one ambient part keys a `40`-vsync sample every `63` vsyncs and only one voice sounds
([settled](../../reference/re-settled-threads/audio.md#why-son_field_door_hops-records-hold-two-0x201-voices)).

### Cases

- **`garmel_zeto_defeat_pre_line`** holds a looping pair from an emitter the card load never
  spawned. Voices 19 and 20 are stager record 4 (cue `0x20C`, its record base `+0x196` at the
  part's `+0x48`), which `garmel`'s `P2[12]` installs (`34 30 03`) and which loops while flag
  `0x363` is up. `chapter2_garmel_pre_zeto` already holds it, keyed, before the fight. The part
  survives the fight, and the arm keys it again once the mode word returns to `3`: the census keys
  voices 19 and 20 at `0x80022644` on the vsync record `P2[14]` pushes `0x20F`. A card load
  replays neither `P2[12]` nor the part, so the audio seed spawns each live retail emitter whose
  record no engine part runs, at retail's position, program words and levels
  (`World::seat_missing_emitters`), and the engine's own arm keys it.
- **`map01_tree_revival_cutscene`** holds the revival's emitter (`0x22B`, voices 16 and 17) on both
  sides; its two `0x22A` voices are the stale one-shots above.
- **`conc3_ceremony_lab`** differs by the position of its gate. `P2[10]` pushes `0x204` five times
  at `+0x7C9` .. `+0x7F6`, with delays of `12`, `32`, `45`, `55` and `68` vsyncs. The fifth push
  overwrites the first slot, so the delay-`12` cue never plays. The state's ring holds `0x204` on
  two slots, with `3` and `16` vsyncs left: the delay-`55` and delay-`68` pushes, `52` vsyncs
  after the pushes. The gate is `+0x810`, the `AD` test that waits on actor `0x45`'s move, and
  retail had waited on it for about `30` vsyncs. The engine meets the gate on its first tick
  there, `18` vsyncs after its own pushes, so it is still ahead of its delay-`32` key.
- **`tower_field_walk`** holds a one-shot on voice 22 that reads as cue `0x30` (inference): the
  voice record's `+0x14` / `+0x16` / `+0x18` hold 2 / 3 / 6 and its note is 63, which is static
  row `0x30`. `tower`'s lift pads fire it as the first op of their activation arm
  (`36 00 80 30 00`), and the engine's seed sounds the same cue
  (`engine-scene-host/tests/tower_lift_pad_touch_disc.rs`).
- **The quiz picker, the fishing shore and `urudre2_rampart_flyer`** hold one-shots only and are
  unscored.
