# Real retail PCM: the cast channel

Part of [audio](../audio.md): how a battle cast's sound is recorded from the engine and aligned
with retail's, the results per cast, and the casts whose frame rate differs between emulators.
Terms are defined on [the PCM overview](pcm.md).

## The cast channel

The **`cast`** channel (`--cast-wav`) scores what a cast keys after the state's instant: its CD-XA
voice, its cue ring and the victims' reaction cues. The engine itself renders them.

1. The retail comparison corpus seeds the fight into the state (its image child,
   `LEGAIA_RC_CHILD_LOG=1`).
2. The child runs again reading the disc's CD-XA, with its director on a device-less output pulled
   once a tick, one console vsync of samples a tick.
3. It records the mix from the gate on with the music bus at `0` (`LEGAIA_DIAG_AUDIO_WAV`). The
   recording stops `20` vsyncs past the action SM's Done band, where the child plays on into a
   turn retail's recording never takes.
4. That recording is mixed into the [track render](pcm.md#the-numbers) on the track's lag, at an
   offset that is fitted and reported, because the gate tick is near the state's instant and not
   on its sample.

The score is over the cast's own span. `--per-second` prints level and correlation second by
second.

<a id="the-cast-channel-seats-the-scores-held-notes"></a>

### Held notes of the score

A long note that was already sounding in the state has to continue at the state's phase. The track
render reaches the state's instant by playing the score from its top, and a note it keyed long
before can be in the same sample block as the state's voice and still be at another phase within
it. On a long looped tone that is a phase shift for as long as the note holds, and a low tone's
waveform dominates the window correlation.

The `cast` and `cast_steps` channels therefore set every sounding voice of the replay to the
state's voice of the same tone and pitch, at the track's lag
(`pcm_retail::reseat_sounding_voices`, `Voice::take_position_from`). The decoder, the pitch
counter and the envelope move; the registers and the note's owner stay the replay's, so its
note-offs still find it. Harness-only: the replay is the oracle's reconstruction of the state and
not the engine's battle.

`theeder_summon_mid_cast` is the state that needs it. It holds three voices of one pad tone (ADSR
`DFE9A7D7`, pitches `0x1A2`, `0x272`, `0x3AB`) through the whole cast. Over the first `0.4` s the
state's own SPU resumed with its sequences silenced reads `0.92` against the recording, and the
replay `0.40`, with every replay voice on the block the state's voice reads, the same bank at a
base `0xF010` bytes lower. Per octave band the two sides' levels agree within `0.5` dB while the
coherence below `250` Hz falls to `0.3`..`0.6`, which indicates a phase error. With the voices
set, Theeder's seconds `1..13` read `0.82..0.99`; every other cast row holds within `0.0005` of
its earlier score. The replay's held pad is off the state's phase because retail's score lost one
calc between keying the pad and the notes after it
([settled](../../reference/re-settled-threads/audio.md#what-keyed-theeders-held-notes-apart)).

<a id="the-cast-offset-reaches-a-frame-step"></a>

## Cast offset

The fit searches for the cast's offset within one frame step of the gate. The gate is a game-frame
boundary, and a fight on a frame step of `2` or `3` vsyncs puts the state's instant up to that far
from the nearest one. The reach is the state's frame step (`pcm_retail::fit_cast_offset`, the step
off `retail_compare_battle::frame_step`). Three casts need more than one vsync, and each holds one
shift for every second: `cort_guilty_cross_mid_cast` (step `3`) `1.89` vsyncs early,
`cort_mystic_shield_mid_cast` (step `2`) `1.45`, `gilium_summon_mid_cast` (step `2`) `1.86`.

A wider reach can also lock a voice the drive model misplaces onto a louder stretch (Zenoir's
whole-cast fit prefers `+2.4` vsyncs and scores `0.45`), so both reaches are mixed and the
better-scoring one is kept. The offset is one alignment parameter, chosen on the score, and is
printed with the reach it came from.

The fit tries every sample of the reach. A cue's waveform correlation has lobes a few samples
apart, so a coarse grid finds whichever lobe it samples. On a grid of every eighth sample
`battle_melee_hit_spark`'s `cast_core` reads `0.984`, `0.935` or `0.947` as the engine's recording
starts a sample earlier or later, where the full search reads `0.997` on each and its offset
follows the shift sample for sample. Harness-only.

<a id="the-piecewise-cast-fit"></a>

### Piecewise fit

A single offset describes only a cast whose cues all keep the same shift against retail's, so a
second fit measures each half second separately. Where the keys drift partway through, the single
offset fits the louder stretch, and a cue a vsync off its retail copy does not correlate. The row
then shows how much of the cast shares one shift and not how far off the rest is. It also depends
on the mix: where the score or the resumed SPU's held voices carry most of a window's energy, the
cue can be anywhere. On the Rage string `cast_core_corr` reads `.9928` while its cue windows,
taken alone at that offset, read `.08`; on the recording's own steps they read `.97` at the offset
and `.9974` in all.

`pcm_retail::piece_cast_score` refits each half second whose cast is not silent, within four
vsyncs of the chosen offset, on what the track leaves of the recording. A voice that waited on a
CD seek keeps its own offset, and the track is as the mix re-rendered it. Three readings are
reported beside each cast channel:

| Reading | Meaning |
|---|---|
| `piece_<channel>_at_offset` | the windows' median correlation at the cast's offset |
| `piece_<channel>_corr` | the same at each window's own shift |
| `piece_<channel>_shift` | the mean distance of that shift from the offset, in vsyncs |

`audio-pcm.py` prints them under `--check` and never counts one a drop, as with `place_` rows. The
`cast` channel's windows keep the score's residue and read noisier than `cast_core`'s. A sustained
tone's correlation repeats every period, so its shift can be found on another lobe (Megaton
Press's `cast_core` reads `3.14` vsyncs at `.026` and `.9995` on its own row).

A low `piece_cast_corr` beside a `piece_cast_core_corr` near one is the score's residue and not a
cue. The `cast` windows are what the port's render of the music leaves of the recording, about
`-30` dB of the mix, and a cue's tail is no louder. With two windows the median is the lower one:
`battle_gimard_tail_fire_b`'s second window holds its cue `28.8` dB under the mix, and reads `.50`
where the same windows without the score read `.9997`. `battle_gimard_tail_fire_a` (`.68` against
`1.0000`) and `battle_melee_hit_spark` (`.72` against `.9996`) are the same case.

| State, `cast_core` | `at_offset` | `corr` | `shift` |
|---|---:|---:|---:|
| `evil_medallion_rage_battle` | `.0840` | `.9953` | `1.40` |
| the same, `cast_core_steps` | `.9697` | `.9974` | `.38` |
| the same, [console twin](../battle-stage-camera/frame-cost-console.md#the-console-twin) | `.0357` | `.9931` | `.80` |
| `player_steal_skeleton_pre` | `.9501` | `.9901` | `.00` |
| `cort_mystic_circle_mid_cast` | `.9992` | `.9992` | `.24` |

The summons whose voice follows a CD-seek wait read `.98` to `.9998` at their offset, a shift of `.3` or
under. Harness-only. Grade `capture`.

<a id="a-landings-reaction-cue-keys-a-frame-early"></a>

<a id="a-landings-cue-and-its-reactions-cue-ring-a-frame-apart"></a>

### Landing cues and reaction cues

A homing cast's landing cue and the victim's reaction cue sound one game frame apart in retail.
The landing pass rings the record's cue (`0x49..0x4B`) and lands the hit, and the victim's
reaction clip sounds its own cue track a pass later, because the cast tick `FUN_801E09F8` runs
from the draw, after every node's tick ([the order inside the
pass](../battle-stage-camera/frame-step.md)). The port runs the cast tick at the tail of its anim
pass (`World::tick_battle_anim_pass`), and the next pass's walk sounds the reaction's first cue.

Retail's probe (`seats.csv`) has the reaction staged at `+0x1DA` on the landing vsync and
committed at `+0x1D9`, its cue cursor `+0x1F6` at `1`, on the next game frame: `3` vsyncs on
Thunder Break (`retona_viguro_v2_pre_thunder_break`: `0x56` on party seat `0`), `7` on Gaza's
Astral Wave, and the [cast-sequence](../../tooling/cast-sequence-oracle.md#the-sound-channel)
films' `0x4A` / `0x56` and `0x4A` / `0x62` pairs. Over the harvested enemy-cast films
(`<scene>_<monster>_pre_<spell>`), the landing cues `0x48..0x4B` pair a median of one tick off
retail's, all inside the six-tick tolerance. What is left follows the flight's own length: Thunder
Break's is five ticks on, behind retail's step-`4` frames at the head of `0x2D`.

On the cast films' own clock, which pairs the two sides state by state, the landing cues
(`0x48..0x4B`) never pair at offset `0`. Five in six are a game frame late in the port (median
`+3` vsyncs, `+8` on Gaza's step), while the reaction cues beside them (`0x56`, `0x5C`, `0x62`)
pair at `0` in most films. Retail rings the landing cue in the last frame of the flight state
`0x2B` and leaves it for `0x2C` on the next frame, with the reaction's commit. The port lands,
leaves the state and commits in one tick (`World::tick_homing_slots_with` into
`fold_pending_cast_target`). No cue table or key-on rule differs on any of those casts.

<a id="the-duck-names-the-states-tick"></a>

## Offset from the duck

While a summon is ramping the music down, the music level identifies the state's instant. The
applied level `DAT_8007B6EC` steps one unit a vsync, and the engine's recording writes the level
it applied each tick (`<cast>.duck`). The tick where the engine's ramp passes the state's level is
the state's instant, and the fit takes it as a third candidate (`pcm_retail::duck_anchor_tick`; a
level the ramp rests on or passes twice names none).

`zenoir_summon_mid_cast` has level `195`, which the engine passes on tick `5`: its cast fits `5.5`
vsyncs from the gate, past any frame step, and reads `0.836` to `0.998`. Its gate is a black frame
that does not change for many vsyncs, so the image corpus cannot place it closer.

That applies to a recording opened on the gate. Opened on [the state's own
pass](pcm-drive-late.md#where-a-voices-lateness-sits), Zenoir's is a tick past the duck's and fits
`0.5` vsyncs off it, and the duck's candidate is a fallback.

<a id="the-ducks-candidate-reaches-a-frame-step"></a>

### Reach of the duck candidate

The duck candidate is searched within one frame step, because it names a vsync and the cast's
instant can be a frame step off it, as off the gate. Fitted second by second against both of its
retail recordings (the full one less the track, and `.castcore`), `zenoir_summon_mid_cast`'s cast
body is `-5500` samples (`7.5` vsyncs) from the gate in seconds `2..12`, where the duck names tick
`6`, and the channel reads `0.997`, level `-0.08` dB. The gate's step reach finds the closing
reaction cues instead (seconds `13..14`, best at `-2170`) and misplaces the body.

The closing cues remain off: they fit `4.5` vsyncs later in retail than the body predicts, because
the ring cues of arm `11`'s splash key ahead of retail's ([ring cue
timing](#a-ring-cue-keys-at-its-frames-end)). Harness-only.

<a id="the-monaural-states"></a>

<a id="five-summon-states-were-saved-in-monaural"></a>

## Monaural states

Five summon states were saved with the options screen set to Monaural: `theeder`, `zenoir`,
`nighto`, `orb` and `swordie_summon_mid_cast` carry the Sound word `0x800846BC = 1` and libsnd's
mono flag `_DAT_801CE330 = 1`. Every sounding voice in them has `L == R`, the larger of the two
sides. That is the fold `FUN_80067E9C` and the key-on make after the three pan stages
(`lh v1,-0x1cd0(v1)` at `0x800682BC`, the `sltu` / `move` pair to `0x800682E8`), and `Spu::mono`
in the port.

The track render takes the flag off the state (`RetailSeqPosition::mono`), and the retail
comparison corpus passes the child the state's Sound word (`LEGAIA_SOUND_OPTION`, pinned like the
Battle Camera word). The cast recordings are byte-identical with the word set or not, because the
cue voices these casts key are centred. Only the score changes.

## Results per cast

The channel renders the score under the summon's duck, which lowers it to `75` % across the cast.
The child writes the audio level its director applied each tick beside the WAV (`<wav>.duck`). The
render walks a level from the state's own `_DAT_8007B910` one unit a vsync toward where the
engine's level is heading, halved, on the track's lag (`pcm_retail::duck_schedule`). The walk
belongs to the measurement, because the child's seed does not carry the state's level:
`zenoir_summon_mid_cast` is at `192`, mid-ramp, and seeds at `215`. On Orb the engine's applied
level tracks a frame-stepped retail one within `8` units across the ramp.

| State | `cast` corr | Level | Offset | Reading |
|---|---|---|---|---|
| `zeto_call_wave_mid_cast` | `0.9994` | `+0.01` dB | `+159` | the voice `XA11` channel `0` lands where retail's does, at the cue gain |
| `zeto_big_wave_mid_cast` | `0.987` | `-0.03` dB | `+104` | the voice alike to `5.5` s (quarter-seconds at `0.99..1.00`); from `5.75` to `7.25` s, the party's hit and its reactions, the quarters read `0.33..0.74` with the level right, and the best fit at `6.75..7.0` s puts the engine's sounds `67` ms (four vsyncs) early. No retail cue capture of the cast exists |
| `cort_mystic_shield_mid_cast` | `0.998` | `+0.00` dB | `-1070` | the cast fits `1.45` vsyncs before its gate ([a frame step](#the-cast-offset-reaches-a-frame-step)) |
| `cort_guilty_cross_mid_cast` | `0.982` | `-0.02` dB | `+83` | the capture arms on [Mednafen's cost](#guilty-cross-runs-its-capture-arms-at-mednafens-cost); the voice `XA22` channel `5` lands within `32` ms of retail's; the gate is the [arm word's pass](#the-step-track-opens-on-the-states-instant) |
| `theeder_summon_mid_cast` | `0.968` | `+0.03` dB | `+389` | the score's held pad [seated from the state](#the-cast-channel-seats-the-scores-held-notes); the cast ends with retail's, `17` s in, so the score is over those seconds alone; the band runs on its arm table; the voice on the cast's own offset; the sweep strikes all three seats, as retail's does ([cast module](../cast-module/notes-seru.md#prot-0904-theeder)) |
| `zenoir_summon_mid_cast` | `0.999` | `-0.03` dB | `-347` | opened on [the state's own pass](pcm-drive-late.md#where-a-voices-lateness-sits), where arm 3 drains its word to `0` exactly; [Monaural](#the-monaural-states); seconds `13..14` hold both struck seats' reaction cues ([settled](../../reference/re-settled-threads/audio.md#what-sounds-at-the-end-of-zenoirs-cast)), the port's a few vsyncs late on the module's frame step |
| `nighto_summon_mid_cast` | `0.988` | `-0.08` dB | `+463` | the voice past the drive's wait aligns `9.7` vsyncs earlier than the engine's, inside the seek window |
| `orb_summon_mid_cast` | `0.995` | `0.00` dB | `+608` | the voice `64` ms after retail's, at retail's gain (`0.906` against `0.905`) |
| `swordie_summon_mid_cast` | `0.997` | `+0.04` dB | `-1042` | the voice `6` ms after retail's, at retail's gain (`0.906` against `0.908`) |
| `gilium_summon_mid_cast` | `0.997` | `+0.02` dB | `-1365` | the voice `6.0` vsyncs after mednafen's, inside the seek window; the state stands inside arm 1's `CdlSetloc` ([the selector seeks](pcm-drive-late.md#the-selector-seeks-when-the-side-band-drops)) |
| `battle_gimard_tail_fire_a`, `_b` | `0.992`, `0.999` | `-0.10`, `+0.00` dB | | Tail Fire's two frames: the monster's own cues alone |
| `zora_glare_petrify_pre` | `0.948` | `-0.01` dB | | Glare from inside the capture band's seek ([seated](pcm-drive.md#the-capture-bands-seek)); the voice `XA23` channel `7` |
| `cort_evil_seru_magic_mid_cast` | `0.997` | `+0.04` dB | | Evil Seru Magic from inside the same seek; the voice `XA22` channel `6` |
| `cort_mystic_circle_mid_cast` | `0.991` | `+0.04` dB | | [the drain](pcm-drive.md#what-the-drain-does-to-the-cast-rows) |
| `gi_delilas_blazing_slash_mid_cast` | `0.996` | `-0.06` dB | | Blazing Slash from inside the capture band's seek, its offset on [the seated seek's reach](pcm-drive.md#a-seated-seek-reaches-a-step-and-a-vsync); the voice `XA20` channel `0` |
| `che_delilas_megaton_press_mid_cast` | `0.9997` | `0.00` dB | | Megaton Press, the same; channel `1` |
| `lu_delilas_plasma_strike_mid_cast` | `0.999` | `-0.02` dB | | Plasma Strike, the same; channel `2`, [read from inside the file](pcm-drive-late.md#plasma-strikes-voice-starts-inside-its-file) |
| `cort_evolved_final_crisis_mid_cast` | `0.997` | `+0.01` dB | | Final Crisis from inside its voice, `XA25`, [seated off the drive head](pcm-drive-late.md#a-voice-under-the-gate-stands-on-the-states-drive-head); the [wipe's freeze](pcm-drive-late.md#final-crisis-ends-on-a-frozen-party) |
| `cort_evolved_ultra_charge_mid_cast` | `0.994` | `0.00` dB | | two windows; retail's arm `1` frames overrun their step ([Ultra Charge's gate](pcm-drive-late.md#ultra-charges-gate-is-inside-a-long-arm)), and the voice is [seated off the drive head](pcm-drive-late.md#a-voice-under-the-gate-stands-on-the-states-drive-head) |

The channel also scores the rest of the Seru the library holds mid-cast, and Evil Medallion's
Rage. Their voice timing depends on [a gate after the
poll](pcm-drive-late.md#a-head-cue-behind-a-gate-the-detector-missed) and [the end of the
side-band hold](pcm-drive-late.md#the-side-band-hold-ends-at-the-gate), each frame-stepped against
the engine's band log (`<wav>.band`). Rage's row needs retail's random stream ([a delegated seat's
stream](../../tooling/retail-compare/battle-camera-ease.md#a-delegated-seats-stream)). On retail's
stream and target its cues are retail's, and the row's remaining difference is their timing
([Rage's string](pcm-drive.md#rages-string-sounds-retails-cues)).

Three party actions are scored the same way:

| State | `cast` corr | Level | Reading |
|---|---|---|---|
| `battle_melee_hit_spark` | `0.9990` | `-0.08` dB | a melee impact; `cast_core` `0.998` at `0.00` dB ([held cues once](pcm-cast-core.md#the-held-cues-sound-once), [the drain](pcm-drive.md#what-the-drain-does-to-the-cast-rows)) |
| `noa_levelup_fight_pre` | `0.9996` | `0.00` dB | Noa's last blow; the engine's recording ends `20` vsyncs past the Done band, before the level-up banner, and the retail cue tail is silent past `0.5` s: no cue sounds for the level-up |
| `player_steal_skeleton_pre` | `0.991` | `-0.04` dB | Vahn's arts string into the kill and the steal banner, `5.7` s of cues. On the engine's own clock every ring cue past the gate keys on retail's vsync (`25` of `25`, [the steal's frames](pcm-drive.md#the-steals-frames-stand-on-a-rung)), and the row is the one its recording's own steps read (`cast_steps`). What it keeps is the first shout, `13` samples off its recording's ([a shout on Mednafen's drive](pcm-residuals.md#a-shout-sounds-where-the-drive-reads-it)). Its shouts are `rand()` picks past the gate ([the stream at the gate](pcm-cast-core.md#the-stream-at-the-gate-is-the-states)) |

`rim_elm_gimard_seru_capture_before` is not a row: the state is partway into its action, and the
gate replays the action from its start, about thirty vsyncs before the recording opens.

<a id="the-casts-step-is-pcsx-reduxs"></a>

## Frame steps of the two emulators

The engine's battle frame step is fitted to PCSX-Redux, and these recordings are mednafen's, which
runs some casts at other steps. The engine's step carries each pass's cost into the next frame and
charges a loading CD-XA clip from the pass after its cue. Both rules come from PCSX-Redux
recordings with cue-caller logs, where Guilty Cross ramps its arm step `3` then `4` and Zenoir
`1`, `3` then `4`. Stepped frame by frame (`scripts/mednafen/drive-timeline.py`, the step byte
`0x1F800393` beside the frame counter `gp+0x480`), mednafen runs Guilty Cross's arms `1` and `2`
at `3` and arms `3` to `5` at `2` or `3`, and Zenoir's arms `5` to `12` at `2` or `3`, where the
arm tables say `4` throughout. The frames run at their step in both recordings, so the difference
is the emulator's cost and not an overrun.

The **`cast_steps`** channel runs the engine's cast on mednafen's steps, which removes both
emulators' frame costs from the score. `drive-timeline.py --steps-out` writes them as a step track
(`<label>.steps` beside the WAV), and the child takes it as the cast-sequence oracle's
`--retail-steps` does (`LEGAIA_CAST_STEP_TRACK`, `RetailStepTrack`). Harness-only; `cast` stays on
the engine's own clock.

<a id="the-step-track-opens-on-the-states-instant"></a>

### Start of a step track

A step track starts on the state's instant, where the recording's frames start, and not at the
cast's beginning. A state inside the summon sustain `0x35` names its instant by the band word: the
child arms the track on the first pass that leaves the SM in the state's `(state, arm)` with
`ctx[+0x6D8]` at or below the state's (`LEGAIA_DIAG_CAST_STEP_ARM`, read off the state by
`audio-pcm.py`).

Zenoir needs this because PROT 0908's arm 3 waits for that word to read exactly `0`
(`lh v0,0x0(s8)` / `beq v0,zero` at `0x801F6E08..0x801F6E10`), and `0x35` re-reads it after the
stager call and leaves once it is negative ([state
`0x35`](../battle-action/states-attack-magic.md#state-0x35---summon---sustain)).
`zenoir_summon_mid_cast` is in arm 3 with the word at `97`, and its eleven step-`3` frames and
thirty-two step-`2` frames drain it to `0` exactly. Armed at the cast's begin, they would be spent
from arm 3's entry at `112`; the step-`2` frames would carry the odd remainder past `0`, and the
SM would leave `0x35` for `0x36` during arm 3. Armed on the word, every arm from 4 to the module's
`0xFF` opens within `2` vsyncs of mednafen's frame-stepped run.

A `0x70` capture gated on its module's arm word names its pass the same way: the gate is met on
the pass that lands the state's word, and the recording opens the state's frame phase behind it
(`arm_word_gate` in `audio-pcm.py`). `cort_guilty_cross_mid_cast` is two vsyncs into that frame
and fits at `+83` samples; a recording opened on the pass itself runs two vsyncs ahead (arm `2` at
`57` against `55`).

<a id="a-ring-cue-keys-at-its-frames-end"></a>

### Ring cue timing

A cue pushed in a battle pass keys about a frame step later, because the frame driver drains the
ring after the frame's work
([settled](../../reference/re-settled-threads/audio.md#when-does-a-ring-cue-sound-against-the-frame-that-pushed-it)).

- On retail's steps the channel holds each battle ring batch one frame step before the director
  keys it (`LEGAIA_DIAG_CAST_RING_AT_FRAME_END`, in `AudioDirector::route_world_sfx`).
- The play hosts key on the pushing tick, with the picture they show on it.
- On Mednafen's battle timing, whose frames the engine prices on that machine's own clock, the
  `cast` rows use the engine's own drain: each batch keys where its pass's priced CPU work ends
  (`World::battle_ring_drain_vsyncs`).

| State | `cast` (the engine's steps) | `cast_steps` (mednafen's steps) |
|---|---|---|
| `cort_guilty_cross_mid_cast` | `0.982` | `0.982` |
| `zenoir_summon_mid_cast` | `0.999` | `0.999` |
| `theeder_summon_mid_cast` | `0.968` | `0.968` |
| `swordie_summon_mid_cast` | `0.997` | `0.998` |

These states are Mednafen's, and the `cast` channel's child runs Mednafen's own CD timing
(`CdTiming::Mednafen`, [emulator timing](../../tooling/emulator-timing.md#cd-response-psxcdccpp)):
Theeder, Zenoir and Swordie on the steps their recordings ran, every other arm on a console's
table. The CD response changes the arms' steps. On PCSX-Redux's, Zenoir's arms 8 to 12 run at `4`,
where Mednafen's polls take a fifth of the CPU and the recording runs them at `2`.

The remaining loss differs per cast:

- **Guilty Cross**: its step is held to Mednafen's
  ([below](#guilty-cross-runs-its-capture-arms-at-mednafens-cost)), and its `cast` reads as
  `cast_steps` does.
- **Theeder**: the loss is not the step. Mednafen runs its arms `6` to `12` at `1` or `2` against
  the table's `3` and `4`, and the score moves by `0.01` either way.
- **Zenoir**: the arms match, and the loss is the cast's sound against them. The ring cues of arm
  12 key about four vsyncs ahead of retail's, two of them the arm's own lead, and the voice is
  about two vsyncs late against the track.

Which emulator a console agrees with is [open](../../reference/open-rev-eng-threads.md).
PCSX-Redux's entry is the CPU's alone, and mednafen's adds a GPU wait on a CPU that costs less.
The GPU wait is the table's drawing, and PCSX-Redux's CD command wait is what moves Guilty Cross's
arms ([a real console's frame
cost](../battle-stage-camera/frame-cost-console.md#what-a-real-consoles-frame-costs)).

<a id="guilty-cross-runs-its-capture-arms-at-mednafens-cost"></a>

## Guilty Cross

Guilty Cross's capture arms run at different steps on the console's table and in mednafen, and the
port carries mednafen's as a separate set of costs. On the console's table arms `1` to `4` all run
at `3`. The frame-stepped recording of the state, with its WAV and key-ons taken in the same
session (`scripts/mednafen/drive-timeline.py --wav-out --keys-out`), runs:

| Arm | Step in mednafen |
|---|---|
| `1`, `2` | `3` |
| `3` | cost of step `2` (`332..335` hblanks) from its first frame |
| `4` | `2` for `27` passes, `3` after |
| `5` | `3` for `21` passes, `2` after |

The pacer's sixteen-entry ring holds the step on `3` until vsync `233` and drops it back at `371`.
Every cue of the cast keys in arm `4`, and the key-on accumulator `0x801CDB48` in the recording's
images shows each one keyed a vsync into its pass (vsyncs `314`, `362`, `383`, `488`, `500`),
where step-`3` frames key it two in (the ring drains behind the frame's work,
[`World::battle_ring_drain_vsyncs`](#a-ring-cue-keys-at-its-frames-end)).

`MEDNAFEN_CAPTURE_ARM_COST_TAILS` (`crates/engine-cast/src/cast_module_frame_step.rs`) holds those
rows, for Mednafen only. The child's band drops to `2` at vsync `232`, enters arm `4` at `312` and
returns to `3` at `368`, and `cast` reads `0.982`, as `cast_steps` does on the recording's own
steps. On the engine's own clock the five cues key at console vsyncs `313`, `361`, `382`, `487`
and `499` of its recording; the step-track run keys `314`, `362`, `384`, `486` and `498`.

### Cue timing against the voice

Retail's five cues keep the engine's spacing, each `0.9` vsync behind the engine's when both are
measured against the voice. The decoded clip (`XA22` channel `5`, fitted in gain and lag) was
subtracted from both recordings, which leaves the cues alone. They were then fitted one by one
(`0.14` s from each key) on the cast-core recording that keeps retail's frames ([the score muted,
not stopped](pcm-residuals.md#a-shout-sounds-where-the-drive-reads-it)). Retail's cues sound at
`313.9`, `361.9`, `382.9`, `487.9` and `499.9` on the voice's clock, spaced `48`, `21`, `105`,
`12`.

The stopped-score recording puts the last three a vsync later, on its own frames. The step-track
run keys the first three on the engine's spacing and the last two three vsyncs early. The last two
read `1.000` at their own shift, so pitch, envelope, level and voice are retail's. Grade
`capture`.

## Swordie

Swordie's loss is the step as well, in the kill at the end. The finish's three ring cues (`0x18`
twice, then `0x27A`, at `839`, `875` and `917` vsyncs from the state) fit `4.6` to `7.6` vsyncs
behind the recording on the engine's steps; mednafen runs arms `9` and `10` at steps `2` and `3`
(`scripts/mednafen/drive-timeline.py --steps-out`). On mednafen's timing they fit `0.6` vsyncs
behind, and the `cast_core` row reads `0.995` with a tenth percentile of `0.84` (PCSX-Redux's:
`0.989` and `0.28`).

The cast-sequence film of the same cast from the Gobu Gobu opener (PCSX-Redux) keys its own
finish's ring cues at `dt 0`, so the cues are not late against the game; the two emulators price
the arms differently, as on Guilty Cross. The remaining `0.6` vsync is `0x27A` itself, a rising
sweep whose pitch the two sides hold within `20` Hz at every quarter-second: a few milliseconds of
phase on a sweep near `7` kHz.

<a id="the-cast-core-channel"></a>
