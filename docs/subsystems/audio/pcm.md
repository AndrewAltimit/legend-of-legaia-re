# Real retail PCM: recordings and channels

Part of [audio](../audio.md): how retail's sound is recorded, how a recording is scored against
the engine, and the result for every track.

This comparison works on the sound itself. Mednafen's output is recorded while it plays on from a
library state, and the engine's mix of the same bars is scored against it as two waveforms. The
[trace oracle](trace-oracle.md) and the [state sweep](state-sweep.md) compare registers and notes
instead. [`pcm_oracle`](../../../crates/parity/src/pcm_oracle.rs) cannot do this job: its "retail"
window is the engine's mixer seeded from a snapshot, which cannot disagree with the mixer.

The driver is `scripts/ci/audio-pcm.py`, the CLI `legaia-engine pcm-retail` and the module
[`legaia_parity::pcm_retail`](../../../crates/parity/src/pcm_retail.rs). These terms are used on
all the PCM pages:

- A **state** is a save state of the retail game from the library; a **recording** is mednafen's
  sound as it plays on from one.
- The **child** is the engine process that replays the same moment, and its **gate** is the tick
  at which its replay reaches the state.
- A **channel** is one comparison: a part of the sound, rendered one way and scored against the
  recording.
- A **seat** sets one value of the engine's replay from the state. It is **harness-only** when the
  game itself does not do it.

<a id="the-recording"></a>

## Recording

A recording starts on the state's first sample. `mednafen -autosave 1` loads a state before its
first frame, so sample 0 of `-soundrecord` is the state, and the run is deterministic in emulated
time however slowly it goes (a headless `softfb` window runs near half speed; `-nothrottle`
changes neither the bytes nor the speed). At `-sound.rate 44100` the emulator's rate converter is
close to the identity.

A resumed SPU fits the recording at correlation `1.0000`, lag `0`, level **`0.750`**, in every
band and every state tried. The factor therefore comes from the recorder and not from the console,
and the oracle divides it out (`MEDNAFEN_RECORD_GAIN`).

The WAVs are Sony-derived and stay under `captures/`. The driver reads them from `--out`
(`captures/audio-pcm`) and writes there only when it is recording (`--capture`). The engine's cast
renders, their logs and the score JSONs go to `--work` (`target/audio-pcm` by default), whose
paths it never resolves through a symlink, so an engine render cannot end up among the retail
WAVs. Each recording has a private home, disc stage and X server, so `--capture --jobs N` runs
them side by side with the same bytes, and `--jobs` scores that many states at once with the same
report.

<a id="the-numbers"></a>

## Scores

Each channel has two numbers:

- `corr` is the median, over the half-second windows the recording does not hold silent, of the
  correlation at the window's best lag.
- `level` is retail's energy over the engine's across those windows, in dB, so a positive level
  means the engine plays quieter.

A row reading `0.0` or `-0.0` dB is a level match inside the `0.005` dB rounding and not an
unscored row (`keikoku_chest_pre`, `mei_house_inside`, `minigame_baka_fighter`,
`sebucus_overworld_resident`, `title_screen_new_game` and `terra_party_battle` each score their
`88` windows, the title screen's `18`). A row the oracle cannot score reads correlation `-1`. So
does a recording whose windows are all silent, which an empty score would otherwise report as
correlation `0` at `0.0` dB.

## Core and track channels

- **`core`** tests the SPU model alone. A scratch copy of the state has the open sequence bitmap
  `_DAT_801CD2B8` zeroed, so no sequence writes a voice while the emulator plays on. `Spu` is set
  exactly to the state's SPU (decoder ring, block position, pitch counter, envelope, reverb tank
  and both resampler histories, `pcm_retail::spu_resumed_from_retail`) and renders with no
  sequencer.
- **`track`** tests the sequencer and the SPU. The engine starts the state's track and steps vsync
  by vsync until its sequencer reaches the position of the state's libsnd record: the event the
  read cursor `+0x00` waits on, with `+0x90` tenths of a tick left. From there it renders with no
  world, so a state's own cues are in the recording alone.

| State | `core` corr | `track` corr | Residual | Level (retail / engine) | Reading |
|---|---|---|---|---|---|
| `party_battle_gobu_gobu` | | `0.9998` | `-30` dB | `0.00` dB | battle theme; [the bend](port-sequencer.md) |
| `minigame_fishing` | | `0.9998` | `-32` dB | `0.00` dB | |
| `terra_party_battle` | | `0.9992` | `-27` dB | `0.00` dB | battle theme |
| `menu_status_town` | | `0.9991` | `-27` dB | `0.00` dB | the score's body, past its first pass |
| `sebucus_overworld_resident` | | `0.9990` | `-27` dB | `0.00` dB | |
| `mei_house_inside` | `1.000` | `0.9990` | `-27` dB | `0.00` dB | |
| `keikoku_chest_pre` | `1.000` | `0.9987` | `-26` dB | `0.00` dB | |
| `title_screen_new_game` | `1.000` | `0.9984` | `-23` dB | `0.02` dB | first 10 s; it then times out into the attract sequence |
| `minigame_slot_machine` | | `0.9985` | `-25` dB | `0.00` dB | |
| `minigame_baka_fighter` | | `0.9972` | `-23` dB | `0.00` dB | the note fit moves `7` of `195` flushes, all one tone (`6AC0`), by `+670` samples at pitch `0x800` and `+376` at `0x720`: not a vsync, and [the sequencer differential](differentials.md#the-keying-differential) has these keyed alike, so the fit is locking on that tone's period |
| `rimelm_wall_press_left` | | `0.936` | `-9` dB | `+0.49` dB | retail's river emitter is in the recording, which this channel does not render; the `emitter` channel does |
| `noa_levelup_field_pre` | | `0.9991` | `-28` dB | `0.00` dB | |
| `new_game_cutscene_intro_a` | | `0.9996` | `-29` dB | `0.00` dB | |
| `ending_vignette_fullscreen` | | `0.9997` | `-32` dB | `+0.01` dB | the credits theme on source 10 |
| `door_warp_town01_to_map01` | | `0.9993` | `-29` dB | `0.00` dB | |
| `keikoku_chest_open` | | `0.9988` | `-26` dB | `0.00` dB | |
| `karisto_overworld_resident` | | `0.9982` | `-24` dB | `0.00` dB | |
| `menu_status_field` | | `0.9992` | `-28` dB | `0.00` dB | |
| `name_input_ui` | | `0.9993` | `-28` dB | `0.00` dB | |
| `noa_levelup_field_post` | | `0.9994` | `-29` dB | `0.00` dB | |
| `ending_vignette_biron` | | `0.9996` | `-30` dB | `+0.01` dB | `2068` on the ending source |
| `v0_1_battle_command_menu` | | `0.9998` | `-32` dB | `0.00` dB | a fight's command menu |
| `menu_equipment_field` | | `0.9993` | `-28` dB | `0.00` dB | the field's track under the Equipment page |
| `menu_options_field` | | `0.9993` | `-29` dB | `0.00` dB | under the Options page |
| `door_warp_rim_elm_to_mei_house` | | `0.9991` | `-28` dB | `0.00` dB | across a door into a house |
| `noa_levelup_banner` | | `0.9991` | `-28` dB | `+0.02` dB | the victory theme (`2026`) under the level-up banner, its first `7` s: the script then leaves the theme, which this channel does not run. Seconds `0..4` read `0.97..0.99`, retail's release tails of two older notes that the render from the score's top does not hold |
| `v0_1_battle_loading_tetsu` | | `0.9996` | `-31` dB | `0.00` dB | the battle theme's opening bars (`2026` from event `29`) under the fight's loading screen |
| `v0_1_battle_start_tetsu` | | `0.9996` | `-32` dB | `0.00` dB | the same theme on the fight's first frame |
| `overworld_battle_bg_angle_a` | | `0.9996` | `-31` dB | `0.00` dB | a turn menu in an overworld fight |
| `enemy_ally_charm_gobu_slime` | | `0.9990` | `-27` dB | `0.00` dB | `2027` under a two-monster fight |
| `player_steal_skeleton_banner` | | `0.9993` | `-29` dB | `0.00` dB | `2027` under the steal banner |
| `rim_elm_gimard_seru_capture_after` | | `0.9955` | `-21` dB | `+0.10` dB | `2027` under the capture banner, its first `11` s; the field init's ramp takes the score from second `12` and the field's track opens at `16` |
| `keikoku_chest_preload` | | `0.9990` | `-28` dB | `0.00` dB | the overworld beside a scene entrance |
| `menu_equipment_town` | | `0.9990` | `-27` dB | `0.00` dB | the town's track under the Equipment page |
| `ending_panel_corner` | | `0.9996` | `-32` dB | `0.00` dB | the credits theme under a cornered panel |
| `ending_scene_load_gap` | | `0.9995` | `-31` dB | `0.00` dB | the same theme through the black between two vignettes |
| `zeto_call_wave_mid_cast` | | `0.9995` | `-30` dB | `+5.09` dB | the cast's CD-XA voice, which this channel does not render: `+2` to `+16` dB over the recording's first six seconds, then within `0.11` dB in every two-second window. The [`cast` channel](pcm-cast.md#the-cast-channel) renders it and is the state's ratchet; this score is kept as `place_corr` / `place_level` |

Some states are left out of the table:

- `rim_elm_zoom_intro`, `vahn_walks_out` and `minigame_dance_noa` are before their score's first
  event (cursor on event `0`, no wait), where no pass of the render is the state's.
- `minigame_muscle_dome` holds no open sequence.
- `rim_elm_gimard_seru_capture_before`, `ending_vignette_rimelm_walkaway` and
  `noa_levelup_fight_pre` read `0.99` to `1.00` second by second until their script stops or
  changes the score (`15`, `12` and `17` s in), which this channel does not run.
- `battle_gimard_tail_fire_a`, `player_steal_skeleton_pre`, `evil_medallion_rage_battle` and
  `zora_glare_petrify_pre` read `1.000` with `+0.6` to `+3.5` dB of their own cues in the
  recording.

## Emitter channel

The **`emitter`** channel (`--cue-voices`) adds the state's own cue voices to the track render,
for scenes with a looping sound such as Rim Elm's river. The voices are resumed from the state's
SPU: only the voice records owned `0x21`, here voices 16..18. A silenced recording cannot
show the emitter alone, because stopping the sequences leaves their held notes ringing beside it.

An offset scan between the two halves has its best residual at `0` in every window, so the river
is right to the sample. The emitter's voices delay the score's key-ons ([emitter levels in the
flush](pcm-residuals.md#an-emitters-level-rides-the-scores-flush)); with that in the render the
channel reads:

| State | Track | `emitter` corr | Level |
|---|---|---|---|
| `rimelm_wall_press_left` | `2016` | `0.997` | `+0.01` dB |
| `rimelm_wall_press_down` | `2016` | `0.998` | `+0.01` dB |
| `rimelm_npc_press_tetsu` | `2016` | `0.997` | `+0.01` dB |
| `v0_1_post_battle_tetsu_town` | `2016` | `0.998` | `+0.00` dB |
| `v0_1_pre_battle_tetsu` | `2016` | `0.998` | `+0.01` dB |
| `v0_1_tetsu_dialogue_accept` | `2016` | `0.998` | `+0.00` dB |

The same track reads `0.999` in `mei_house_inside` and `menu_status_town`, where no emitter
sounds. The plain track score of these states includes the river's energy (`0.78` to `0.98`,
`+0.2` to `+1.7` dB), so it shows only where the score is. The driver writes it as `place_corr` /
`place_level`, prints it under `--check` and never counts it a drop, and the state's ratchet is
its `emitter` row.

The engine's own river differs from retail's only in the position of its loop. Recorded from the
seeded `rimelm_npc_press_tetsu` (the child's mix from its still's tick,
`LEGAIA_DIAG_AUDIO_WAV_FROM_TICK`, music bus silent) and mixed over the track render, it sounds at
retail's level (`+0.04` dB) and reads `0.68`: half-second windows alternate `2` to `3.5` dB over
and under the recording with a period near `5.5` s. The river's three voices (`16..18`, pitches
`0x3AB`, `0x376`, `0x3E2`) loop one sample whose loop section is `57120` samples, `5.3` to `6.0` s
at those pitches (read off the state's SPU RAM and voice registers), so the windows show the
loop's own swell. A seed keys it at scene entry, and the state keyed it long before. The voices
themselves are retail's register for register ([measured](loading.md#positional-sound-emitters)).

The engine's whole mix of that shore also matches. `v0_1_post_battle_tetsu_town` is near the head
of its score, where a seed starts it, so the engine's own mix of the seeded state (score and river
together) can be compared with the recording over the same bars. Over `40` s every octave from
`40` Hz to `16` kHz agrees within `0.6` dB, all but one within `0.3`. The `+1.7` dB its plain
track score reads is the river.

<a id="the-cast-channel"></a>

<a id="every-track"></a>

## Every track

The library's states cover only a dozen tracks, so `scripts/ci/audio-pcm-tracks.py` makes retail
play the rest from one of those states. A scratch copy of `mei_house_inside` has its track word
`0x8007BAC8` set to the track's id, the one store a field-VM op `0x35` sub-op `1` makes. Retail's
own [swap poller](bgm-swap.md#the-swap-takes-a-settle-and-a-read) then reads the entry off the
disc, installs it and plays it. Mednafen runs on from the copy, a state is saved `150` vsyncs into
the new track, and that state is recorded and scored as a library state is (`pcm-retail --state`).
This is a report and not a gate; the recordings stay under `captures/`.

Of the bank's ids `2000..=2081`, seventy-six play this way. The others are:

| Id | Reason |
|---|---|
| `2068` | the ending's bank with no score, which only [the field init's slot-10 arm](bgm-music-01.md#the-ending-theme-two-entries-on-sound-slot-10) plays |
| `2074` | the ending's score with no bank, which the poller plays over whatever bank is resident (the report says so and scores nothing) |
| `2078..=2081` | placeholder fills that never start |

Over the first `45` s of each of the seventy-six:

| Reading | Tracks |
|---|---|
| `track` correlation `0.999` or better | `42` |
| `0.998` or better | `61` |
| lowest | `2050` `0.9911`, `2066` `0.9933`, `2060` `0.9944`, `2073` `0.9945`, `2077` `0.9959` |
| level | within `0.01` dB on every track |

No track holds a note the render lacks or keys one a vsync off. The lowest rows are the brightest
scores, and their loss is a fraction of a sample per flush: a KON write falls inside an output
sample, which is audible in a percussive score's top octave and not in a pad. [The note
fit](pcm-residuals.md#how-a-residual-gets-a-cause) (`audio-note-fit.py --state`) reads `0` flushes
a vsync off on each of `2060`, `2066`, `2073` and `2077` (`162` to `307` flushes), a per-flush
scatter of `0.5` to `0.7` samples, and `0.998` to `0.9998` with every note at its own offset.
`2050` plays once and is nearly out by the saved state, so its row is two windows.

The comparison also decides which entry a state plays when two share their opening. `2014` and
`2015` open on the same bytes, and a state on `2015` scored against `2014`'s entry reads `0.1` to
`0.6` for two seconds in every seven, the note `2015` adds. [The sweep](state-sweep.md) names the
entry that matches the sequence buffer furthest. [Sequencer differential](differentials.md#the-keying-differential) run fifteen minutes a track
(`--track all --vsyncs 54000`) reads zero in `key`, `voice`, `release` and `sound`, as its
four-minute run does.

## Played sound

The channels above record a state that stands still. `scripts/ci/played-sound-films.py` scores what a player hears while something happens: a door that swaps the track, a walk, a talk, a fight's start and end, a chest, a level-up, the pause menu, the New Game scene, the whole credits and the minigames. `scripts/mednafen/play-record.py` makes the recordings, with a pad script played into mednafen as a movie, and the engine films the same state under the same pad script. The set is `scripts/ci/film-sets/played-sound.txt`.

Each film gives seven figures:

- Within: the share of seconds whose mean difference over the frequency bands is at most `2.5` dB.
- Level: the mean level over the film, engine less retail, in dB.
- Missing: seconds in which retail sounds and the engine is `20` dB or more under it at every lag tried.
- Extra: the same with the sides exchanged.
- Steady: Within with nothing shifted, so a sound in its place and a sound half a second late differ.
- Aligned: Within on one alignment of the whole film, which may move by up to `25` seconds and pays for each move. A fight that lasts four seconds longer than retail's plays the field's track four seconds later, past the three seconds Within searches.
- Clipped: samples at the SPU's clamp, retail then engine. It is printed and not held, because retail's own mix reaches the clamp in fights and minigames.

A fight or a minigame plays by its own random draws once a button is pressed. Where a roll differs, the cue times part from the recording's, and Within is low while the level still agrees. [Fights on retail's own turns](#fights-on-retails-own-turns) tells a roll apart from a fault in the sound.

A `replay` at the end of a line plays the fight on retail's own frame steps and random words, kept in `captures/film-retail/played-sound-steps`. `map_fight` and `dome` carry it: on their own rolls most of what the two films lose is the rolls, and Within stands at `0.407` and `0.736`. On retail's turns it is `0.983` and `0.962`, and an engine with every cue at half its level drops to `0.915` and `0.830`. The other fights (`party_fight`, `gimard_capture`, `levelup`, `tetsu_fight`) run at the port's own pace, so its frame times stay covered.

The cabinet film shows how much of such a gap is the draw. The port held the opponent's install for the `26` vsyncs PCSX-Redux takes, where mednafen's drive takes `51` ([frame pacing](../minigame-baka-fighter.md#frame-pacing)), and the duel drew from a stream of its own seed. Each press then met another exchange. With the drive's own hold and the state's `rand()` word, Within goes from `0.759` to `0.983` with no change to the mixer.

A film that plays through scene loads carries `follow` at the end of its line: retail reads the disc for seconds there and the engine does not, so each second is searched about the lag of the last one that fitted. `opening` is that film. The engine stays within nine vsyncs of mednafen through all of its scene changes. `--verbose` prints the lag of every second.

The recordings are mednafen's, so the engine's field reads, voice lines and fights run on mednafen's drive (`LEGAIA_FIELD_CD_TIMING` and `LEGAIA_BATTLE_CD_TIMING`, which the script defaults to `mednafen`). `voiced_zeto` is the film of a voice line: Zeto's entrance in `garmel`, from the track swap ahead of it to the fight behind it. The line starts and ends on retail's vsync, its level and the score's behind it stand within `0.2` dB, and the score fades under the [transition into the fight](bgm-scene-entry.md#the-battle-music-timeline). `scripts/mednafen/play-words.py` logs the track word, the swap's stage, the sequence volume and the drive word of such a stretch.

A field film reads its voice clips and jingles off the disc (`LEGAIA_DISC_BIN`), as the window does.

A cue that takes a voice still sounding cuts it within one sample, and a loud one pops. Retail's recordings hold the same pops, some larger than any the engine makes, so a jump in the waveform is a fault only where retail's cue at that instant has none.

The set runs with retail's load times. `LEGAIA_DIAG_WALK_PORT_LOADS=1` with `LEGAIA_RC_PORT_PAD=1` films the field rows as the default mode plays them, with instant doors. The next track then starts earlier than in the recording, so the per-second figures of a film with a door no longer pair; listen to those for clicks and gaps.

<a id="fights-on-retails-own-turns"></a>

### Fights on retail's own turns

Three things make a filmed fight take another course than its recording:

- **The drive.** `tetsu_fight` keys the same cues in the same order on both sides. On PCSX-Redux's drive timing the port's battle entry is about `40` vsyncs shorter, so the first prompt opens in time for a button press that retail still ignores, and every later cue is one press early. On mednafen's timing the whole film agrees without any replay.
- **The turn order.** A state saved over the command menu already holds the round's initiative keys. If the highest key is a monster's, it also holds that monster's strike, because retail picks the round's first actor before the menu opens ([round loop](../battle-round-loop.md#the-two-bands-of-a-round)). The comparison seeds both from the state.
- **The rolls.** `--replay DIR` gives the engine each battle pass's frame step and `rand()` word from a recording of the same state under the same pad:

```bash
scripts/mednafen/frame-cost-film.py party_battle_gobu_gobu --pad CROSS@30+30 --frames 5200 \
    --no-gpu-model --out captures/film-retail/<set>/party_battle_gobu_gobu.csv
scripts/ci/played-sound-films.py --only party_fight --replay captures/film-retail/<set>
```

`party_fight` replayed this way agrees in every second of its `120`, within `0.05` dB of level. What the film shows on its own rolls is therefore the rolls, and not the sound.

Two passes of a round do not exist on both sides, and the replay accounts for each. Between two turns retail's action byte reads `0x5A` for the pass that deals the next fighter's action, where the port's reads `0`; its word is a `turn` line in the track. At a round's start retail's menu closes on one pass and state `0x00` deals the Auto queues on the next. The port deals them on the closing pass, one `rand()` earlier in the stream, so the replay leaves one word out. The odds are the same either way.

A film that starts from a driven battle state (`gimard_capture`, `levelup`) counts its presses from the state's instant (`LEGAIA_DIAG_CAST_SEQ_END_PRESSES`, anchor `g`), and they stop when the fight ends. The field behind a seeded fight does not hold the player where the recording does.

### One battle action

`scripts/ci/film-sets/played-battle.txt` scores fights an action at a time: Seru summons, the Ra-Seru, enemy casts, arts strings, an item, Spirit, a steal, a fight's last blow and a level-up. Each line is a saved state inside the action, and its retail side is the hands-off recording `audio-pcm.py --capture` made of it.

```bash
scripts/ci/played-sound-films.py --set scripts/ci/film-sets/played-battle.txt \
    --baseline scripts/ci/played-battle-baseline.json --jobs 6 --out target/played-battle
```

The engine plays the action on its own frame steps with a console's CD timing, as a play session does. None of the still comparison's frame-step pins are set. Three things are taken from the state: the `rand()` word, the track and the bar it stands on, since a fight a script starts keeps the field's track and a replayed one does not. The film ends where the action does. Past that the next actor's roll decides what is heard.

A row whose Steady is low and Aligned is high plays the right sounds at another time, which is a frame-pacing difference. A row low in both has a wrong or missing sound.

### Baselines

`--propose PATH` writes a candidate baseline and `--check` holds it. Until a baseline is committed, `--check` skips. The recordings are Sony-derived and stay in `captures/`.
