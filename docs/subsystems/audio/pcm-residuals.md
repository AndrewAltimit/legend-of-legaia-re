# Real retail PCM: how a residual gets a cause

Part of [audio](../audio.md): key-on starts, the flush's cost, emitter levels, CD-XA clip starts, tempo offset and the SPU core.

## How a residual gets a cause

A low correlation with every band's level right is timing, and a whole-mix number cannot say whose. `scripts/ci/audio-note-fit.py` splits the engine's render into one stem per note (`pcm-retail --stems`) and fits each note's own time offset and gain against the recording by coordinate descent.
The offsets are the measurement: plotted against pitch, against how many voices the flush keyed and against the vsync grid, each of the three defects below reads as a straight line or a clean cluster. With the three modelled, the fit's own ceiling on `menu_status_town` reads `0.9995` against the track channel's `0.998`, with no term left in pitch or in the flush.

## The key-on's start

A note's offset against the fit is `d = 4 - 3 / p` samples for a pitch ratio `p` (regression `3.72 - 2.19 / p` over 523 notes of one recording): a fixed output delay and a lead in *source* samples. It is mednafen's key-on, which carries the field in every state (`Voices[n].DecodePlayDelay`, read by `psx_mednafen::PsxSpu::voice_decoder`).
A key-on takes effect after the voice's sample in hand, holds the voice for four samples with neither envelope nor counter running, plays one more at envelope `0` where both take their first step, and reads its interpolator from the decoder's read position, whose four taps are the stream's samples `0..=3`. So a voice's first sounding output is the seventh after the write, at sample `3 + pitch`, with real history behind it.
A first output at once, on a history of three zeros and sample `0`, would be `10` samples off against the next voice up on a low note, every note, and `-0.15` dB of level as well, because two voices on one pitch beat against each other differently. Port: `Voice::key_on`, `KEY_ON_START_DELAY`.
What this settles is the oracle's retail, an emulator's model: no real-console recording has been compared, the same limit as [the core's roundings](#the-spu-core-is-mednafens-to-the-sample).

## The flush's own cost

Per flush, the fitted offset is a straight line in how many voices the flush wrote registers for: `1.15` to `1.25` samples a voice over six recordings, with under a sample of scatter. The count includes a voice a CC7 or CC10 re-volumed in that vsync, which is what separates `sebucus_overworld_resident`'s `1.48` against keyed voices alone from its `1.20`.
`FUN_80065BAC` walks the 24 voices and calls `FUN_8006C048` once for each with a flag up, and that routine loops over all 24 mask bits inside (`0x8006C048`), so a call costs the same near `920` cycles whatever it writes; the KON write `FUN_8006B854(1, mask)` comes after the walk.
Under PCSX-Redux (`autorun_kon_cycle_watch.lua`, `s3_rimelm_freeroam`, 900 vsyncs) the flush-to-KON gap is `7.42 + 1.34 * n` samples for a mask of `n` voices, each row within `0.1` of a sample. So two voices keyed on different vsyncs land up to a dozen samples apart, and retail's chords sit later than its single notes by a fixed law.
Port: `flush_key_on_lag` over the sequencer's staged-voice mask, at the recordings' `1.2` (the routine's emulator-specific cycle cost is the one fitted number here, and the score is against mednafen). The port does not add the `7.4` itself: it moves all music alike against nothing the port keys it to. A cue keys as the port's frame reaches it, outside this flush, and takes the fixed delay alone.

## An emitter's level rides the score's flush

A positional emitter re-volumes its voices every part tick through `FUN_800657D0`, which stores the pair in the voice's shadow registers and raises its flag (`0x801CE060[v] |= 3`, `0x80065800..0x8006582C`); the flush's per-voice loop (`0x80065E0C..0x80065F34`) calls `FUN_8006C048` for every flagged voice, the score's or not, and writes the KON after it. So under Rim Elm's river every key-on of the score on the frame's flush trails by the river's three voices as well.
The field runs at frame step `2` (`0x1F800393`), so the writes land on every second flush, and which one is fixed by the main loop that started the score: over five recordings under the river, staging them on every second calc from the score's first reads `0.997..0.998`, the other phase `0.96..0.97`, and staging them on every calc changes nothing (a constant delay the alignment absorbs).
A volume-only voice costs less than a keyed one: the score's correlation peaks at `0.80..0.90` samples a voice (`0.85` taken), and both `1.2` and `0.5` read lower.
Port: `Sequencer::stage_external_voices` and `flush_key_on_lag_with` (`FLUSH_VOLUME_VOICE_Q8`), staged from the emitter's volume arm (`AudioDirector::drive_sfx_emitters` through `AudioSink::stage_bgm_volume_writes`); the oracle reads the emitter parts off the state (`pcm_retail::EmitterStaging`). Grade `disassembly` for the path, `capture` for the cost, which is mednafen's timing model.

<a id="a-loop-jump-does-not-wait-again"></a>

## A loop's later passes do not wait the delta behind the Loop Start

`FUN_8006139C`'s Loop Start reads the next delta into `+0x90` first and then saves the cursor (`0x80061410..0x80061424`), so the saved position is *past* that delta, and the arm that loops for good discards the delta at the loop end and zeroes the wait (`0x8006147C..0x80061490`). The event behind the marker therefore waits its delta on the first pass only.
In `music_01` that delta is usually one tick: ten tenths against a budget near `115`, so a port that waits it again lands about one event in eleven a vsync late after each jump, with the phase walking on every pass (on `menu_status_town`, `11` of `171` flushes, every one after the score's jump). Port: `pump_vsync`, [SEQ loop markers](../../formats/seq.md#loop-markers).

Below these, what the `track` channel reads is a fraction of a sample per flush: the KON write falls mid-sample, and the fitted line is not an integer.

## CD-XA

The silenced recording of a state with a one-shot sounding, the resumed SPU subtracted, is the CD input alone (`xa` channel, `--xa-wav`). On `battle_melee_hit_spark` it is `XA2` channel 9 from source sample `35891`, and through the port's rate converter and cue gain that channel fits it at correlation `0.9990`, level `-0.13` dB, residual `-27` dB, with no lag drift across the `0.25` s left of the clip.
The start has to stand on the converter's six-step phase: the score repeats every six source samples, and three off it reads `0.991` on the same audio. The `-0.13` dB is not the CD volume, whose attenuation matrix reads unity in the state (`DecodeVolume`), and it stands across every window. It is not mednafen's filter: fitted against the decoded clips on [the phase the recordings hold](voice-shouts.md#the-converters-phase), the published rows read `0.99990` to `0.999999` with the port's gain to `0.1` percent.
On the page, a shout fired through the live output and read off the output node is that channel's sibling (`XA2` channel 14) at correlation `0.993` and no lag drift across a second, at the mix's `0.81` of the decoded channel.

## A clip's start

A mid-cast state plays on into its module's head cue with no input, so a run stepped frame by frame (`scripts/mednafen/xa-start.py`) reads the frame the starter ran off the drive-state word `0x8007BC20`, and the same run's recording, with the resumed SPU subtracted, places the channel's first sample by correlation. Both are on one clock, the state being sample `0`.

| Head parked in | Runs | Call to first sample, less the channel's place |
|---|---|---|
| the clip's file | 14 (Orb, Juggernaut, Viguro, Swordie, Freed, Puera, Aluru, Iota, Terra, Slippery, Gilium, Palma, Horn, Jedo) | `62` or `88` ms |
| another file (`XA8`, playing `XA7`) | 4 (Zenoir, Gizam, Theeder, Nighto) | `371` ms, within a millisecond |

The channel's place is one double-speed sector per channel, `1 / 150` s, because channel `n`'s first sector lies `n` sectors into the file: Juggernaut's channel `7` and Viguro's `0` read the same base with it taken off. Each frame's bracket is a vsync wide, and the `62` / `88` split is not traced.
Port: `legaia_engine_audio::xa_start_delay`, with `module_head_seek` naming the parked file for a cast's voice. A shout or a melee line takes the parked figure: the battle selector ([`FUN_8004DA00`](voice-clips.md#streamed-cue-census-fun_8003eae4--fun_80019794)) has the head in that file.
These are mednafen's drive timings; PCSX-Redux models no seek at all (`54.6` ms flat, `xa_start.csv`), and no console has been timed. The browser's output queue adds about `55` ms on the page.

<a id="a-shout-sounds-where-the-drive-reads-it"></a>

## A shout on Mednafen's drive sounds where the drive reads it

An arts shout's `CdlSetloc` goes out at a known point of its pass (the commit and its `"ME"` decode, `83` hblanks on the steal), and the port times the seek from there ([a shout loads its own pass](../battle-stage-camera.md)).
Frame-stepped from `player_steal_skeleton_pre` (`captures/film-retail/_w78-s3/rec`, the drive's `SeekTarget` and `DriveStatus` per vsync beside the recording), both shouts read `XA2` from the parked `XA1` bank, and their channels (`9`, `14`, the stream at the gate) sound `7.24` and `9.19` vsyncs past their passes' opening.
That is `1901` and `1871` SPU samples past the seek's completion once each channel's place is off, where the read restart from a paused drive and one sector (`1237952` and `225792` cycles, `psx/cdc.cpp`) read `1906`. The parked figure, counted from the end of the requesting tick, puts both a vsync late (`52.22` and `165.21` against `51.24` and `164.19`).
On Mednafen's CD timing (`World::time_mednafen_shout`) a shout starts at the seek's completion plus `battle_cd_drive::MEDNAFEN_CLIP_FIRST_SECTOR_CYCLES`, handed to the director with the clip (`AudioState::battle_xa_start_cycles`, `AudioDirector::set_xa_start_cycles`). A console's timing and PCSX-Redux's keep the parked figure. Grade `capture`.

The constant stands on the clock the cues key on. With the cast's cues keyed on retail's own vsyncs to the sample (the `cast_steps` run), the two shouts' mean off the frame's clock left both `39` and `52` samples late against the plain recording and `44` and `77` against the cast-core one, so it is those four's centre, `53` samples earlier.

A shout's waveform holds its correlation only within a few samples (`0.94` at its own lag over the first shout's opening, `0.0` nine samples off it), so a cast row reads which shouts fell near the centre: on the plain recording the second lands on its sample and the first `13` off, and `cast_steps` reads `0.986` where the mean read `0.869`. The four stand apart by about Mednafen's random seek term (`0..25000` cycles a seek, `psx/cdc.cpp`), which no state carries. Grade `capture`.

The steal's stopped-score recording (`<label>.castcore.wav`) parts from its plain recording two vsyncs into the second shout: from vsync `210` on, its cues and the voice's tail sit two vsyncs later than the plain recording's (best lag `0.00` to `0.03` vsyncs through `3.0` s, `-2.00` from `3.5` s). Stopping the score takes the sequencer's work out of every frame, and the steal's frames stand on a step's edge ([its frames](pcm-drive.md#the-steals-frames-stand-on-a-rung)), so the lighter frames move.
Rage's stopped-score recording (`evil_medallion_rage_battle`) drifts the other way, `2` vsyncs early by its second second and `4` by its sixth, and Guilty Cross's keys its last two cues a vsync late.
These states' cast-core recordings keep the score playing at sequence volume `0` instead (`<label>.castcore_clock.wav`, `audio-pcm.py`'s `CAST_CORE_CLOCK_STATES`: each open slot's channel record `+0x58` / `+0x5A` zeroed, which the key-on chain folds into every note), and that recording stands at lag `0.00` against the plain one throughout (`4` s on the steal, `9` on Rage, the cues on Guilty Cross).
A summon whose duck re-volumes the score (`FUN_80067E9C`) lifts the mute, so it keeps the stopped score: Theeder's muted recording plays its score at `+0.57` dB.
On it the steal's `cast_core` reads `0.990`, its windows at the cast's offset `0.950`, shift `0.00`; Rage's `cast_core_steps` reads `0.9974` (tenth percentile `0.96`), its cues retail's on retail's steps, so what its `cast` row keeps is the engine's frame steps. Grade `capture`.

## The tempo offset

Onsets drift against mednafen at `0.29 %`: its vsync is `59.8261` Hz, an NTSC frame of 263 lines of 3413 video clocks at 53.693175 MHz, `737.1365` samples, where the drift zeroes (a rounder `737.13` leaves `20` samples of it across a recording). The port's frame is a flat 60 Hz.
Note for note the score is the same; a track reaches any bar `0.29 %` early, by the same factor the port's whole simulation runs ahead of the console, so the music stays locked to the game. The oracle renders at the console's rate (`Sequencer::step_vsync`); the hosts stay at 60 Hz.

## A state's pass

The tick stream's phase against the vsync differs pass by pass, so a track's later pass keys some notes a vsync off its first. `--pass 0` stops where the state's `+0x90` wait matches to the tenth of a tick, its own phase: `0.842` to `0.971` on `minigame_slot_machine` (its ninth pass), `0.903` to `0.931` on `menu_status_town`.

## What the second-pass hunt found above the SPU

A state's cursor on a later pass of its score is reached through [how a score really ends](../../formats/seq.md#loop-markers): retail plays four scores once and stops, and its loop jump leaves voices held across a loop end alone. A 45-second window of a looping track cannot hear that, so the capture that pins it is the seq-end watch, not this oracle.

## What it found in the SPU

With `core` as the gate, four SPU rules hold:

- the hardware latches the repeat address at **every** block carrying the loop-start flag, not the first only, which matters for a voice that re-enters a later loop start;
- the reverb's up-sampler reads its interpolated phase on the tick that steps the network (a tick late is a one-sample delay on every wet sample, `0.9936` on the wet signal alone);
- rate `0x7F` holds a sustain outright, with no `-5` step every `2^20` samples;
- there is no `0x4000` pitch cap in the emulator's code.

## The SPU core is mednafen's to the sample

Three roundings decide the core: the decoder's prediction, the resampler's products and the reverb network's decomposition ([the network's arithmetic](libspu.md#the-networks-arithmetic-decays-to-zero)).
psx-spx writes the prediction as one rounded sum, `(a*f0 + b*f1 + 32) >> 6`, and the Gaussian as four products each `>> 15`; mednafen floors each prediction weight on its own, `(a*f0 >> 6) + (b*f1 >> 6)`, and sums the four Gaussian products before one `>> 15`. PCSX-Redux's decoder floors the two weights the same way.
With all three on mednafen's form the resumed SPU against the recording (output taken through the recorder's own `(x * 3 + 2) >> 2`) reads, against psx-spx's forms:

| State | Residual before | after | Samples exact after |
|---|---|---|---|
| `mei_house_inside` | `-43.8` dB | `-66.8` dB | `100` % |
| `keikoku_chest_pre` | `-43.2` dB | `-73.8` dB | `100` % |
| `title_screen_new_game` | `-46.1` dB | `-78.6` dB | `100` % |

Every sample of the six seconds matches. The decoder's form alone gives `-60..-67` dB and the Gaussian's `95..99` % exact; three envelope and voice rules close the rest:

- **The envelope paces on a divider.** Each tick adds the rate's increment and the level steps when the divider carries, which zeroes it, as key-on and key-off do. A phase's first step lands one period after the phase starts; stepped on its first tick, a decay that crosses into a sustain of rate `0x34` would step three samples early (`mei_house_inside`'s voices `6` and `7` leave their decay near `0.14` s). The exponential increase past `0x6000` quarters its rate as mednafen's `CalcVCDelta` does (by the step below rate `0x28`, by the divider from `0x2C`); rate `0x7C` holds a release. Port: `AdsrState::tick`.
- **A tick sounds the level it entered with.** The hardware mixes a voice and then steps its envelope (`RunEnvelope` after the mix); stepping first would lead every envelope by a sample.
- **A sample's end block mutes ahead of its last samples.** The decoder reads four samples ahead whenever fewer than eleven stand from the oldest tap, so it starts on the block after a non-repeating end block once the newest tap reaches index `21`; there the end flag forces the envelope to `0` in Release, and the block's last seven samples sound at no level. mednafen notes the hardware's cut is earlier still. Port: `Voice::tick`.

The resume seats the divider too (`ADSR.Divider` off the state, `AdsrState::seat_divider`), which is harness-only. The forms are the emulators', which these recordings measure; no hardware capture separates them from psx-spx's. `audio-pcm.py` ratchets the core's residual (`core_residual`) beside its correlation, which a sample-exact core holds at `1.0000` whatever moves under it.
