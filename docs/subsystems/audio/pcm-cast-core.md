# Real retail PCM: cast-core and mix channels

Part of [audio](../audio.md): the channel that scores a cast with the music removed, what the
replay takes from the state, when the sequencer runs inside the vblank, and the channel that
scores the whole mix.

<a id="the-cast_core-channel-the-cast-with-no-score-under-it"></a>

## Cast-core channel

`cast_core` scores a cast's own sound with the music removed. The [cast
channels](pcm.md#the-numbers) mix the cast over the rendered score, so their loss combines both.

For the recording, a scratch copy of the state has the open sequence bitmap zeroed and stops every
sounding voice whose libsnd record names a sequence (`0x801CDB50 + v * 0x36`, owner `+0x10` other
than the cue slot `0x21`), its envelope zeroed in release. Mednafen records that copy
(`<label>.castcore.wav`), so it plays the cast alone over the cue voices already sounding at the
state. A held note has to be stopped because a summon's duck re-volumes it (`FUN_80067E9C`, the
square taper) where a resumed SPU does not: left ringing, Theeder's held pad reads `4.5` to `5` dB
louder in the render than in the recording while the cast is quiet.

The engine's side is the `cast` channel's own cast recording, mixed onto the resumed SPU at lag
`0` on the same offset fit (`pcm-retail --resume-state <copy> --cast-wav`). `cast_core_steps` does
the same with the `cast_steps` run. Harness-only.

<a id="the-held-cues-sound-once"></a>

### Cues held at the gate

A cue already sounding at the gate would play twice in this channel. The resumed SPU renders the
cue voices the state holds, and the engine's recording holds its own copies, because the replay
keys the action from its start. On `battle_melee_hit_spark`, cues `0x4C` and `0x2CC`, keyed `12`
and `9` ticks before the gate, ring through the first second and read `3` to `3.5` dB over the
recording that way, while the rest agrees within `0.1` dB.

Wherever the first run's gate held a cue voice (its log's `held cue voices`) and the plain
recording scores under `0.99`, the engine side is therefore a second run of the child with
`LEGAIA_DIAG_AUDIO_WAV_FRESH=1` (`<label>.fresh.cast.wav`), which moves every cue voice sounding
at the gate onto the silent music bus. A key-on that takes one puts it back on the cue bus, so a
cue that takes over a held voice still cuts its tail as in retail. Over every cast row the second
recording moves nothing else by more than `0.005`, so a row at or above `0.99` keeps the plain one
and skips the second run. The `cast` channel keeps the plain recording, since its score render
holds none of the state's cue voices.

<a id="a-cast-key-on-takes-over-a-held-voice"></a>

### Held voices taken by the cast

A cue of the cast can take over a voice the state holds, and the resumed SPU has to stop that
voice on the same frame. The drainer keys a one-shot on voice `23 - cursor` whether or not it
still sounds ([the drainer's
voices](../../formats/sfx-table.md#voice-allocation-one-shots-descend-from-23-sustained-cues-ascend-from-7)),
and the KON restarts that voice on the new note. The child writes each cue key-on's frame and
voice beside the recording (`<label>.cast.keys`), and the channel's resumed SPU stops each named
voice on the key's frame at the cast's fitted offset
(`pcm_retail::render_resumed_with_takeovers`); the reverb it had already sent rings on.

In `battle_gimard_tail_fire_b` all four one-shot voices are sounding and the cursor is on `1`. The
cast's first cue `0x16` takes voice `22` three vsyncs on. With the resumed voice `22` cut on that
frame the first half second reads `0.999` at `0.00` dB, and left ringing `0.870` at `-0.95` dB.
Harness-only.

The cursor decides which voice the cast takes, and it counts every one-shot keyed since boot:
`FUN_80016B6C` is its only reader and writer in `SCUS_942.54` and the overlays (`gp+0x4BC`,
`0x80016D10..0x80016DA8`). The seed replays the fight from its entry on its own history, so on
most cast states its first cue would open on another voice than the state's cursor names. The
child seats the state's cursor at its gate (`LEGAIA_DIAG_SEAT_GATE_SFX_CURSOR`,
`SfxBank::seat_one_shot_cursor`), beside the stream and the HP. On the recorded set this changes
no row, because the voices either side hold nothing the cast's first cues cut. Harness-only.

<a id="the-stream-at-the-gate-is-the-states"></a>

## Values seated at the gate

### Random stream

The child takes retail's random stream from the state, on the tick after its recording's gate
(`LEGAIA_SEAT_GATE_RAND`, read off the state's BIOS seed word `0x80009010` by `audio-pcm.py`). The
seed replays the fight from its entry on a fixed stream, so without this every `rand()` the cast
draws past the gate is the replay's draw ([the random stream at the
entry](../../tooling/retail-compare/battle-seeding.md#the-stream-at-the-entry)). On
`player_steal_skeleton_pre` that draw is the arts shout's clip pick
(`arts_voice_cue::select_arts_voice`) on strikes `3` and `6` of Vahn's string, and a replay whose
draw count moves by one picks another pair of clips. The rest of the steal's gap is the [frame
step](pcm-cast.md#the-casts-step-is-pcsx-reduxs) and the push-to-key lead ([Rage's
string](pcm-drive.md#rages-string-sounds-retails-cues)). Harness-only.

<a id="past-the-gate-the-hits-are-their-own-rolls"></a>

### Damage and HP

The recorder also drops the seed's melee amounts and sets each seat to the state's HP at the gate
(`LEGAIA_SEAT_GATE_HP`, the seats' `+0x14C` read off the state by `audio-pcm.py`), so the hits
past the gate make their own damage rolls. Both are needed:

- The seed's melee amounts are the pushes the state's damage ring held, hits retail landed before
  the state (`BattleState::forced_melee_hits`, `forced_melee_total`). A replay that plays on would
  price the next string with what is left of them.
- The seed sets the fight to the state's HP before it replays the action the state is in, so
  damage that HP already includes would come off twice.

`noa_levelup_fight_pre` shows the effect. The state is in `0x51` behind Noa's string, total `19`,
with Gobu Gobu on `57`. Without the seat, Vahn's three hits past the gate take `18`, `0` and `1`
of that total against a monster on `38`, the second rings no reaction cue, and Gala's turn makes
the kill four seconds late. Harness-only.

With both seats, retail and the engine play the same fight (`drive-timeline.py --seats-out`, the
BIOS seed word and every seat's HP per vsync):

- Both reach the first hit's block roll on draw `64` of the generator counted from the state's
  word, `63` draws past the gate. The hit frames draw `6`, `7` and `5`, the effect frames `38`
  each, the death's frames `37`, `5`, `5`, `5` on both sides.
- The hits roll `48 - 25`, `40 - 25` and `51 - 27` against the `57`.
- The ring takes retail's ids in retail's order: `17`, `81`, `25`, `7` + `540`, `82`, `25`, `7` +
  `540`, `81`, `25`, `7` + `512`, `22`, `22`, `13`. Each is on retail's vsync through the second
  hit and two to four vsyncs early from there, where mednafen's frames run at step `3` and the
  engine's at `2`.
- The level-up jingle `0x50` and the pose's voice cue `573` follow, `38` vsyncs apart on both
  sides, the jingle on retail's results frame once the load hold is the drive's ([the results
  sequencer](../battle-round-loop.md#battle-end-retails-way---the-results-sequencer)).

The row's span ends at the first Done band, so none of this enters its score.

## Cast-core results

| State | `cast` | `cast_core` | `cast_core` p10 |
|---|---|---|---|
| `zeto_call_wave_mid_cast` | `0.9994` | `1.000` | `1.00` |
| `zeto_big_wave_mid_cast` | `0.987` | `0.9993` | `0.44` |
| `cort_guilty_cross_mid_cast` | `0.982` | `0.9999` | `0.48` |
| `cort_mystic_shield_mid_cast` | `0.998` | `1.000` | `1.00` |
| `theeder_summon_mid_cast` | `0.968` | `0.996` | `0.79` |
| `zenoir_summon_mid_cast` | `0.999` | `0.9998` | `0.72` |
| `nighto_summon_mid_cast` | `0.988` | `1.000` | `0.98` |
| `orb_summon_mid_cast` | `0.995` | `1.000` | `0.99` |
| `swordie_summon_mid_cast` | `0.997` | `1.000` | `0.82` |
| `gilium_summon_mid_cast` | `0.997` | `1.000` | `1.00` |
| `zora_glare_petrify_pre` | `0.948` | `0.9998` | `0.69` |
| `cort_evil_seru_magic_mid_cast` | `0.997` | `0.9999` | `0.62` |
| `cort_mystic_circle_mid_cast` | `0.991` | `0.999` | `0.23` |
| `gi_delilas_blazing_slash_mid_cast` | `0.996` | `1.000` | `0.71` |
| `che_delilas_megaton_press_mid_cast` | `0.9997` | `1.000` | `0.97` |
| `lu_delilas_plasma_strike_mid_cast` | `0.999` | `1.000` | `0.59` |
| `cort_evolved_final_crisis_mid_cast` | `0.997` | `1.000` | `0.75` |
| `battle_gimard_tail_fire_a`, `_b` | `0.992`, `0.999` | `0.984`, `0.985` | two windows each |

Without the score, every summon and boss cast reads `0.996` or better. The exception is the Tail
Fire states, which hold two scored windows each; those windows read `1.000` a sample apart,
because the second cue of each keys two samples off the first against retail's, under a hblank of
the frame's work.

Most rows read `1.000` because their median window is the CD-XA voice alone, which matches
retail's sample for sample on [the converter's phase](voice-shouts.md#the-converters-phase); on
the phase that bursts a sample later the same windows read `0.8` to `0.9`. Where the cast's halves
are alone, quarter-second by quarter-second, the level and pan of each window agree to `0.1` dB,
and an XA voice's or a cue's octave bands to `0.02` dB. Pitch, volume, pan and reverb send are
therefore retail's.

What the tenth percentile (p10) measures is timing:

- **Big Wave** (`5.75` to `7` s) and **Mystic Circle** (`4.5` to `6.75` s): the hit and reaction
  cues fit early against retail's drain at the frame's end
  ([settled](../../reference/re-settled-threads/audio.md#when-does-a-ring-cue-sound-against-the-frame-that-pushed-it);
  the current lags are in [the engine's own
  drain](pcm-drive.md#what-the-drain-does-to-the-cast-rows)).
- **Guilty Cross**: its five cues keep retail's spacing, each `0.9` vsync ahead of its voice
  ([measured against the
  voice](pcm-cast.md#guilty-cross-runs-its-capture-arms-at-mednafens-cost)).
- **Freed**: its `cast_core` level (`+0.11` dB) is seconds `21` and `22`, the cast's two reaction
  batches. Retail keys voices `20..23` on vsyncs `1279` and `1353`, and the engine's own clock keys
  them one and two vsyncs early, under a voice that stands `1.4` vsyncs the other way. The frames'
  cost is the whole difference: on the recording's own steps the engine keys both batches on
  `1279` and `1353` ([settled](../../reference/re-settled-threads/audio.md#freeds-reaction-cues)).
  Second `0` is the held cue voices sounding twice (`-4.65` dB, `-1.41` with them left out), which
  the median does not see. Grade `capture`.
- **Theeder**: the opening cue (`0` to `1.75` s) reads `0.998` half a vsync late, the voice (`4`
  to `13` s) `1.000`, and the struck seats' reactions (`14` to `15.5` s) `0.56` to `0.87` two and
  a half vsyncs early, on the arms Mednafen runs at `1` or `2` against the table's `3` and `4`
  ([the step](pcm-cast.md#the-casts-step-is-pcsx-reduxs)).

### Theeder's score under the duck

Theeder's `cast` row (`0.968`) loses seconds `1` to `9` to the score's held pad under the duck
(`0.91` to `0.99`, where the cast alone reads `0.993` to `1.000` or is silent). The duck's level
is not the cause: rendered on retail's traced level the row reads `0.967`, every second from `3`
on unchanged.

Retail's level, frame-stepped off the state (`drive-timeline.py`'s `duck` column), steps the frame
step a frame from `0x35`'s first frame, holds `205` through the seek arm's blocked frames and
rests at `161` from vsync `162`. The engine's starts after the blocked frames, ramps a unit a
vsync and rests from `163`, and from there the two agree until the `0x51` rise. The engine's later
ramp comes from the cast's frame step and not from its read. The side-band stage drops on tick
`83` where retail's drops on vsync `94`, and on the recording's own steps (`cast_steps`) it drops
on `93` with the module's phase `2` on `117` against `118`. The flash of `0x34` falls to step `2`
early ([open thread](../battle-stage-camera/frame-cost-summon-films.md#a-summons-opening-on-mednafen)).

Glare ducks on neither side: its fight leaves `ctx[+0x287]` clear, the gate of the capture band's
duck (`0x801E4F94`, `0x801E5058`).

### Glare's score under its voice

Glare's `cast` row loses to the score and not to the cast, which alone reads `0.996`. Nine flushes
of the score between `3.3` and `8.3` s (vsyncs `202`, `234`, `244`, `307`, `308`, `317`, `380`,
`474`, `495`) are keyed `28` to `34` samples *ahead* of the rest in the recording, every note of
the flush alike, and every flush before the cast's voice and after it fits at `0`. Retail's
sequencer ran ahead of its usual point in the vblank while the CD-XA voice played ([next
section](#the-calcs-place-in-the-vblank)). Theeder's and Nighto's casts show the same `-31`-sample
flushes inside their voices. The port keys every flush at the usual point.

Fitted note by note (`scripts/ci/audio-note-fit.py`), Glare's `537` notes key on the render's
sample: the per-flush offset reads `-0.04 + 0.063` a staged voice with a scatter of `0.62`
samples, and `0.156 / ratio` against pitch. The render reads `0.975` as it is and `0.996` with
every note at its own offset. The loss is not a vsync: the whole-window lag holds at `0` across
every quarter-second, and the fit's few whole-vsync moves are long looped tones and notes under
the cast, where the fit locks on a period. Moving the nine flushes by `-31` samples lifts the
score's half-second median from `0.823` to `0.934` against the whole recording.

<a id="the-calcs-place-in-the-vblank"></a>

## The sequencer's point in the vblank

Retail's sequencer normally runs about `16.6`k cycles after the vblank, and runs early, almost at
the vblank, when the interrupt dispatcher is already serving the CD drive. This happens only while
a CD-XA clip plays.

`SsSeqCalc` is not libetc's `VSyncCallback`. The SEQ start `0x80062C80..0x80062D38` reads the tick
word at `0x8007A91A` (`0` in every state, the vblank), replaces interrupt `0`'s callback through
`FUN_8005FDB8` (`InterruptCallback`, `jal` at `0x80062D30`) with the chain `FUN_80062D98`, and
keeps the old one at `0x8007A914`. The chain makes two calls:

1. the old callback, libetc's vsync handler `FUN_80060550` (the `VSync` count `0x8007A894`, then
   the eight `VSyncCallback` slots `0x8007A874..`, of which Legaia fills one, the rumble tick
   `FUN_80018DB0`);
2. the calc, through the word `0x8007A910`.

libetc's dispatcher `FUN_8005FFFC` services every pending interrupt bit in order and loops while
any stays pending, so it decides when in the vsync the flush runs.

### Measurement

A PCSX-Redux run over Theeder's cast from `theeder_pre_cast_vs_gobu_gobu`
([`autorun_vblank_chain.lua`](../../../scripts/pcsx-redux/autorun_vblank_chain.lua), `1400`
vsyncs) enters the chain `16.6`k cycles after the vblank on every vsync outside the voice, behind
the BIOS's own handlers between the exception vector and the dispatcher. Inside the voice (vsyncs
`506..1336`, the clip's span) it enters about half the time `0.5` to `1.6`k cycles after it, with
no exception taken at the vblank: the dispatcher was already looping on the CD interrupt the
clip's reading raises, and took the vblank bit there.

Mednafen's recordings show the same two positions, `~31` samples (`~23.8`k cycles) apart. Which
vsyncs fall early depends on whether the vblank asserts inside the CD poll's service. A mednafen
state saved frame by frame stops at the vblank's assertion
([`frame-cost-film.py`](../../../scripts/mednafen/frame-cost-film.py), column `in_irq`: the CPU's
status word with its interrupts held). Over the stepped stretches of Glare's and Theeder's casts,
every note flush the fit places `31` samples early follows a vblank that asserted in an exception
(`9` of `9`), and none of the `59` flushes it places on time does.

The polls are the [CD stop watch](../battle-stage-camera/frame-cost-cd.md#the-cd-stop-watch)'s,
issued back to back from inside each completion, about twenty a frame on mednafen. While they run,
the vblank falls in one on `.29` of Glare's vsyncs and `.27` of Theeder's. Frame to frame those
events are independent: after one in a poll the next vsync's rate is `.23` and `.28`, after one
outside it `.32` and `.27`.

### Why the port does not model it

The port keys every flush at the usual point, because nothing it carries predicts which vsyncs are
early. Mednafen times each command `10500 + rand(0, 3000) + 1815 + 8500` cycles to its interrupt
([emulator timing](../../tooling/emulator-timing.md#cd-response-psxcdccpp)), drawn from a
generator the state saves (`PSX_PRNG`). Stepping that generator from one frame's state to the next
takes `19` to `22` accepted draws, one a command.

Given the exact draws, the best constant service time (`5.9`k cycles from interrupt to the next
command) plus a vblank hold (`32`k) still predicts the next frame's pending interrupt with a
median error of `2.0`k cycles (Theeder `1.4`k), with tails past `20`k. The window that keys a
vsync early is about a quarter of a `28`k-cycle poll period. The error is the variation of the
service time itself (the frame's masked sections and the calc's work, `4.3` to `7.8`k cycles a
poll averaged over a frame). Grade `disassembly` for the chain, `capture` for the two positions
and the rule.

## Call Wave

Two facts of Call Wave (`zeto_call_wave_mid_cast`) come from the disassembly and are confirmed by
the recording:

- **It has its own voice.** PROT 0946's arm 0 forks on the caster's latch: clear, Call Wave's
  branch calls `0x150` (`XA11` channel `0`); set, Big Wave's calls `0x151` (channel `1`). A scan
  for the head cue reads the first call laid out, which is Big Wave's. The recording's residual
  places `XA11` channel `0` at correlation `0.995`, channel `1` at `0.03`. PROT 0953 has the same
  fork (the charge `0x159`, the punch `0x15A`), and the port resolves both branches ([cast
  module](../cast-module.md#the-cast-voice-cd-xa)).
- **It deals no hit.** Its branch never reaches the module's one damage site ([cast
  module](../cast-module/camera-capture-band.md)), so no knockback cues (`0x23B`, three of `0x18`)
  sound on its target, and the recording holds the score alone there.

Over the six seconds the per-second levels are within `0.15` dB, with second six at `-0.4` dB. The
first second keeps `+0.65` dB in its first `100` ms, which is the recorder's start; the track
channel skips that window for the same reason.

<a id="the-mix-channel"></a>

<a id="the-mix-channel-what-the-player-hears"></a>

## Mix channel

The `mix` channel scores what the player hears. Every other channel takes part of its sound from
the state: its score, its SPU or its held voices. Here the child plays on from the seeded state
with both buses open (`LEGAIA_DIAG_AUDIO_WAV_BUS=all`) for as long as the recording, through
whatever the state leads into with no input: a fight's end and the field's return, a cutscene's
fade into its next scene, a minigame's front end.

The score, the frame steps and the scene changes are the engine's own, so no waveform lines up
with the recording's. The still's pin on the frame step (`LEGAIA_BATTLE_PARTY_STEP=0`) is dropped:
under it a fight keeps the capture's step whatever its frames cost, and Noa's ends early. Each second is compared on its band envelopes (four bands and both sides, twenty a
second) at its own best lag. `mix_within` is the share of seconds within `2.5` dB and `mix_lag`
the widest lag among them. The envelopes are read every three vsyncs on each side, at retail's
`59.826` a second and the film's `60`, so a lag is not the two clocks drifting apart.

A score that starts late is late in every second after it, and each second is read over two, so a
true lag is one its neighbours share. A second whose best lag differs from both neighbours' by
more than `0.1` s has matched a bar that repeats. It is read at the nearest shared lag, and the
driver says so.

| State | `mix_within` | `mix_lag` | What it crosses |
|---|---|---|---|
| `noa_levelup_fight_pre` | `0.89` | `0.05` s | the battle score's ramp, the close and the field track's head |
| `rim_elm_gimard_seru_capture_after` | `1.00` | `0.05` s | the same from a scripted fight, with the river behind it |
| `noa_levelup_banner` | `0.88` | `0.40` s | the victory theme under the level-up banner, its close and the field track's head; seconds `0`, `1` and `6..8` are outside the tolerance, and from second `2` each second's level is within `1` dB of the recording's |
| `door_warp_town01_to_map01`, `door_warp_rim_elm_to_mei_house` | `1.00`, `1.00` | `0.00` s | a town's track from mid-score, through the heard walk film ([seats](#seats-of-the-mix-channel)) |
| `keikoku_chest_open` | `1.00` | `0.00` s | the same, at a chest |
| `minigame_fishing` | `1.00` | `0.00` s | the fishing shore, idle, on the venue's track |
| `player_steal_skeleton_banner` | `1.00` | `0.00` s | a steal's banner, then the battle theme over an idle command menu |
| `minigame_muscle_dome` | `1.00` | `0.05` s | the ROUND card's line, silence, the battle theme |
| `minigame_baka_fighter` | `1.00` | `0.00` s | the duel's theme |
| `new_game_cutscene_intro_a` | `1.00` | `0.10` s | the prologue |
| `vahn_walks_out`, `rim_elm_zoom_intro` | `1.00`, `1.00` | `0.05`, `0.10` s | Rim Elm's opening: the river alone, then the town's track over it |

A battle end is read from its score's ramp on, because a replay can be anywhere in the fight's
score. Both returns' fields open within `0.15` s of mednafen's, on the [seeking drive's
reads](../cutscene/credits-hold.md#a-return-on-a-seeking-drive).

### Seats of the mix channel

A mix row is the engine's only where the child carries the state's own history. Four seats, each
measured on a state the library holds; all are harness-only:

- **Score position.** A field state stands somewhere in its track, and a seed starts the track
  from its top. A field state's engine side is therefore the walk film's session, heard
  (`LEGAIA_RC_WALK_WAV`): it pulls whole vsyncs of samples through the mix, discarded, until the
  sounding sequencer waits on the event the state's libsnd record waits on with the same `+0x90`
  left (`audio_sweep::seat_sounding_score`), and records from there. `door_warp_town01_to_map01`,
  `door_warp_rim_elm_to_mei_house` and `keikoku_chest_open` read `0.43`, `0.13` and `0.0` within
  on the still's child and `1.00` each through the film.
- **A track the seed starts elsewhere.** A minigame's or a fight's child takes the same seat at its gate
  (`LEGAIA_SEAT_SCORE_STATE`). `minigame_fishing` reads `0.075` without it and `0.40` with.
- **The departure scene's emitter.** The fishing state's seed launches from Rim Elm's shore, and
  the river's three voices loop on under the venue: `4` to `11` dB over the recording in the two
  top bands on every second. The state holds no sounding cue voice (its voices `18..20` carry the
  river's registers at volume `0`, released, the mark of an earlier field init), so the child cuts
  its own at the gate (`LEGAIA_SEAT_GATE_CUE_VOICES`), and the row reads `1.00`.
- **The capture drive.** `player_steal_skeleton_banner` stays on its battle theme for the whole
  recording. Frame-stepped, retail's action state runs `0x20`, `0x50` (`32` vsyncs on), `0x51`,
  `0x5A` (`116`) and then `0xFF`, the command menu, where it stays with nobody on the pad. The
  child follows the same states to `0x5A`; its drive then answers the next round's prompt, the
  skeleton acts (`0x0A` at tick `134`) and the fight ends `19` s in (`0.0` within). The row's
  child lets go of the drive at the gate (`LEGAIA_DIAG_CAST_SEQ_BEGIN=gate`) and takes the score
  seat, and reads `1.00`.

`title_screen_new_game` is not a row either. It stands `646` frames short of the attract movie
(`_DAT_801EF16C`): the recording falls silent on seconds `11..14` and plays the movie from `15`.
A child whose countdown is stood on that value times out with it, but the recorder takes its
samples a tick at a time and the movie holds the ticks, so nothing of the movie is recorded.

### Capture list

How the library's party sounds are made, each from a retail disc without a person on the pad. The
state is the frame the action state turns `0x0A`, catalogued in `scripts/scenarios.toml` with its
pad script; the recording follows from `scripts/ci/audio-pcm.py --capture`.

| Class | Start from | Input | State |
|---|---|---|---|
| Party melee string with its shouts | `party_battle_gobu_gobu` | `--tap KP_2:20` | `party_battle_noa_string_pre`, `party_battle_vahn_string_pre`, `party_battle_gala_string_pre` |
| Terra's strike, the AI companion's | `terra_party_battle` | `--pad` | `terra_party_battle_terra_string_pre` |
| Victory with three members' voices | the same | the same run | the `mix` row of `party_battle_vahn_string_pre` |
| Spirit | the same | `--pad` | `party_battle_noa_spirit_pre` |
| Party art, a named string | the same | `--pad` | `party_battle_vahn_hyper_elbow_pre` |
| Item used in a fight | the same | `--pad` | `party_battle_vahn_healing_leaf_pre` |
| Item used on the field | any field state with a healing item | `--pad` | none yet; the menu films of the [field-sound set](../../tooling/walk-film.md#the-field-sound-ratchet) pair its cues |
| Title time-out into the attract movie | `title_screen_new_game` | none | needs a recorder that samples through a movie, not a state |

The inputs are [`drive-timeline.py`'s](../../tooling/mednafen-automation.md#play-a-parked-fight-on-and-keep-its-states).

### Party actions

Each state stands in the pre-action wait `0x0A`, ahead of the action's seed pass. The child takes
from the state what the replay cannot reproduce, all harness-only:

- where every seat stands, because the seed pass recentres the formation on it and the attacker's
  walk starts there (`LEGAIA_SEAT_GATE_GROUND`);
- each idle loop's live cursor, because an item's clip commits at the loop's end
  (`LEGAIA_SEAT_GATE_CLIPS`);
- the action's stream, where `Auto` drew it from `rand()` (`BattleDrive::hold_action_stream`);
- an item's turn, seeded at the prompt (`LEGAIA_BATTLE_INFLIGHT`);
- what is left of the battle selector's seek, with its latch `0x8007BDB0` up.

| State | `cast_steps` | `cast_core_steps` | `cast` | `cast_core` |
|---|---|---|---|---|
| `party_battle_noa_string_pre` | `0.932` | `0.957` | `0.336` | `0.196` |
| `party_battle_vahn_string_pre` | `0.994` | `0.990` | `0.468` | `0.115` |
| `party_battle_gala_string_pre` | `0.994` | `0.986` | `0.342` | `0.202` |
| `terra_party_battle_terra_string_pre` | `0.998` | `0.977` | `0.998` | `0.977` |
| `party_battle_noa_spirit_pre` | `0.999` | `1.000` | `0.663` | `1.000` |
| `party_battle_vahn_hyper_elbow_pre` | `0.956` | `0.981` | `0.611` | `0.929` |
| `party_battle_vahn_healing_leaf_pre` | `0.994` | `1.000` | `0.782` | `1.000` |
| `tetsu_spar_vahn_string_pre` | `0.971` | `0.973` | `0.971` | `0.973` |
| `tetsu_spar_tetsu_attack_pre` | `0.977` | `0.982` | `0.977` | `0.982` |

On the recording's steps every cue of the rows other than Gala's and Terra's keys on retail's voice with retail's registers, in
retail's order, within a vsync of one offset. Levels agree to `0.05` dB. What is left there is a
single vsync on a cue or two whose frame's work ends near its second blank (`526` hblanks): the track
carries the frame's time with the GPU's wait in it, and the ring drains ahead of that wait.

The `cast` and `cast_core` columns run on the engine's own clock, where a strike loop's frames cost
up to a step more or less than Mednafen's. A string of a dozen cues then drifts several vsyncs, and
no one offset fits it. Vahn's string stands `5` vsyncs early there, outside the fit's reach, and its
low figures are that offset alone: the cue ledger pairs all `18` of its cues within a vsync of it.

Terra rolls her own turn (`FUN_801EED1C`), and the roll can pass it: the pad script that makes her
state differs by seven vsyncs from one whose round she passes.

Gala's string turns on one roll. On the recording's steps the replay's BIOS `rand()` word
(`0x80009010`) matches retail's draw for draw through the whole action. On the engine's own clock one
pass of state `0x31` runs at step `3` where retail runs two at `2`, so the engine draws once less
ahead of the hit's rolls. The rolls read other values, and the return `0x32` runs `48` vsyncs
instead of `138`. The count is sensitive from the first pass: a replay that leaves the pre-action
wait `0x0A` a frame early parts the same way.

Over the `44` s from Vahn's string the `mix` row covers the kill, the victory pose and its voice, the
results and the field's return. The voice is retail's in sample, pitch and volume. It depends on the
win pose for its time: the pose is drawn with `rand()` some `180` vsyncs past the kill, and one voice
clip serves poses that key it on different frames. Retail drew `0x11`, which keys it `29` vsyncs in,
and an unseated child drew `0x13`, which keys the same sample at `42`. The row seats the recording's
pose (`MIX_WIN_POSE`), and the voice then keys within two vsyncs of retail's. Grade `capture`.

<a id="cue-ledger"></a>

### Cue ledger

A waveform score falls as far for a cue two vsyncs off as for a cue that is missing.
`scripts/ci/cue-ledger.py` separates the two by reading the voices. Retail's side comes from stepping
mednafen a vsync at a time (`drive-timeline.py --voices-out`), which keeps each cue voice's pitch,
volumes, ADSR words, reverb send and envelope from every save state. The engine's is the `.voices`
file beside its recording. A cue is named by its sample's bytes, so the two sides pair wherever
their banks stand in sound RAM. It counts cues missing, extra, with other registers, with another
envelope or on another voice, and lists each pair's time. It reads no CD-XA voice.

A vsync whose frame-advance key the emulator dropped has no image, and a cue keyed there is left
out of the comparison. A film whose first image comes late has missed the cast, and has to be
recorded again.

### Monster melee

`tetsu_spar_tetsu_attack_pre` is the one monster physical attack of the set: Tetsu's `08 07 09` on
Vahn in the tutorial spar, one hit and two blocks. `tetsu_spar_vahn_string_pre` is Vahn's `0F 0F 0D`
from the same round. Every cue of both, `12` and `16`, has retail's registers, voice and order, at
one constant offset, on the recording's steps and on the engine's own clock. The state's queue is
held from the gate, because the picker drew it from `rand()`.

The wait ahead of an action decides how many frames, and so how many `rand()` draws, the replay makes
before its first blow. `0x0A` leaves on the first game frame that opens a vsync past the physical
seek's end. With the wait counted that way the replay's draws are the recording's frame for frame
through both of Tetsu's blocks and through Rage's string. Grade `capture`.

### Gimard's field return

Three seconds at the Gimard field's head (`17` to `19`) fit best alone, at `+1.40`, `-0.15` and
`-1.25` s. Every second from `20` on fits at `0.05` s, and at the shared lag `18` and `19` are
within `1.9` dB.

Seconds `16` and `17` differ by one cue the replay plays and retail does not, `0x24B` on the first
field frames. `town0b` `P1[7]` calls it (`36 00 80 4B 02`), commits the fight (`3E 00 02`) and
then parks its actor off the map (`23 7F 7F`). A state taken inside the fight holds no such record
to resume, so the replay's Gimard is still beside the player and speaks again. A fight walked into
plays the cue once, ahead of it (`town0b_battle_softlock.rs`,
`the_gimard_is_gone_and_silent_after_its_fight`).

<a id="the-round-cards-line-waits-for-the-sled"></a>
