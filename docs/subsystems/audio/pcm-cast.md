# Real retail PCM: the cast channel

Part of [audio](../audio.md): the cast channel's offsets and fits, the duck, the Monaural states and the
frame-step track.

## The cast channel

A battle state mid-cast keeps sounding what the cast keys after its instant: its CD-XA voice, its cue
ring, the victims' reaction cues. The **`cast`** channel (`--cast-wav`) renders those from the engine
itself. The retail comparison corpus seeds the fight into the state (its image child,
`LEGAIA_RC_CHILD_LOG=1`); the child is run again reading the disc's CD-XA, with its director on a
device-less output pulled once a tick, one console vsync of samples a tick, and records the mix from the
seed's gate on with the music bus at `0` (`LEGAIA_DIAG_AUDIO_WAV`, stopped `20` vsyncs past the action
SM's Done band, where the child plays on into a turn retail's recording never takes). That recording is
mixed into the [track render](pcm.md#the-numbers) on the track's lag, at an offset fitted and reported,
because the gate tick stands near the state's instant and not on its sample; the score is over the cast's
own span. `--per-second` prints level and correlation second by second.

## The cast channel seats the score's held notes

The track render reaches the state's instant by playing the score from its top, and a note it keyed long
before can stand in the block the state's voice stands in yet not at the state's phase within it. On a
long looped tone a fraction of a block is a phase shift for as long as the note holds, and a low tone's
waveform dominates the window correlation. `theeder_summon_mid_cast` holds three voices of one pad tone
(ADSR `DFE9A7D7`, pitches `0x1A2`, `0x272`, `0x3AB`) through the whole cast: over the first `0.4` s the
state's own SPU resumed with its sequences silenced reads `0.92` against the recording, and the replay
`0.40`, with every replay voice on the block the state's voice reads, the same bank at a base `0xF010`
bytes lower. Per octave band the two sides' levels agree within `0.5` dB while the coherence below `250`
Hz falls to `0.3`..`0.6`: a phase, not a level or a note.

The `cast` and `cast_steps` channels seat every sounding voice of the replay on the state's voice of the
same tone and pitch, at the track's lag (`pcm_retail::reseat_sounding_voices`,
`Voice::take_position_from`): the decoder, the pitch counter and the envelope move, while the registers
and the note's owner stay the replay's, so its note-offs still find it. Seated, Theeder's seconds `1..13`
read `0.82..0.99`; every other cast row holds within `0.0005` of its unseated score. Harness-only: the
replay is the oracle's reconstruction of the state, not the engine's battle. The replay's held pad
stands off the state's phase because retail's score lost one calc between keying the pad and the notes after
it ([settled](../../reference/re-settled-threads/audio.md#what-keyed-theeders-held-notes-apart)).

## The cast offset reaches a frame step

The gate is a game-frame boundary, and a fight on a frame step of `2` or `3` vsyncs puts the state's
instant up to that far from the nearest one. Fitted as one shift against what the track leaves of the
recording, second by second, the Cort casts sit outside a one-vsync reach and hold one shift for every
second: `cort_guilty_cross_mid_cast` (step `3`) `1.89` vsyncs early, `cort_mystic_shield_mid_cast` (step
`2`) `1.45`, `gilium_summon_mid_cast` (step `2`) `1.86`. The reach is the state's frame step
(`pcm_retail::fit_cast_offset`, the step off `retail_compare_battle::frame_step`). A wider reach can also
lock a voice the drive model misplaces onto a louder stretch (Zenoir's whole-cast fit prefers `+2.4`
vsyncs and scores `0.45`), so both reaches are mixed and the better-scoring one is kept: one alignment
parameter, chosen on the score, and printed with the reach it came from.

The fit tries every sample of the reach. A cue's waveform correlation has lobes a few samples apart, so a
coarse grid lands on whichever lobe it samples: on a grid of every eighth sample
`battle_melee_hit_spark`'s `cast_core` reads `0.984`, `0.935` or `0.947` as the engine's recording starts
a sample earlier or later, where the full search reads `0.997` on each and its offset follows the shift
sample for sample. Harness-only.

## The piecewise cast fit

One offset holds a cast whose keys keep one shift against retail's. A cast whose keys drift partway
through fits that offset to its louder stretch, and a cue a vsync off its retail copy does not correlate,
so the row reads how much of the cast sits at one shift, not how far the rest is off. It also reads the
mix: where the score or the resumed SPU's held voices carry most of a window's energy, the cue can sit
anywhere. On the Rage string `cast_core_corr` reads `.9928` while its cue windows, taken alone at that
offset, read `.08`; on the recording's own steps they read `.97` at the offset and `.9974` in all.

`pcm_retail::piece_cast_score` refits each half second whose cast is not silent within four vsyncs of the
chosen offset (a CD-seek wait's voice on its own offset, the track as the mix re-rendered it), on what
the track leaves of the recording, and reports three readings beside each cast channel:
`piece_<channel>_at_offset` (the windows' median correlation at the cast's offset),
`piece_<channel>_corr` (at each window's own shift) and `piece_<channel>_shift` (the mean distance of
that shift from the offset, in vsyncs). `audio-pcm.py` prints them under `--check` and never counts one a
drop, as with `place_` rows. The `cast` channel's windows keep the score's residue and read noisier than
`cast_core`'s, and a sustained tone's correlation repeats every period, so its shift can land on another
lobe (Megaton Press's `cast_core` reads `3.14` vsyncs at `.026` and `.9995` on its own row).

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

## A landing's cue and its reaction's cue ring a frame apart

Under a homing cast the landing pass rings the record's cue (`0x49..0x4B`) and lands the hit, and the
victim's reaction clip sounds its own cue track (Thunder Break on `retona_viguro_v2_pre_thunder_break`:
`0x56` on party seat `0`). Retail's probe (`seats.csv`) has the reaction staged at `+0x1DA` on the
landing vsync and committed at `+0x1D9`, its cue cursor `+0x1F6` at `1`, on the next game frame: `3`
vsyncs on Thunder Break, `7` on Gaza's Astral Wave, the
[cast-sequence](../../tooling/cast-sequence-oracle.md#the-sound-channel) films' `0x4A` / `0x56` and
`0x4A` / `0x62` pairs. The cause is the battle frame order: the cast tick `FUN_801E09F8` runs from the
draw, after every node's tick, so the victim's node commits the reaction a pass later ([the order inside
the pass](../battle-stage-camera/frame-step.md)). The port runs the cast tick at the tail of its anim
pass (`World::tick_battle_anim_pass`), and the next pass's walk sounds the reaction's first cue. Over the
harvested enemy-cast films (`<scene>_<monster>_pre_<spell>`), the landing cues `0x48..0x4B` pair a median
of one tick off retail's on that order, all inside the six-tick tolerance. What is left follows the
flight's own length: Thunder Break's lands five ticks on, behind retail's step-`4` frames at the head of
`0x2D`.

The cast films' cue channel reads the same order from the other side. Its clock pairs the two sides state
by state, and on it the landing cues (`0x48..0x4B`) never pair at offset `0`: five in six sit a game
frame late in the port (median `+3` vsyncs, `+8` on Gaza's step), while the reaction cues beside them
(`0x56`, `0x5C`, `0x62`) pair at `0` in most films. Retail rings the landing cue in the last frame of the
flight state `0x2B` and leaves it for `0x2C` on the next frame, with the reaction's commit; the port
lands, leaves the state and commits in one tick (`World::tick_homing_slots_with` into
`fold_pending_cast_target`). No cue table or key-on rule differs on any of those casts.

## The duck names the state's tick

A state taken while the summon duck ramps carries its own instant on the engine's clock: the applied
level `DAT_8007B6EC` steps one unit a vsync, and the engine's recording writes the level it applied each
tick (`<cast>.duck`). The tick where the engine's ramp passes the state's level is the state's instant,
and the fit takes a third candidate, one vsync either side of it (`pcm_retail::duck_anchor_tick`; a level
the ramp rests on or passes twice names none). `zenoir_summon_mid_cast` stands at `195`, which the engine
passes on tick `5`: its cast fits `5.5` vsyncs from the gate, past any frame step, and reads `0.836` to
`0.998`. Its gate is a black frame, which holds still for many vsyncs, so the image corpus cannot place
it closer.

That is the fit for a recording opened on the gate. Opened on [the state's own
pass](pcm-drive-late.md#where-a-voices-lateness-sits), Zenoir's stands a tick past the duck's and fits
`0.5` vsyncs off it, and the duck's candidate is a fallback.

## The duck's candidate reaches a frame step

The duck names a vsync, and the cast's instant can stand a frame step off it, as off the gate, so the
duck candidate's reach is the state's frame step. Fitted second by second against both of its retail
recordings (the full one less the track, and `.castcore`), `zenoir_summon_mid_cast`'s cast body lands
`-5500` samples (`7.5` vsyncs) from the gate in seconds `2..12`, where the duck names tick `6`; the
channel reads `0.997`, level `-0.08` dB. The gate's step reach instead locks the closing reaction cues
(seconds `13..14`, best at `-2170`) and misplaces the body. Harness-only. What the fit leaves is the
closing cues: they fit `4.5` vsyncs later in retail than the body predicts, the ring cues of arm `11`'s
splash keying ahead of retail's ([a ring cue keys at its frame's
end](#a-ring-cue-keys-at-its-frames-end)).

<a id="the-monaural-states"></a>

## Five summon states were saved in Monaural

`theeder`, `zenoir`, `nighto`, `orb` and `swordie_summon_mid_cast` carry the options screen's Sound word
`0x800846BC = 1` and libsnd's mono flag `_DAT_801CE330 = 1`, and every sounding voice in them has `L ==
R`, the larger of the two sides. That is the fold `FUN_80067E9C` and the key-on make after the three pan
stages (`lh v1,-0x1cd0(v1)` at `0x800682BC`, the `sltu` / `move` pair to `0x800682E8`), and `Spu::mono`
is the port's. The track render takes the flag off the state (`RetailSeqPosition::mono`), and the retail
comparison corpus hands the child the state's Sound word (`LEGAIA_SOUND_OPTION`, pinned like the Battle
Camera word). The cast recordings are byte-identical with the word set or not: the cue voices these casts
key are centred, so only the score moves.

A summon ducks the score to `75` % across the cast, and the track render plays the state's own sequence
volume, so the channel renders the score under a duck as well: the child writes the audio level its
director applied each tick beside the WAV (`<wav>.duck`), and the render walks a level from the state's
own `_DAT_8007B910` one unit a vsync toward where the engine's level is heading, halved, on the track's
lag (`pcm_retail::duck_schedule`). The walk is the measurement's, not the engine's: the child's seed does
not carry the state's level (`zenoir_summon_mid_cast` stands at `192`, mid-ramp, and seeds at `215`), so
the score is rendered as retail's ramp would carry it from where the state stands. On Orb the engine's
applied level tracks a frame-stepped retail one within `8` units across the ramp.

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
| `cort_evolved_final_crisis_mid_cast` | `0.997` | `+0.01` dB | | Final Crisis from inside its voice, `XA25`, [seated off the drive head](pcm-drive-late.md#a-voice-under-the-gate-stands-on-the-states-drive-head); the [wipe's freeze](pcm-drive.md#final-crisis-ends-on-a-frozen-party) |
| `cort_evolved_ultra_charge_mid_cast` | `0.994` | `0.00` dB | | two windows; retail's arm `1` frames overrun their step ([Ultra Charge's gate](pcm-drive-late.md#ultra-charges-gate-is-inside-a-long-arm)), and the voice is [seated off the drive head](pcm-drive-late.md#a-voice-under-the-gate-stands-on-the-states-drive-head) |

The channel also scores the rest of the Seru the library holds mid-cast, and Evil Medallion's Rage. Their
voice timing rests on [a gate after the
poll](pcm-drive-late.md#a-head-cue-behind-a-gate-the-detector-missed) and [the hold ends at the
gate](pcm-drive-late.md#the-side-band-hold-ends-at-the-gate), each frame-stepped against the engine's
band log (`<wav>.band`). Rage's row needs retail's stream ([a delegated seat's
stream](../../tooling/retail-compare/battle-camera-ease.md#a-delegated-seats-stream)): on retail's stream
and target its cues are retail's, and what the row keeps is their time ([Rage's
string](pcm-drive.md#rages-string-sounds-retails-cues)).

Three party actions stand beside the casts, so a strike's sound is scored as a cast's is:

| State | `cast` corr | Level | Reading |
|---|---|---|---|
| `battle_melee_hit_spark` | `0.9990` | `-0.08` dB | a melee impact; `cast_core` `0.998` at `0.00` dB ([held cues once](pcm-cast-core.md#the-held-cues-sound-once), [the drain](pcm-drive.md#what-the-drain-does-to-the-cast-rows)) |
| `noa_levelup_fight_pre` | `0.9996` | `0.00` dB | Noa's last blow; the engine's recording ends `20` vsyncs past the Done band, before the level-up banner, and the retail cue tail is silent past `0.5` s: no cue sounds for the level-up |
| `player_steal_skeleton_pre` | `0.991` | `-0.04` dB | Vahn's arts string into the kill and the steal banner, `5.7` s of cues. On the engine's own clock every ring cue past the gate keys on retail's vsync (`25` of `25`, [the steal's frames](pcm-drive.md#the-steals-frames-stand-on-a-rung)), and the row is the one its recording's own steps read (`cast_steps`). What it keeps is the first shout, `13` samples off its recording's ([a shout on Mednafen's drive](pcm-residuals.md#a-shout-sounds-where-the-drive-reads-it)). Its shouts are `rand()` picks past the gate ([the stream at the gate](pcm-cast-core.md#the-stream-at-the-gate-is-the-states)) |

`rim_elm_gimard_seru_capture_before` is not a row: the state stands partway into its action, and the gate
replays the action from its start, about thirty vsyncs before the recording opens.

## The cast's step is PCSX-Redux's

The battle frame step carries each pass's cost into the next frame and charges a loading CD-XA clip from
the pass after its cue, both fitted to PCSX-Redux recordings with cue-caller logs, where Guilty Cross
ramps its arm step `3` then `4` and Zenoir `1`, `3` then `4`. These recordings are mednafen's, which
prices those arms at other steps. Stepped frame by frame (`scripts/mednafen/drive-timeline.py`, the step
byte `0x1F800393` beside the frame counter `gp+0x480`), mednafen runs Guilty Cross's arms `1` and `2` at
`3` and arms `3` to `5` at `2` or `3`, and Zenoir's arms `5` to `12` at `2` or `3`, where the arm tables
say `4` throughout. The frames run at their step in both recordings, so this is the emulator's cost, not
an overrun.

The **`cast_steps`** channel runs the engine's cast on those steps: `drive-timeline.py --steps-out`
writes them as a step track (`<label>.steps` beside the WAV), and the child takes it as the cast-sequence
oracle's `--retail-steps` does (`LEGAIA_CAST_STEP_TRACK`, `RetailStepTrack`). It is harness-only and
scores the cast's sound with the two emulators' frame costs taken out; `cast` stays the engine's own
clock.

## The step track opens on the state's instant

The recording's frames start at the state, so the track must start there too, not at the cast's begin,
where the child's replay of the cast's opening would spend them. A state inside the summon sustain `0x35`
names its instant by the band word: the child arms the track on the first pass that leaves the SM in the
state's `(state, arm)` with `ctx[+0x6D8]` at or below the state's (`LEGAIA_DIAG_CAST_STEP_ARM`, read off
the state by `audio-pcm.py`). On Zenoir it matters because PROT 0908's arm 3 waits for that word to read
exactly `0` (`lh v0,0x0(s8)` / `beq v0,zero` at `0x801F6E08..0x801F6E10`), and `0x35` re-reads it after
the stager call and leaves once it is negative ([state
`0x35`](../battle-action/states-attack-magic.md#state-0x35---summon---sustain)). `zenoir_summon_mid_cast` stands in arm 3
with the word at `97`, and its eleven step-`3` frames and thirty-two step-`2` frames drain it to `0`
exactly. Armed at the cast's begin, they would be spent from arm 3's entry at `112`, the step-`2` frames
carrying the odd remainder past `0` and the SM leaving `0x35` for `0x36` during arm 3. Armed on the word,
every arm from 4 to the module's `0xFF` lands within `2` vsyncs of mednafen's frame-stepped run.

A `0x70` capture gated on its module's arm word names its pass the same way: the gate is met on the pass
that lands the state's word, and the recording opens the state's frame phase behind it (`arm_word_gate`
in `audio-pcm.py`). `cort_guilty_cross_mid_cast` stands two vsyncs into that frame and fits at `+83`
samples; a recording opened on the pass itself runs two vsyncs ahead (arm `2` at `57` against `55`).

## A ring cue keys at its frame's end

On retail's steps the channel also holds each battle ring batch one frame step before the director keys
it (`LEGAIA_DIAG_CAST_RING_AT_FRAME_END`, in `AudioDirector::route_world_sfx`): the frame driver drains
the ring after the frame's work, so a cue keys a frame step after the pass that pushed it
([settled](../../reference/re-settled-threads/audio.md#when-does-a-ring-cue-sound-against-the-frame-that-pushed-it)).
The play hosts key on the pushing tick, with the picture they show on it. On Mednafen's battle timing,
whose frames the engine prices on that machine's own clock, the `cast` rows hear the engine's own drain:
each batch keys where its pass's priced CPU work ends (`World::battle_ring_drain_vsyncs`).

| State | `cast` (the engine's steps) | `cast_steps` (mednafen's steps) |
|---|---|---|
| `cort_guilty_cross_mid_cast` | `0.982` | `0.982` |
| `zenoir_summon_mid_cast` | `0.999` | `0.999` |
| `theeder_summon_mid_cast` | `0.968` | `0.968` |
| `swordie_summon_mid_cast` | `0.997` | `0.998` |

These states are Mednafen's, and the `cast` channel's child runs Mednafen's own CD timing
(`CdTiming::Mednafen`, [emulator timing](../../tooling/emulator-timing.md#cd-response-psxcdccpp)):
Theeder, Zenoir and Swordie on the steps their recordings ran, every other arm on a console's table. The
CD response moves the arms: on PCSX-Redux's, Zenoir's arms 8 to 12 run at `4`, where Mednafen's polls
take a fifth of the CPU and the recording runs them at `2`.

Guilty Cross's step is held to Mednafen's ([below](#guilty-cross-runs-its-capture-arms-at-mednafens-cost)), and its `cast` reads as `cast_steps` does. Theeder's loss is not the step: mednafen runs its arms `6` to `12` at `1` or `2`
against the table's `3` and `4`, and the score moves by `0.01` either way. Zenoir's arms match, and what
its row keeps is the cast's sound against them: the ring cues of arm 12 key about four vsyncs ahead of
retail's, two of them the arm's own lead, and the voice sits about two vsyncs late against the track.
Which emulator a console agrees with is [open](../../reference/open-rev-eng-threads.md): PCSX-Redux's
entry is the CPU's alone, and mednafen's adds a GPU wait on a CPU that costs less. The GPU wait is the
table's drawing, and what moves Guilty Cross's arms is PCSX-Redux's CD command wait ([a real console's
frame cost](../battle-stage-camera/frame-cost-console.md#what-a-real-consoles-frame-costs)).

## Guilty Cross runs its capture arms at Mednafen's cost

On the console's table Guilty Cross's capture arms `1` to `4` all run at `3`. The frame-stepped recording
of the state, its WAV and its key-ons taken in the same session (`scripts/mednafen/drive-timeline.py
--wav-out --keys-out`), runs arms `1` and `2` at `3`, but arm `3`'s frames cost rung `2` (`332..335`
hblanks) from its first, arm `4`'s `2` for `27` passes and `3` after, and arm `5`'s `3` for `21` passes
and `2` after; the ring's sixteen entries hold the step on `3` until vsync `233` and drop it back at
`371`. Every cue of the cast keys in arm `4`, and the key-on accumulator `0x801CDB48` in the recording's
images shows each one keyed a vsync into its pass (vsyncs `314`, `362`, `383`, `488`, `500`), where
step-`3` frames key it two in (the ring drains behind the frame's work,
[`World::battle_ring_drain_vsyncs`](#a-ring-cue-keys-at-its-frames-end)).

`MEDNAFEN_CAPTURE_ARM_COST_TAILS` (`crates/engine-cast/src/cast_module_frame_step.rs`) holds those rows,
Mednafen only: the child's band drops to `2` at vsync `232`, enters arm `4` at `312` and returns to `3`
at `368`, and `cast` reads `0.982`, as `cast_steps` does on the recording's own steps. On the engine's
own clock the five cues key at console vsyncs `313`, `361`, `382`, `487` and `499` of its recording; the step-track run keys
`314`, `362`, `384`, `486` and `498`.

The voice measures the cues against retail's sound. Subtracted from both recordings as the decoded
clip (`XA22` channel `5`, fitted in gain and lag), it leaves the cues alone, and fitted one by one
(`0.14` s from each key) on the cast-core recording that keeps retail's frames
([the score muted, not stopped](pcm-residuals.md#a-shout-sounds-where-the-drive-reads-it)), retail's
cues sound at `313.9`, `361.9`, `382.9`, `487.9` and `499.9` on the voice's clock: spaced `48`, `21`,
`105`, `12`, the engine's own spacing, every cue `0.9` vsync behind the engine's against the voice. The
stopped-score recording puts the last three a vsync later, its own frames, not retail's. The
step-track run keys the first three on the engine's spacing and the last two three vsyncs early. The
last two read `1.000` at their own shift, so pitch, envelope, level and voice are retail's.
Grade `capture`.

Swordie's loss is the step as well, and it sits in the kill. The finish's three ring cues (`0x18` twice,
then `0x27A`, at `839`, `875` and `917` vsyncs from the state) fit `4.6` to `7.6` vsyncs behind the
recording on the engine's steps; mednafen runs arms `9` and `10` at steps `2` and `3`
(`scripts/mednafen/drive-timeline.py --steps-out`). On mednafen's timing they fit `0.6` vsyncs behind,
and the `cast_core` row reads `0.995` with a tenth percentile of `0.84` (PCSX-Redux's: `0.989` and
`0.28`). The cast-sequence film of the same cast from the Gobu Gobu opener (PCSX-Redux) keys its own
finish's ring cues at `dt 0`, so the cues are not late against the game: the two emulators price the arms
apart, as on Guilty Cross. What the `0.6`-vsync fit leaves is `0x27A` itself, a rising sweep whose pitch
the two sides hold within `20` Hz at every quarter-second: a few milliseconds of phase on a sweep near
`7` kHz.

<a id="the-cast-core-channel"></a>
