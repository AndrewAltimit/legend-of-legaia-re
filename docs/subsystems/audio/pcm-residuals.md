# Real retail PCM: sources of timing error

Part of [audio](../audio.md): how a low score is traced to its cause, and the timing rules of the
SPU, the sequencer flush and CD clips found that way. Terms are defined on [the PCM
overview](pcm.md).

<a id="how-a-residual-gets-a-cause"></a>

## Method

A low correlation with every band's level right is a timing error, and a whole-mix number cannot
show which voice causes it. `scripts/ci/audio-note-fit.py` splits the engine's render into one
stem per note (`pcm-retail --stems`) and fits each note's own time offset and gain against the
recording by coordinate descent. The offsets are then plotted against pitch, against how many
voices the flush keyed and against the vsync grid; each of the three rules below appears as a
straight line or a clean cluster. With the three modelled, the fit's own ceiling on
`menu_status_town` reads `0.9995` against the track channel's `0.998`, with no term left in pitch
or in the flush.

<a id="the-key-ons-start"></a>

## Key-on delay

A voice's first sounding output is the seventh sample after its key-on is written. In mednafen a
key-on takes effect after the voice's sample in hand, holds the voice for four samples with
neither envelope nor counter running, plays one more at envelope `0` where both take their first
step, and reads its interpolator from the decoder's read position, whose four taps are the
stream's samples `0..=3`. The first output is therefore at sample `3 + pitch`, with real history
behind it. Every state carries the field (`Voices[n].DecodePlayDelay`, read by
`psx_mednafen::PsxSpu::voice_decoder`).

The fit shows this as an offset of `d = 4 - 3 / p` samples for a pitch ratio `p` (regression
`3.72 - 2.19 / p` over 523 notes of one recording): a fixed output delay and a lead in *source*
samples. A model that outputs at once, on a history of three zeros and sample `0`, is `10` samples
off against the next voice up on a low note, every note. It is also `-0.15` dB in level, because
two voices on one pitch interfere differently.

Port: `Voice::key_on`, `KEY_ON_START_DELAY`. The oracle's retail is an emulator's model here: no
real-console recording has been compared, the same limit as [the core's
roundings](#the-spu-core-is-mednafens-to-the-sample).

<a id="the-flushs-own-cost"></a>

## Cost of the flush

The more voices a flush writes, the later its key-ons sound: `1.15` to `1.25` samples a voice over
six recordings, with under a sample of scatter. Two voices keyed on different vsyncs are therefore
up to a dozen samples apart, and retail's chords sound later than its single notes by a fixed
amount. The count includes a voice a CC7 or CC10 re-volumed in that vsync; this
accounts for the difference between
`sebucus_overworld_resident`'s `1.48` against keyed voices alone and its `1.20`.

`FUN_80065BAC` walks the 24 voices and calls `FUN_8006C048` once for each with a flag up, and that
routine loops over all 24 mask bits inside (`0x8006C048`), so a call costs the same near `920`
cycles whatever it writes. The KON write `FUN_8006B854(1, mask)` comes after the walk. Under
PCSX-Redux (`autorun_kon_cycle_watch.lua`, `s3_rimelm_freeroam`, 900 vsyncs) the flush-to-KON gap
is `7.42 + 1.34 * n` samples for a mask of `n` voices, each row within `0.1` of a sample.

Port: `flush_key_on_lag` over the sequencer's staged-voice mask, at the recordings' `1.2`. The
routine's emulator-specific cycle cost is the one fitted number here, and the score is against
mednafen. The port does not add the `7.4`, which moves all music alike and has nothing in the port
to be measured against. A cue keys as the port's frame reaches it, outside this flush, and takes
the fixed delay alone.

Below these terms the `track` channel reads a fraction of a sample per flush, because the KON
write falls mid-sample and the fitted line is not an integer.

<a id="an-emitters-level-rides-the-scores-flush"></a>

### Emitter levels in the flush

A looping emitter adds its voices to the flush on every second vsync, which delays the score's
key-ons there. A positional emitter re-volumes its voices every part tick through `FUN_800657D0`,
which stores the pair in the voice's shadow registers and raises its flag (`0x801CE060[v] |= 3`,
`0x80065800..0x8006582C`). The flush's per-voice loop (`0x80065E0C..0x80065F34`) calls
`FUN_8006C048` for every flagged voice, the score's or not, and writes the KON after it. Under Rim
Elm's river every key-on of the score on the frame's flush therefore trails by the river's three
voices as well.

The field runs at frame step `2` (`0x1F800393`), so the writes fall on every second flush, and the
main loop that started the score decides which one. Over five recordings under the river, staging
them on every second calc from the score's first reads `0.997..0.998`, the other phase
`0.96..0.97`, and staging them on every calc changes nothing (a constant delay the alignment
absorbs). A volume-only voice costs less than a keyed one: the score's correlation peaks at
`0.80..0.90` samples a voice (`0.85` taken), and both `1.2` and `0.5` read lower.

Port: `Sequencer::stage_external_voices` and `flush_key_on_lag_with` (`FLUSH_VOLUME_VOICE_Q8`),
staged from the emitter's volume arm (`AudioDirector::drive_sfx_emitters` through
`AudioSink::stage_bgm_volume_writes`). The oracle reads the emitter parts off the state
(`pcm_retail::EmitterStaging`). Grade `disassembly` for the path, `capture` for the cost, which is
mednafen's timing model.

<a id="a-loop-jump-does-not-wait-again"></a>

<a id="a-loops-later-passes-do-not-wait-the-delta-behind-the-loop-start"></a>

## Waits at a loop jump

The event behind a Loop Start waits its delta only on the first pass of the loop. `FUN_8006139C`'s
Loop Start reads the next delta into `+0x90` first and then saves the cursor
(`0x80061410..0x80061424`), so the saved position is *past* that delta. The arm that loops for
good discards the delta at the loop end and zeroes the wait (`0x8006147C..0x80061490`).

In `music_01` that delta is usually one tick, ten tenths against a budget near `115`. A port that
waits it again plays about one event in eleven a vsync late after each jump, with the phase moving
on every pass (on `menu_status_town`, `11` of `171` flushes, every one after the score's jump).
Port: `pump_vsync`, [SEQ loop markers](../../formats/seq.md#loop-markers).

<a id="cd-xa"></a>

## CD-XA level

The port plays a CD clip at retail's sound within `-0.13` dB. Recording a state silenced, with a
one-shot sounding and the resumed SPU subtracted, gives the CD input alone (`xa` channel,
`--xa-wav`). On `battle_melee_hit_spark` it is `XA2` channel 9 from source sample `35891`, and
through the port's rate converter and cue gain that channel fits it at correlation `0.9990`, level
`-0.13` dB, residual `-27` dB, with no lag drift across the `0.25` s left of the clip. The start
has to be on the converter's six-step phase: the score repeats every six source samples, and three
off it reads `0.991` on the same audio.

The `-0.13` dB is constant across every window. It is not the CD volume, whose attenuation matrix
reads unity in the state (`DecodeVolume`). It is not mednafen's filter either: fitted against the
decoded clips on [the phase the recordings hold](voice-shouts.md#the-converters-phase), the
published rows read `0.99990` to `0.999999` with the port's gain to `0.1` percent.

On the browser page, a shout fired through the live output and read off the output node matches
that channel's sibling (`XA2` channel 14) at correlation `0.993` with no lag drift across a
second, at the mix's `0.81` of the decoded channel.

<a id="a-clips-start"></a>

## Start of a clip

A clip is heard `62` to `371` ms after its call, depending on where the drive's head is. To
measure this, a mid-cast state plays on into its module's head cue with no input. A run stepped
frame by frame (`scripts/mednafen/xa-start.py`) reads the frame the starter ran off the
drive-state word `0x8007BC20`, and the same run's recording, with the resumed SPU subtracted,
places the channel's first sample by correlation. Both are on one clock, with the state at sample
`0`.

| Head parked in | Runs | Call to first sample, less the channel's place |
|---|---|---|
| the clip's file | 14 (Orb, Juggernaut, Viguro, Swordie, Freed, Puera, Aluru, Iota, Terra, Slippery, Gilium, Palma, Horn, Jedo) | `62` or `88` ms |
| another file (`XA8`, playing `XA7`) | 4 (Zenoir, Gizam, Theeder, Nighto) | `371` ms, within a millisecond |

The channel's place is one double-speed sector per channel, `1 / 150` s, because channel `n`'s
first sector is `n` sectors into the file: Juggernaut's channel `7` and Viguro's `0` read the same
base with it taken off. Each frame's bracket is a vsync wide, and the `62` / `88` split is not
traced.

Port: `legaia_engine_audio::xa_start_delay`, with `module_head_seek` naming the parked file for a
cast's voice. A shout or a melee line takes the figure for a head in the clip's file, because the
battle selector ([`FUN_8004DA00`](voice-clips.md#streamed-cue-census-fun_8003eae4--fun_80019794))
has moved it there. These are mednafen's drive timings. PCSX-Redux models no seek at all (`54.6`
ms flat, `xa_start.csv`), and no console has been timed. The browser's output queue adds about
`55` ms on the page.

<a id="a-shout-sounds-where-the-drive-reads-it"></a>

<a id="a-shout-on-mednafens-drive-sounds-where-the-drive-reads-it"></a>

### Shouts on Mednafen's drive

On Mednafen's CD timing (`World::time_mednafen_shout`) the port starts an arts shout at the seek's
completion plus `battle_cd_drive::MEDNAFEN_CLIP_FIRST_SECTOR_CYCLES`, passed to the director with
the clip (`AudioState::battle_xa_start_cycles`, `AudioDirector::set_xa_start_cycles`). A shout's
`CdlSetloc` goes out at a known point of its pass (the commit and its `"ME"` decode, `83` hblanks
on the steal), so the seek can be timed from there ([a shout loads its own
pass](../battle-stage-camera.md)). A console's timing and PCSX-Redux's keep the figure from the
table above.

The constant was measured frame-stepped from `player_steal_skeleton_pre`
(`captures/film-retail/_w78-s3/rec`, the drive's `SeekTarget` and `DriveStatus` per vsync beside
the recording). Both shouts read `XA2` from the parked `XA1` bank, and their channels (`9`, `14`,
the stream at the gate) sound `7.24` and `9.19` vsyncs past their passes' opening. That is `1901`
and `1871` SPU samples past the seek's completion once each channel's place is off, where the read
restart from a paused drive and one sector (`1237952` and `225792` cycles, `psx/cdc.cpp`) read
`1906`. The table's figure, counted from the end of the requesting tick, puts both a vsync late
(`52.22` and `165.21` against `51.24` and `164.19`). Grade `capture`.

The constant is set against the clock the cues key on. With the cast's cues keyed on retail's own
vsyncs to the sample (the `cast_steps` run), the two shouts' mean off the frame's clock left both
`39` and `52` samples late against the plain recording and `44` and `77` against the cast-core
one. The constant is the centre of those four, `53` samples earlier.

A shout's waveform correlates only within a few samples (`0.94` at its own lag over the first
shout's opening, `0.0` nine samples off it), so a cast row shows which shouts fell near that
centre. On the plain recording the second is on its sample and the first `13` off, and
`cast_steps` reads `0.986` where the mean read `0.869`. The four differ by about Mednafen's random
seek term (`0..25000` cycles a seek, `psx/cdc.cpp`), which no state carries. Grade `capture`.

### Recordings with the score muted

Stopping the score for a cast-core recording also changes the frame times, because it takes the
sequencer's work out of every frame. Where the cast's frames are close to a step's edge the
recording then drifts:

| State | Drift of the stopped-score recording against the plain one |
|---|---|
| the steal | two vsyncs later from vsync `210` on, two vsyncs into the second shout (best lag `0.00` to `0.03` vsyncs through `3.0` s, `-2.00` from `3.5` s; [its frames](pcm-drive.md#the-steals-frames-stand-on-a-rung)) |
| Rage (`evil_medallion_rage_battle`) | `2` vsyncs early by its second second and `4` by its sixth |
| Guilty Cross | its last two cues a vsync late |

These states' cast-core recordings keep the score playing at sequence volume `0` instead
(`<label>.castcore_clock.wav`, `audio-pcm.py`'s `CAST_CORE_CLOCK_STATES`). Each open slot's
channel record `+0x58` / `+0x5A` is zeroed, which the key-on chain folds into every note. That
recording is at lag `0.00` against the plain one throughout (`4` s on the steal, `9` on Rage, the
cues on Guilty Cross). On it the steal's `cast_core` reads `0.990`, its windows at the cast's
offset `0.950`, shift `0.00`. Rage's `cast_core_steps` reads `0.9974` (tenth percentile `0.96`),
its cues retail's on retail's steps, so what its `cast` row loses is the engine's frame steps.

A summon whose duck re-volumes the score (`FUN_80067E9C`) undoes the mute, so it keeps the stopped
score: Theeder's muted recording plays its score at `+0.57` dB. Grade `capture`.

<a id="the-tempo-offset"></a>

## Vsync rate

The port's music runs `0.29 %` faster than the console's, by the same factor as its whole
simulation, so it stays locked to the game. Mednafen's vsync is `59.8261` Hz, an NTSC frame of 263
lines of 3413 video clocks at 53.693175 MHz, `737.1365` samples (a rounder `737.13` leaves `20`
samples of drift across a recording). The port's frame is a flat 60 Hz. Note for note the score is
the same. The oracle renders at the console's rate (`Sequencer::step_vsync`); the hosts stay at 60
Hz.

<a id="a-states-pass"></a>
<a id="what-the-second-pass-hunt-found-above-the-spu"></a>

## Loop passes

A track's later pass keys some notes a vsync off its first, because the tick stream's phase
against the vsync differs pass by pass. `--pass 0` stops where the state's `+0x90` wait matches to
the tenth of a tick, its own phase. `minigame_slot_machine` (its ninth pass) and
`menu_status_town` are scored there.

A state's cursor on a later pass of its score is reached through the rules for [how a score
ends](../../formats/seq.md#loop-markers): retail plays four scores once and stops, and its loop
jump does not touch voices held across a loop end. A 45-second window of a looping track does not
show that, so the seq-end watch pins it and not this oracle.

<a id="what-it-found-in-the-spu"></a>

## SPU rules

The `core` channel confirms four rules of the emulator's SPU:

- The hardware latches the repeat address at **every** block carrying the loop-start flag and not
  only at the first, which matters for a voice that re-enters a later loop start.
- The reverb's up-sampler reads its interpolated phase on the tick that steps the network. A tick
  late is a one-sample delay on every wet sample, `0.9936` on the wet signal alone.
- Rate `0x7F` holds a sustain outright, with no `-5` step every `2^20` samples.
- There is no `0x4000` pitch cap in the emulator's code.

<a id="the-spu-core-is-mednafens-to-the-sample"></a>

## SPU core comparison

The port's SPU reproduces mednafen's output sample for sample once three roundings match: the
decoder's prediction, the resampler's products and the reverb network's decomposition ([reverb
arithmetic](libspu.md#the-networks-arithmetic-decays-to-zero)).

| Step | psx-spx | mednafen and the port |
|---|---|---|
| prediction | one rounded sum, `(a*f0 + b*f1 + 32) >> 6` | each weight floored, `(a*f0 >> 6) + (b*f1 >> 6)` |
| Gaussian | four products each `>> 15` | the four products summed before one `>> 15` |

PCSX-Redux's decoder floors the two weights the same way. With all three on mednafen's form the
resumed SPU against the recording (output taken through the recorder's own `(x * 3 + 2) >> 2`)
reads, against psx-spx's forms:

| State | Residual before | after | Samples exact after |
|---|---|---|---|
| `mei_house_inside` | `-43.8` dB | `-66.8` dB | `100` % |
| `keikoku_chest_pre` | `-43.2` dB | `-73.8` dB | `100` % |
| `title_screen_new_game` | `-46.1` dB | `-78.6` dB | `100` % |

Every sample of the six seconds matches. The decoder's form alone gives `-60..-67` dB and the
Gaussian's `95..99` % exact. Three envelope and voice rules account for the rest:

- **The envelope paces on a divider.** Each tick adds the rate's increment and the level steps when the divider carries, which zeroes it, as key-on and key-off do. A phase's first step lands one period after the phase starts; stepped on its first tick, a decay that crosses into a sustain of rate `0x34` would step three samples early (`mei_house_inside`'s voices `6` and `7` leave their decay near `0.14` s). The exponential increase past `0x6000` quarters its rate as mednafen's `CalcVCDelta` does (by the step below rate `0x28`, by the divider from `0x2C`); rate `0x7C` holds a release. Port: `AdsrState::tick`.
- **A tick sounds the level it entered with.** The hardware mixes a voice and then steps its
  envelope (`RunEnvelope` after the mix); stepping first would advance every envelope by a sample.
- **A sample's end block mutes ahead of its last samples.** The decoder reads four samples ahead
  whenever fewer than eleven remain from the oldest tap, so it starts on the block after a
  non-repeating end block once the newest tap reaches index `21`. There the end flag forces the
  envelope to `0` in Release, and the block's last seven samples sound at no level. mednafen notes
  the hardware's cut is earlier still. Port: `Voice::tick`.

The resume seats the divider too (`ADSR.Divider` off the state, `AdsrState::seat_divider`), which
is harness-only. These recordings measure the emulators' forms, and no hardware capture separates
them from psx-spx's. `audio-pcm.py` ratchets the core's residual (`core_residual`) beside its
correlation, because a sample-exact core holds `1.0000` whatever changes under it.
