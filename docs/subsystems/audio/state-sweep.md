# The audio state sweep

Part of [audio](../audio.md): what libsnd is playing in every retail library state, channel by channel.

The comparands above pair one track's notes. The sweep asks the question
before that, state by state across the whole library: is the engine playing
the **same** thing retail is? It reads libsnd's own state out of each retail
state's main RAM - so both emulators' states take part - and seeds the engine
into the state through the retail comparison corpus's seeding, with the audio
director attached over a device-less output and every settle tick running the
hosts' audio frame (`BootSession::step_audio_frame`). Driver
`scripts/ci/audio-sweep.py` (`--jobs` seeds states in parallel; the report is
the same at any count), CLI `legaia-engine audio-sweep`, module
[`legaia_parity::audio_sweep`](../../../crates/parity/src/audio_sweep.rs).

| Retail word | Reads |
|---|---|
| `_DAT_801CD2B8`, `*(0x801CD2C0 + slot * 4)` | open libsnd sequences, each record's `+0x04` score start, `+0x26` VAB id (`FUN_80062410` `0x8006244C`), `+0x58` volume, `+0x94` tempo, `+0x98` flags (`0x1` playing) |
| `0x8007051C + n * 0x10` | the sound-source records: `+0x8` open, `+0xA` the libsnd sequence `SsSeqOpen` returned (`FUN_80026410` `0x8002643C..0x80026464`); source `1` is the field BGM, `5` the battle track, `10` the ending theme |
| `0x801CDB50 + v * 0x36` | per-voice records: `+0x06` live envelope, `+0x10` owner (`0x21` the cue slot), `+0x18` VAB slot |
| `0x8007BAC8`, `0x8007BAB8` / `0x8007BA9C`, `0x8007B750` | the track word, the requested / loaded bank index (unequal while a swap is in flight), the sound flags |

A sequence's track is the `music_01` entry whose bytes carry its score and
whose VAB header matches the bank its id installed. Two ids can carry the
same score and bank (`2014` and `2015`, which `retock`'s states play under the
word `2015`); the sweep counts those as one track.

| Channel | Scores | Result |
|---|---|---|
| `track` | the field-BGM source's track (else the ending source's, else any playing track) is the engine's attached one | every walkable state |
| `playing` | that sequence is playing exactly when the engine's gate is open | every walkable state |
| `seq_vol` | its `+0x58` against the engine sequencer's volume, same track | every state on one track |
| `tempo` | its `+0x94` is a tempo its score writes, rounded as `FUN_80062410` rounds (`0x80062598..0x800625E4`) | every state on one track |
| `ambient` | the engine sounds as many SFX-bus voices as retail has cue voices ringing; on a PCSX-Redux state, looping voices only | every state with a cue voice; a PCSX-Redux state with a looping one |
| `battle_track` | the battle source's track is what `music_labels::battle_track_for_sound_set` (the rule `World::swap_to_battle_bgm` runs) picks from the state's own sound set and `DAT_8007B64B` | every battle state scored |

Battle states are not seeded - the battle half of the corpus is
`retail_compare_battle`'s - so their channel tests the rule on retail's
inputs. Seventeen are not scored, and say why: thirteen forced entries that loaded
no battle bundle (the field track plays on under sound set `0`), and four
inside the Gaza fight, whose intro zeroes the set it read (formation head
`0xA6`).

<a id="the-sweep-on-menus-and-minigames"></a>

## Menus, the front end and the minigames

A menu state is the field seed with its screen driven open
as the image corpus drives it (`pause_menu_drive`: the pause menu, a shop, the prize counter), and is
heard on the screen: the field is frozen under it, as retail's mode `0x17` swaps the field overlay out,
and the audio frame alone runs on. The screen is seated rather than pressed to, so the cue a retail
press left ringing is history it has none of, and a menu state scores no `ambient`. A state with no track
word yet stands in the front end (the title, the Continue grid and its card check), which the hosts
score with the title theme (`BootSession::start_title_bgm`); nothing seeds it as a field. A minigame
takes the image corpus's own seed (the departure's card load, the door warp, the phase's drive) and is
heard while the phase holds. A casino seat's latch (`0x4B6..0x4B8`) is its own record's, raised after
`koin1`'s entry chose the floor's `2018`, and the seed lowers it for that entry: raised, the entry's
`+0xEF..0x10C` arms park the track.

Scored this way, every pause-menu, shop and prize state plays retail's track. The fishing states found
the venue's own track ([`minigame-fishing.md`](../minigame-fishing.md)): the init stages `2017`, and the
port played the departure's. The dance's count-in states (`minigame_dance_retail_ready`, `_go_in`,
`_go_out`) hold the hall's `2055` open on the field source and stopped: the dance init stops that
source (`FUN_800266E0(0x8007052C)` at `0x801CF3FC..0x801CF404` in `FUN_801CEF54`, PROT 0980) and
raises pause bit 1 (`0x801CF320..0x801CF328`), and the song attaches on the minigame source when the
count-in clears. The port's door warp pauses the hall's track the same way
(`World::pause_for_minigame_bgm`, the script pause's sub-op `2`), where it had let it play on under
READY. The seed lowers the sign-up latch for `koin3`'s entry as it lowers a casino seat's: the
sign-up host raises `0x59B` or `0x59C` before the warp, after the entry started `2055`, and an entry
that reads one raised parks the track and spawns the contest's return record (`75 9B` / `75 9C`,
then `35 00 10 01`, at P1[0] `+0x16D..0x185`). `conc_pre_entry_card_boot`
holds the title theme at sequence volume `127`, the others at `107`: its live audio level
`_DAT_8007B910` reads `254` against the reference `_DAT_8008457C`'s `215` (every other front-end state
holds `215`), and every reader halves the level into the sequence volume. The state stands inside the
Load's result line, and [the load fades the title theme](#the-load-fades-the-title-theme) names the
writer. The sweep hears such a state under the port's own Load: `RetailAudio::card_launch` reads the
arm's hold and ramp words off the state, and the front-end seat drives the save-select session through
a Load to the same frame of its result line, storing the level that session gives each frame, so the
row reads `127` on both sides.

`kor5_p2_5_pre_raise` is the one field row whose `track` misses, and it is the seed's history, not
the port's music. Retail's field source holds `2028` open and stopped, its loaded index on the park's
(`3086`), under a sub-op `9` select of `2033` waiting for its commit (flags `0x0001`): the occupant is
what the scene played before Gaza's fight, which the field init after the fight's park left in the
slot. The seed resumes the save into `kor5`, whose entry starts `2019`, and runs `P2[5]` to the same
select of `2033`. Neither side sounds, and the commit replaces either occupant.

## The load fades the title theme

A successful Load's "Load successful." line is the card manager's
`LaunchFade` arm (sub-mode `0x16` of `FUN_801DD35C`), the arm the New Game's black runs too. While the
title's entry word `_DAT_8007BB00` is up it stores the live level every frame
(`0x801DFA00..0x801DFA58`): `(0x1000 - ramp)` clamped to `0..=0xFFF`, times `0xFF` (`sll 8`, `subu`),
over `0x1000` (`sra 12`), with `ramp` the word `0x801EF154`. The ramp stays `0` through the `0x5A`
hold and then climbs `0x100` a frame, so the title theme swells from `107` to `127` under the line and
fades out over sixteen frames before the field loads. A PCSX-Redux write watch from the Continue grid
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

A press during the hold adds `0x5A` to it, which starts the ramp on the press's frame: the line always
runs its eighteen ramp frames. The pause menu's Load runs the same arm with the word down and stores
nothing. Port: the Continue's result line is the hold and the ramp
(`save_select::COMMIT_LOAD_RESULT_FRAMES`), `ContinueScreen::music_level` is the store
(`save_select::launch_fade_music_level`), both hosts hand it to `AudioDirector::front_end_level_frame`,
which applies it one frame back as the frame driver does, and the landing rests the level
(`AudioDirector::rest_audio_level`).

The New Game's black is the same arm. The same probe from `title_menu_idle` (Up, Cross) reads the store
at `0x801DFA58` from the confirm's frame: `254` for `90` frames, the theme at `127`, then the ramp to `0`;
`LaunchGame` (sub-mode `6`) stops the title's source (`FUN_800266E0(0x8007052C)`, `0x801DFB74`) on the
launch frame, two vsyncs before master mode `2`, and the level stays `0` until the MAN loader rests it.
Nothing cuts the theme earlier. The port enters the opening scene ahead of the black, so the director
holds the opening's BGM commands for it (`AudioDirector::begin_launch_hold`, from
`BootSession::begin_new_game_launch`): the title theme plays on under `World::launch_fade`, the audio
frame stores the arm's level over it, and the frame the fade hands over stops the theme
(`AudioDirector::stop_launch_source`).

Nothing sounds under the field MAIN INIT's load either. A key-on census of the same New Game
([`autorun_keyon_census.lua`](../../../scripts/pcsx-redux/autorun_keyon_census.lua), Up, Cross from
`title_menu_idle`) reads master mode `2` at vsync `202`, the MAN loader's rest at `418`, the opening's
track word `2063` at `420`, mode `3` at `582` and the opening's first note at `595`: the track is
first heard on the field's own frames. The port's held commands wait for the same point: the first
audio frame with `World::field_init_hold` run out rests the level and runs them
(`AudioDirector::end_launch_hold`), so in the faithful mode (`skip_load_holds` off, a `380`-vsync
hold) the title's release and reverb ring out under the black and the opening's first note sounds
`15` frames past the load, and with the load skipped it follows the launch frame. Pinned by
`engine-session/tests/new_game_launch_audio_disc.rs`: `90` frames at `254`, then `239` .. `15`, `0`,
`0`, and a silent load.

The minigame seed also times the cues. With `LEGAIA_SWEEP_LISTEN_TICKS=<n>` it listens `n` ticks past
the phase whatever the phase does, records each keyed cue on the listener's tick (`cue_ticks` in the
report), and runs the arms' own audio steps both hosts run each frame (`sound_baka_announcer`,
`sound_muscle_hub`). Against a retail key-on census from the same state
(`autorun_keyon_census.lua`, `cuekey` and `xa` rows): the Baka Fighter attract card's announcer line
(`XA33` channel `15`, `118` sectors) starts `43` ticks past the engine's phase where retail's starts `41`
vsyncs into the state, and the dance's `GO!` cue `0x201` keys `69` ticks past the phase where retail
keys it `61` vsyncs in (the ring store `0x801CFBF4` a vsync before). Both phases are matched with a lead
(the cabinet's intro clock, the READY counter less the display lag), so these name an upper bound, not an
offset. The slot reels, the Muscle Dome's Welcome card and the fishing shore key nothing on either side
over `320` vsyncs.

A state reached through a door carries history a card load does not replay:
the music a sub-op 6 door kept
([a door keeps its music only behind sub-op 6](bgm-swap.md#a-door-keeps-its-music-only-behind-sub-op-6)). A manifest entry
that names its door (`arrival = { from = "kor4", door = 13 }`,
`psx_ram_image::scenarios::ScenarioArrival`) is seeded through it
instead: the card load lands in the door's scene, its entry settles,
`SceneHost::take_door_to` stands the player on the door's walk-on tile (or
installs a door record no tile spawns), and the session ticks until it holds
the captured scene. Whatever track sounds there is the engine's own door
logic. `s2_rimelm_town01` (from `opurud`, `P2[9]`), `koin6` / `koin4` (from
`kor4`, `P2[13]` / `P2[9]`) and `retockin_field_route_walk` (from `retock`,
`P2[18]`), `station_field_door_hop` (from `ropeway`, `P2[27]`) and `son_field_door_hop` (from the overworld
`map03`, `P2[13]`) are seeded this way and match retail; with the sub-op 6 latch
disabled the first three fail again (the head start replaces the kept
track), while `retockin` passes either way because its entry parks.

The credits vignettes are the same shape on a scripted chain. Their entries
park on `0x1000`, so what sounds is what the chain's earlier scenes started.
`town0e`'s `P2[6]` (the ending's walk out of Rim Elm) selects and commits
`2001` (sub-ops `9` / `0xA`), raises sub-op 6 and changes scene to `map01`,
whose entry parks: `ending_vignette_rimelm_walkaway` plays `2001` under the
word `0x1000`. `edteien`'s entry starts `2068` on the ending source, and its
`P2[0]` raises sub-op 6 and changes scene to `edbylon`, which parks:
`ending_vignette_biron` plays `2068` under the same word. Both are seeded
from the scene before (`arrival = { from = "town0e", door = 6 }`,
`arrival = { from = "edteien" }`) and match retail on every channel. The PCSX-Redux
credits states take the same arrivals where one hop reaches them (`credits_rimelm_walkaway_pcsx`,
both `credits_edbylon_*_pcsx`). The vignettes after `edbylon` are several parked scenes past
`edteien`'s start, which no one-door arrival replays, so they name the history instead
(`kept_bgm = 2068`); that the engine's own chain sounds `2068` through every one of them is
`engine-scene-host/tests/door_keep_bgm_disc.rs`'s credits-chain test.
`P2[6]` opens on a line of text at `+0x61`, which the replay pages because
`World::dialogue_owns_input` counts a modal cutscene record's box as it
counts the other channels'.

`town0d_arrival_narration` is the same shape on a cutscene. `concend`'s `P2[0]` raises sub-op 6
(`35 00 00 06`) ahead of its scene change into `town0d`, and the narration there selects `2016`
with sub-op 9 and holds the commit, so retail still plays `concend`'s `2041` under the word `2016`
(flags `0x9`: bit 0 pending, bit 3 settled). Seeded through the cutscene
(`arrival = { from = "concend", door = 0 }`), the engine's own door logic keeps `2041` too; a card
load into `town0d` starts `2016` at once. The record waits `3293` frames on its own `WaitFrames`
ops, so the replay's deadline is long enough for it.

A record's side-band request is history of the same kind. `conc3`'s entry
requests `2116` (`36 01 80 44 08`), the inn's `P2[9]` requests `2070` at `+0xCD`, and the
ceremony `P2[10]` keys its runtime rows (`0x201` .. `0x214`, category `3`) out of
`2070`'s bank until its own `2116` at its end. A card load runs the entry and not
`P2[9]`, so the resumed ceremony keyed its cues into a bank that holds none of their
programs, and nothing sounded. The seed stands the pair on the one the state holds
(`_DAT_8007BABC` / `_DAT_8007BAA0`, settled) when it resumes the gate's record, through
op `0x36` sub `1`'s own handler (`World::seat_side_band_request`); the record's own
requests on its way to the gate replace it as retail's did.

The sweep found the sub-op 9 defect: the port started a cutscene's new track
at the select where retail holds it to the commit
([`script-vm.md`](../script-vm.md#sub-op-9-selects-its-commit-starts-the-track)),
the two `chapter2_garmel` states catching retail inside that window. The
swap walk ([the swap takes a settle and a read](bgm-swap.md#the-swap-takes-a-settle-and-a-read)) settles
`kor5_post_436_organic`, captured between a commit and the install (flags
`0x19`, no field-BGM source open, requested `1009` against loaded `1023`):
the engine seeded there holds the committed track as retail's poller does.
`tower_field_walk` holds a one-shot on voice 22 that reads as cue `0x30`
(inference): the voice record's `+0x14` / `+0x16` / `+0x18` hold 2 / 3 / 6 and its note
is 63, which is static row `0x30`. `tower`'s lift pads fire it as the first op of their
activation arm (`36 00 80 30 00`), and the engine's seed sounds the same cue
(`engine-scene-host/tests/tower_lift_pad_touch_disc.rs`).

`vozz_ozma_hatching_hover` sounds `map01`'s `2000` under the word `2035`. Its arrival names
`map01`'s `P2[31]` and the flag `0x2C3` that `vozz`'s `P2[17]` cleared before the capture, so
the engine keeps `2000` too ([the overworld's story cutscenes](bgm-swap.md#the-overworlds-story-cutscenes-are-door-records-too)).
`map01_tree_revival_cutscene` sounds `2035`, kept by `vozz` `P1[7]`, under `map01`'s word
`2000`. A card-load seed has no arrival through a partition-1 beat, so the scenario names that
history (`kept_bgm = 2035`). The seed starts the kept track after the entry's first slice and
latches the scene's word onto it once it sounds. Its `ambient` row is the revival's emitter
on `0x22B`; the `0x22A` one-shots `P2[31]` pushes (`36 00 80 2A 02` at `+0x152` and `+0x1AF`)
ended long before the state ([below](#a-pcsx-redux-state-vouches-only-for-its-looping-cues)).
Neither is a card load's music: a save cannot be made inside either record, and across the
library's walkable states (the retail card boots among them) the seeded engine sounds
retail's track on every other row.

The still corpus scores the track word alone, and reads `2035` on both `vozz` states by the
script gate: `P2[17]` cleared `0x2C3` before either capture, so the entry starts `2002`, and
the resume of the record replays the `Bgm 2035` of the entry arm that spawns it
(`72 C3` at `+0x8C`, the start at `+0x93`). The replay lands between two ticks, where a
session with no director of its own would drop it as stale; the corpus routes it at once.

The engine's sequence volume is read where a state is saved: at the vblank, after the frame
body and before that vsync's `SsSeqCalc`, so the listener takes it ahead of the tick's mix.
A ramp reads one calc apart on the two sides of that order; `nilboa_delilas_family_pose`,
captured inside a [timed release's](bgm-control.md#the-timed-release-is-a-scheduled-bgm-pause) fade, reads
`83` on both, where the reading after the mix is `82`.

The channel reads a PCSX-Redux state's cue voices off libsnd's records, whose `+0x06` is that
emulator's `ENVX`, and its SPU runs on the host's audio clock
([the envelope channel is not on emulated time](trace-oracle.md#the-envelope-channel-is-not-on-emulated-time)), so a one-shot can read as still
sounding long after its sample ended. `son_field_door_hop` is the case: its records hold
voices 22 and 23 at `7FFF`, where one ambient part keys a `40`-vsync sample every `63` vsyncs
and only one voice sounds ([settled](../../reference/re-settled-threads/audio.md#why-son_field_door_hops-records-hold-two-0x201-voices)).
So the channel counts a PCSX-Redux state's records that agree on tone page, program, tone and
VAB slot once (`RetailAudio::cue_sounds`); a mednafen state brings the SPU's own envelopes and
every sounding voice counts.

## A PCSX-Redux state vouches only for its looping cues

A state's SPU channel records (the
`spu` message's `channel` list: `on`, the `start` and `current` pointers, the envelope) are the
SPU thread's, and that thread runs on the host's audio clock. Over the `72` vsyncs between
`minigame_fishing_retail_ready` and `minigame_fishing_retail_shore` the shore's cue voice on
voice 20 moves `0x380` bytes through its sample, about five vsyncs of playback, and a key-on
census run from the ready state (`autorun_keyon_census.lua`) keys no cue voice in the `300`
vsyncs after it. The shore's three cue voices are one-shots of `16` to `20` vsyncs, keyed before
the ready state, and still `on` at `7FFF`. On `map01_tree_revival_cutscene`, voices 22 and 23
carry the `0x22A` that `P2[31]` pushes at `+0x1AF`. A census from `vozz_tree_grown` through
`vozz` `P1[7]` and into `P2[31]` keys them `607` vsyncs before the teardown that lands `554`
vsyncs after the state. Their sample is `371` vsyncs long and ends without repeat. They
should have gone silent long before the state, and in the state they are still sounding. So a
current pointer is no clock, and a PCSX-Redux record of a one-shot is no evidence that it sounds
at the state's instant.

The sample's own end flags are static, though: a one-shot's ends in an end block without repeat
(flag `1`), which mutes the voice; a loop's ends in end and repeat (flag `3`). The channel reads
each counted voice's sample out of the state's sound RAM (`psx_pcsx_redux::SpuView`) and, on a
PCSX-Redux state, scores only the looping cues
(`RetailAudio::cue_loop_sounds`) against the engine's looping SFX voices over the same span
(`EngineAudio::sfx_loop_voices_peak`); a state whose cue voices are all one-shots leaves the
channel unscored. A mednafen state's envelopes are on emulated time, and every sounding voice
counts as before. Read this way:

- **`garmel_zeto_defeat_pre_line`'s looping pair is an emitter the card load never spawned.**
  Voices 19 and 20 are stager record 4 (cue `0x20C`, its record base `+0x196` at the part's
  `+0x48`), which `garmel`'s `P2[12]` installs (`34 30 03`) and which loops while flag `0x363`
  is up. `chapter2_garmel_pre_zeto` already holds it, keyed, before the fight. The part survives
  the fight, and the arm keys it again once the mode word returns to `3`: the census keys voices
  19 and 20 at `0x80022644` on the vsync record `P2[14]` pushes `0x20F`. A card load replays
  neither `P2[12]` nor the part, so the audio seed spawns each live retail emitter whose record
  no engine part runs, at retail's position, program words and levels
  (`World::seat_missing_emitters`), and the engine's own arm keys it.
- **`map01_tree_revival_cutscene`** holds the revival's emitter (`0x22B`, voices 16 and 17) on
  both sides; its two `0x22A` voices are the stale one-shots above.
- **`conc3_ceremony_lab`'s one-shot is a gate seat.** `P2[10]` pushes `0x204` five times at
  `+0x7C9` .. `+0x7F6`, with delays of `12`, `32`, `45`, `55` and `68` vsyncs. The fifth push
  overwrites the first slot, so the delay-`12` cue never plays. The state's ring holds `0x204`
  on two slots, with `3` and `16` vsyncs left: those are the delay-`55` and delay-`68` pushes,
  `52` vsyncs after the pushes. The gate is `+0x810`, the `AD` test that waits on actor `0x45`'s
  move; retail had stood on it for about `30` vsyncs. The engine meets the gate on its first
  tick there, `18` vsyncs after its own pushes, so it is still ahead of its delay-`32` key.
- **The quiz picker, the fishing shore and `urudre2_rampart_flyer`** count one-shots only and
  are unscored.
