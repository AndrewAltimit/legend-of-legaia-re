# Real retail PCM: the recording and the channels

Part of [audio](../audio.md): how a library state is recorded, how a channel is scored and what each
channel renders.

The [trace oracle](trace-oracle.md) and the [state sweep](state-sweep.md) compare registers and notes.
This compares sound: mednafen's own output, recorded while it plays on from a library state, against the
engine's mix of the same bars, scored as numbers off the two waveforms.
[`pcm_oracle`](../../../crates/parity/src/pcm_oracle.rs) cannot do this: its "retail" window is the
engine's mixer seeded from a snapshot, which cannot disagree with the mixer. Driver
`scripts/ci/audio-pcm.py`, CLI `legaia-engine pcm-retail`, module
[`legaia_parity::pcm_retail`](../../../crates/parity/src/pcm_retail.rs).

## The recording

`mednafen -autosave 1` loads a state before its first frame, so sample 0 of `-soundrecord` is the state,
and the run is deterministic in emulated time however slowly it goes (a headless `softfb` window runs
near half speed; `-nothrottle` changes neither the bytes nor the speed). At `-sound.rate 44100` the
emulator's rate converter is close to the identity. A resumed SPU fits the recording at correlation
`1.0000`, lag `0`, level **`0.750`**, in every band and every state tried, which puts that factor in the
recorder and not in the console; the oracle divides it out (`MEDNAFEN_RECORD_GAIN`).

The WAVs are Sony-derived and stay under `captures/`. The driver reads them from `--out`
(`captures/audio-pcm`) and writes nothing there unless it is recording (`--capture`): the engine's cast
renders, their logs and the score JSONs go to `--work` (`target/audio-pcm` by default), whose paths it
never resolves through a symlink, so an engine render cannot land among the retail WAVs. Each recording
has a private home, disc stage and X server, so `--capture --jobs N` runs them side by side with the same
bytes, and `--jobs` scores that many states at once with the same report.

## The numbers

Each channel's `corr` is the median, over the half-second windows the recording does not hold silent, of
the correlation at the window's best lag; `level` is retail's energy over the engine's across those
windows, in dB, so a positive level is an engine that plays quieter. A row reading `0.0` or `-0.0` dB is
a level match inside the `0.005` dB rounding, not an unscored row (`keikoku_chest_pre`,
`mei_house_inside`, `minigame_baka_fighter`, `sebucus_overworld_resident`, `title_screen_new_game` and
`terra_party_battle` each score their `88` windows, the title screen's `18`). A row the oracle cannot
score reads correlation `-1`, and so does a recording whose windows are all silent, which an empty score
would otherwise report as correlation `0` at `0.0` dB.

**The channels.**

- **`core`: the SPU model alone.** A scratch copy of the state has the open sequence bitmap
  `_DAT_801CD2B8` zeroed, so no sequence writes a voice while the emulator plays on. `Spu` is stood
  exactly where the state's SPU stands (decoder ring, block position, pitch counter, envelope, reverb
  tank and both resampler histories, `pcm_retail::spu_resumed_from_retail`) and renders with no
  sequencer.
- **`track`: sequencer and SPU.** The engine starts the state's track and steps vsync by vsync until its
  sequencer stands where the state's libsnd record stands: the event the read cursor `+0x00` waits on,
  with `+0x90` tenths of a tick left. From there it renders with no world, so a state's own cues are
  retail's alone.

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
| `minigame_baka_fighter` | | `0.9972` | `-23` dB | `0.00` dB | the note fit moves `7` of `195` flushes, all one tone (`6AC0`), by `+670` samples at pitch `0x800` and `+376` at `0x720`: not a vsync, and [the keying differential](differentials.md#the-keying-differential) has these keyed alike, so the fit is locking on that tone's period |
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
| `zeto_call_wave_mid_cast` | | `0.9995` | `-30` dB | `+5.09` dB | the cast's CD-XA voice, which this channel does not render: `+2` to `+16` dB over the recording's first six seconds, then within `0.11` dB in every two-second window. The [`cast` channel](#the-cast-channel) renders it and is the state's ratchet; this score is kept as `place_corr` / `place_level` |

States left out of the table, each for a reason the score does not carry: `rim_elm_zoom_intro`,
`vahn_walks_out` and `minigame_dance_noa` stand before their score's first event (cursor on event `0`, no
wait), where no pass of the render is the state's; `minigame_muscle_dome` holds no open sequence.
`rim_elm_gimard_seru_capture_before`, `ending_vignette_rimelm_walkaway` and `noa_levelup_fight_pre` read
`0.99` to `1.00` second by second until their script stops or changes the score (`15`, `12` and `17` s
in), which this channel does not run. `battle_gimard_tail_fire_a`, `player_steal_skeleton_pre`,
`evil_medallion_rage_battle` and `zora_glare_petrify_pre` read `0.991` to `0.999` with `+0.6` to `+3.5`
dB of their own cues in the recording.

The `rimelm` row's residual is the emitter, and a silenced recording cannot show it alone: stopping the
sequences leaves their held notes ringing beside the emitter. The **`emitter`** channel (`--cue-voices`)
mixes the track with the state's cue voices resumed from its SPU (voice records owned `0x21`: voices
16..18 here, nothing else stood up). An offset scan between the two halves has its best residual at `0`
in every window, so the river is right to the sample. The emitter's voices delay the score's key-ons ([an
emitter's level rides the score's flush](pcm-residuals.md#an-emitters-level-rides-the-scores-flush));
with that in the render the channel reads:

| State | Track | `emitter` corr | Level |
|---|---|---|---|
| `rimelm_wall_press_left` | `2016` | `0.997` | `+0.01` dB |
| `rimelm_wall_press_down` | `2016` | `0.998` | `+0.01` dB |
| `rimelm_npc_press_tetsu` | `2016` | `0.997` | `+0.01` dB |
| `v0_1_post_battle_tetsu_town` | `2016` | `0.998` | `+0.00` dB |
| `v0_1_pre_battle_tetsu` | `2016` | `0.998` | `+0.01` dB |
| `v0_1_tetsu_dialogue_accept` | `2016` | `0.998` | `+0.00` dB |

The same track reads `0.999` in `mei_house_inside` and `menu_status_town`, where no emitter sounds. The
plain track score of these states keeps the river's energy (`0.78` to `0.98`, `+0.2` to `+1.7` dB), so it
says where the score stands and not how it sounds: the driver writes it as `place_corr` / `place_level`,
prints it under `--check` and never counts it a drop, and the state's ratchet is its `emitter` row.

The engine's own river differs from retail's only in where its loop stands. Recorded from the seeded
`rimelm_npc_press_tetsu` (the capture child's mix from its still's tick,
`LEGAIA_DIAG_AUDIO_WAV_FROM_TICK`, music bus silent) and mixed over the track render, it sounds at
retail's level (`+0.04` dB) and reads `0.68`: half-second windows alternate `2` to `3.5` dB over and
under the recording with a period near `5.5` s. The river's three voices (`16..18`, pitches `0x3AB`,
`0x376`, `0x3E2`) loop one sample whose loop section is `57120` samples, `5.3` to `6.0` s at those
pitches (read off the state's SPU RAM and voice registers), so the windows are the loop's own swell: a
seed keys it at scene entry, the state keyed it long before. The voices themselves are retail's register
for register ([measured](loading.md#positional-sound-emitters)).

Heard whole, the port's shore is retail's. `v0_1_post_battle_tetsu_town` stands near the head of its
score, where a seed starts it, so the engine's own mix of the seeded state (score and river together) can
be read against the recording over the same bars: over `40` s every octave from `40` Hz to `16` kHz
agrees within `0.6` dB, all but one within `0.3`. The `+1.7` dB its plain track score reads is the river.

<a id="the-cast-channel"></a>

<a id="every-track"></a>

## Every track

The library's mednafen states stand on a dozen tracks, so the `track` rows above hear a dozen. `scripts/ci/audio-pcm-tracks.py` makes retail play the rest from one of those states. A scratch copy of `mei_house_inside` has its track word `0x8007BAC8` set to the track's id, the one store a field-VM op `0x35` sub-op `1` makes; retail's own [swap poller](bgm-swap.md#the-swap-takes-a-settle-and-a-read) then reads the entry off the disc, installs it and plays it. mednafen runs on from the copy, a state is saved `150` vsyncs into the new track, and that state is recorded and scored as a library state is (`pcm-retail --state`). Report only; the recordings stay under `captures/`.

Of the bank's ids `2000..=2081`, seventy-six play this way. `2068` is the ending's bank with no score, which only [the field init's slot-10 arm](bgm-music-01.md#the-ending-theme-two-entries-on-sound-slot-10) plays; `2074` is the ending's score with no bank, which the poller plays over whatever bank is resident (the report says so and scores nothing); `2078..=2081` are placeholder fills and never start.

Over the first `45` s of each of the seventy-six:

| Reading | Tracks |
|---|---|
| `track` correlation `0.999` or better | `42` |
| `0.998` or better | `61` |
| lowest | `2050` `0.9911`, `2066` `0.9933`, `2060` `0.9944`, `2073` `0.9945`, `2077` `0.9959` |
| level | within `0.01` dB on every track |

No track holds a note the render lacks or keys one a vsync off. The low rows are the brightest scores, and [the note fit](pcm-residuals.md#how-a-residual-gets-a-cause) (`audio-note-fit.py --state`) reads `0` flushes a vsync off on each of `2060`, `2066`, `2073` and `2077` (`162` to `307` flushes), a per-flush scatter of `0.5` to `0.7` samples, and `0.998` to `0.9998` with every note at its own offset: the fraction of a sample a KON write stands inside its output sample, which a percussive score's top octave hears and a pad does not. `2050` plays once and is nearly out by the saved state, so its row is two windows.

The same seating settles which entry a state plays. `2014` and `2015` open on the same bytes, and a state on `2015` scored against `2014`'s entry reads `0.1` to `0.6` for two seconds in every seven, the note `2015` adds; [the sweep](state-sweep.md) names the entry the sequence buffer holds furthest. [The keying differential](differentials.md#the-keying-differential) run fifteen minutes a track (`--track all --vsyncs 54000`) reads zero in `key`, `voice`, `release` and `sound` as its four-minute run does.
