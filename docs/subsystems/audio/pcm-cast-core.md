# Real retail PCM: the cast-core and mix channels

Part of [audio](../audio.md): the cast with no score, held cues, the seed past the gate, the calc's vblank seat and the mix.

## The `cast_core` channel: the cast with no score under it

The [cast channels](pcm.md#the-numbers) render the score from its top and mix the cast over it, so a cast row's loss mixes the cast's own sound with the score's reconstruction under it. `cast_core` takes the score out.
A scratch copy of the state has the open sequence bitmap zeroed and every sounding voice whose libsnd record names a sequence (`0x801CDB50 + v * 0x36`, owner `+0x10` other than the cue slot `0x21`) stopped, its envelope zeroed in release; mednafen records that copy (`<label>.castcore.wav`), so what plays is the cast alone over the cue voices already sounding at the state.
A held note is stopped rather than left to ring because a summon's duck re-volumes it (`FUN_80067E9C`, the square taper) where a resumed SPU does not: left ringing, Theeder's held pad reads `4.5` to `5` dB louder in the render than in the recording while the cast is quiet.
The engine's side is the `cast` channel's own cast recording, mixed onto the resumed SPU at lag `0` on the same offset fit (`pcm-retail --resume-state <copy> --cast-wav`); `cast_core_steps` does the same with the `cast_steps` run. Harness-only.

## The held cues sound once

The resumed SPU renders the cue voices the state holds, and the engine's recording holds its own copies: the replay keys the action from its start, so whatever it keyed before the gate still sounds when the recording opens, and mixed onto the resumed SPU those cues sound twice.
On `battle_melee_hit_spark`, cues `0x4C` and `0x2CC`, keyed `12` and `9` ticks before the gate, ring through the first second and read `3` to `3.5` dB over the recording that way, while the rest agrees within `0.1` dB.
So wherever the first run's gate held a cue voice (its log's `held cue voices`) and the plain recording scores under `0.99`, the channel's engine side is a second run of the child with `LEGAIA_DIAG_AUDIO_WAV_FRESH=1` (`<label>.fresh.cast.wav`), which moves every cue voice sounding at the gate onto the silent music bus.
A key-on that takes one puts it back on the cue bus, so a cue that steals a held voice still cuts its tail as on retail. Over every cast row the fresh recording moves nothing else by more than `0.005`, so a row at or above `0.99` keeps the plain one and skips the second child. The `cast` channel keeps the plain recording, since its score render holds none of the state's cue voices.

## A cast key-on takes over a held voice

The drainer keys a one-shot on voice `23 - cursor` whether or not it still sounds ([the drainer's voices](../../formats/sfx-table.md#voice-allocation-one-shots-descend-from-23-sustained-cues-ascend-from-7)), and the KON restarts that voice on the new note, so the held cue it carried stops there. The resumed SPU knows nothing of the cast's key-ons.
`battle_gimard_tail_fire_b` stands with all four one-shot voices sounding and its cursor on `1`; the cast's first cue `0x16` takes voice `22` three vsyncs on, and with the resumed voice `22` cut on that frame the first half second reads `0.999` at `0.00` dB (`0.870` at `-0.95` dB left ringing).
The child writes each cue key-on's frame and voice beside the recording (`<label>.cast.keys`), and the channel's resumed SPU stops each named voice on the key's frame at the cast's fitted offset (`pcm_retail::render_resumed_with_takeovers`); the reverb it had already sent rings on. Harness-only.

Which voice the cast takes is the cursor's, and the cursor carries every one-shot keyed since boot: `FUN_80016B6C` is its only reader and writer in `SCUS_942.54` and the overlays (`gp+0x4BC`, `0x80016D10..0x80016DA8`).
The seed replays the fight from its entry on its own history, so on most cast states its first cue would open on another voice than the state's cursor names. The child seats the state's cursor at its gate (`LEGAIA_DIAG_SEAT_GATE_SFX_CURSOR`, `SfxBank::seat_one_shot_cursor`), beside the stream and the HP. On the recorded set it moves no row: wherever the seat names another voice, the voices either side hold nothing the cast's first cues cut. Harness-only.

## The stream at the gate is the state's

The seed replays the fight from its entry on a fixed stream, so every `rand()` the cast draws past the gate is the replay's draw, not retail's ([the random stream at the entry](../../tooling/retail-compare/battle-seeding.md#the-stream-at-the-entry)).
On `player_steal_skeleton_pre` that draw is the arts shout's clip pick (`arts_voice_cue::select_arts_voice`) on strikes `3` and `6` of Vahn's string, and a replay whose draw count moves by one picks another pair of clips.
The state holds the stream at its own instant, the BIOS seed word `0x80009010`, so the child seats it on the tick after its recording's gate (`LEGAIA_SEAT_GATE_RAND`, read off the state by `audio-pcm.py`). The rest of the steal's gap is the [frame step](pcm-cast.md#the-casts-step-is-pcsx-reduxs) and the push-to-key lead ([Rage's string](pcm-drive.md#rages-string-sounds-retails-cues)). Harness-only.

## Past the gate the hits are their own rolls

Two more things of the seed outlive the gate. Its melee amounts are the pushes the state's damage ring held, hits retail landed before the state (`BattleState::forced_melee_hits`, `forced_melee_total`), so a replay that plays on would price the next string with what is left of them. And it stands the fight on the state's HP before it replays the action the state stands in, so a string that HP already carries would come off twice.
`noa_levelup_fight_pre` stands in `0x51` behind Noa's string, total `19`, with Gobu Gobu on `57`: unseated, Vahn's three hits past the gate take `18`, `0` and `1` of that total against a monster on `38`, the second rings no reaction cue, and Gala's turn makes the kill four seconds late.
The recorder drops the seed's melee amounts where it seats the stream and stands each seat on the state's HP (`LEGAIA_SEAT_GATE_HP`, the seats' `+0x14C` read off the state by `audio-pcm.py`). Harness-only.

Frame-stepped beside it (`drive-timeline.py --seats-out`, the BIOS seed word and every seat's HP per vsync), retail and the engine make the same fight. Counted on the generator from the state's word, both reach the first hit's block roll on draw `64`, `63` draws past the gate; the hit frames draw `6`, `7` and `5`, the effect frames `38` each, the death's frames `37`, `5`, `5`, `5` on both sides.
The hits roll `48 - 25`, `40 - 25` and `51 - 27` against the `57`, and the ring takes retail's ids in retail's order: `17`, `81`, `25`, `7` + `540`, `82`, `25`, `7` + `540`, `81`, `25`, `7` + `512`, `22`, `22`, `13`, each on retail's vsync through the second hit and two to four vsyncs early from there, where mednafen's frames run at step `3` and the engine's at `2`.
The level-up jingle `0x50` and the pose's voice cue `573` follow, `38` vsyncs apart on both sides, the jingle on retail's results frame once the load hold is the drive's ([the results sequencer](../battle-round-loop.md#battle-end-retails-way---the-results-sequencer)). The row's span ends at the first Done band, so none of this enters its score.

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

Taken out of the score, every summon and boss cast reads `0.996` or better but the Tail Fire states, which hold two scored windows each. Their two windows read `1.000` a sample apart: the second cue of each keys two samples off the first against retail's, under a hblank of the frame's work.
Most rows read `1.000` because their median window is the CD-XA voice alone, which matches retail's sample for sample on [the converter's phase](voice-shouts.md#the-converters-phase); on the phase that bursts a sample later the same windows read `0.8` to `0.9`. Where the cast's halves stand alone, quarter-second by quarter-second, the level and pan of each window agree to `0.1` dB, and an XA voice's or a cue's octave bands to `0.02` dB, so the voices are retail's: pitch, volume, pan and send.
What the tenth percentile keeps is time. The hit and reaction cues of Big Wave (`5.75` to `7` s) and Mystic Circle (`4.5` to `6.75` s) fit early against retail's drain at the frame's end ([settled](../../reference/re-settled-threads/audio.md#when-does-a-ring-cue-sound-against-the-frame-that-pushed-it); the current lags are in [the engine's own drain](pcm-drive.md#what-the-drain-does-to-the-cast-rows)); Guilty Cross's five cues keep retail's spacing, each `0.9` vsync ahead of its voice ([measured against the voice](pcm-cast.md#guilty-cross-runs-its-capture-arms-at-mednafens-cost)).
Theeder's three kinds part by the second. Its opening cue (`0` to `1.75` s) reads `0.998` half a vsync late, its voice (`4` to `13` s) `1.000`, and the struck seats' reactions (`14` to `15.5` s) `0.56` to `0.87` two and a half vsyncs early, on the arms Mednafen runs at `1` or `2` against the table's `3` and `4` ([the step](pcm-cast.md#the-casts-step-is-pcsx-reduxs)). Its `cast` row (`0.968`) loses seconds `1` to `9` to the score (`0.91` to `0.99`, where the cast alone reads `0.993` to `1.000` or is silent), the held pad under the duck.
The duck is not what it loses. Retail's level, frame-stepped off the state (`drive-timeline.py`'s `duck` column), steps the frame step a frame from `0x35`'s first frame, holds `205` through the seek arm's blocked frames and rests at `161` from vsync `162`; the engine's starts after the blocked frames, ramps a unit a vsync and rests from `163`, and from there the two agree until the `0x51` rise. Rendered on retail's traced level instead of the engine's, the row reads `0.967`, every second from `3` on unchanged. Glare ducks on neither side: its fight leaves `ctx[+0x287]` clear, the gate of the capture band's duck (`0x801E4F94`, `0x801E5058`).
The engine's later ramp is the cast's frame step, not its read: the side-band stage drops on tick `83` where retail's drops on vsync `94`, and on the recording's own steps (`cast_steps`) it drops on `93` with the module's phase `2` on `117` against `118`. The flash of `0x34` falls to step `2` early ([open thread](../../reference/open-rev-eng-threads.md#a-summons-opening-on-mednafen)).

Glare's `cast` row is the score, not the cast: the cast alone reads `0.996`. Fitted note by note against the recording (`scripts/ci/audio-note-fit.py`), its `537` notes key on the render's sample: the per-flush offset reads `-0.04 + 0.063` a staged voice with a scatter of `0.62` samples, and `0.156 / ratio` against pitch.
What the render loses (`0.975` as rendered, `0.996` with every note at its own offset) is not a vsync: the whole-window lag holds at `0` across every quarter-second, and the fit's few whole-vsync moves are long looped tones and notes under the cast, where the fit locks on a period.
It is nine flushes between `3.3` and `8.3` s (vsyncs `202`, `234`, `244`, `307`, `308`, `317`, `380`, `474`, `495`), each keyed `28` to `34` samples *ahead* of the rest, every note of the flush alike; every flush before the cast's voice and after it fits at `0`. Moving those nine by `-31` samples lifts the score's half-second median from `0.823` to `0.934` against the whole recording.
They are the calc running ahead of the vblank's usual stage while the CD-XA voice plays ([the calc's place in the vblank](#the-calcs-place-in-the-vblank)); Theeder's and Nighto's casts show the same `-31`-sample flushes inside their voices. The port keys every flush at the usual stage.

## The calc's place in the vblank

`SsSeqCalc` is not libetc's `VSyncCallback`: the SEQ start `0x80062C80..0x80062D38` reads the tick word at `0x8007A91A` (`0` in every state, the vblank), replaces interrupt `0`'s callback through `FUN_8005FDB8` (`InterruptCallback`, `jal` at `0x80062D30`) with the chain `FUN_80062D98`, and keeps the old one at `0x8007A914`.
The chain calls that old callback, libetc's vsync handler `FUN_80060550` (the `VSync` count `0x8007A894`, then the eight `VSyncCallback` slots `0x8007A874..`, of which Legaia fills one, the rumble tick `FUN_80018DB0`), and then the calc through the word `0x8007A910`. libetc's dispatcher `FUN_8005FFFC` services every pending interrupt bit in order and loops while any stays pending.
So the flush's place in its vsync is the dispatcher's. A PCSX-Redux run over Theeder's cast from `theeder_pre_cast_vs_gobu_gobu` ([`autorun_vblank_chain.lua`](../../../scripts/pcsx-redux/autorun_vblank_chain.lua), `1400` vsyncs) enters the chain `16.6`k cycles after the vblank on every vsync outside the voice, behind the BIOS's own handlers between the exception vector and the dispatcher.
Inside the voice (vsyncs `506..1336`, the clip's span) it enters about half the time `0.5` to `1.6`k cycles after it, with no exception taken at the vblank: the dispatcher was already looping on the CD interrupt the clip's reading raises, and took the vblank bit there. Mednafen's recordings carry the same two places, `~31` samples (`~23.8`k cycles) apart.
Which vsyncs fall early is whether the vblank asserts inside the CD poll's service. A mednafen state saved frame by frame stands on the vblank's assertion ([`frame-cost-film.py`](../../../scripts/mednafen/frame-cost-film.py), column `in_irq`: the CPU's status word with its interrupts held). Over the stepped stretches of Glare's and Theeder's casts, every note flush the fit places `31` samples early follows a vblank that asserted in an exception (`9` of `9`), and none of the `59` flushes it places on time does.

The polls are the [CD stop watch](../battle-stage-camera/frame-cost-cd.md#the-cd-stop-watch)'s, issued back to back from inside each completion, about twenty a frame on mednafen. While they run, the vblank lands in one on `.29` of Glare's vsyncs and `.27` of Theeder's, and frame to frame those landings are independent: after one in a poll the next vsync's rate is `.23` and `.28`, after one outside it `.32` and `.27`.

The chain is not predictable in the port, and the reason is measured. Mednafen times each command `10500 + rand(0, 3000) + 1815 + 8500` cycles to its interrupt ([emulator timing](../../tooling/emulator-timing.md#cd-response-psxcdccpp)), drawn from a generator the state saves (`PSX_PRNG`). Stepping that generator from one frame's state to the next takes `19` to `22` accepted draws, one a command.
Given the exact draws, the best constant service time (`5.9`k cycles from interrupt to the next command) plus a vblank hold (`32`k) still predicts the next frame's pending interrupt with a median error of `2.0`k cycles (Theeder `1.4`k), with tails past `20`k. The window that keys a vsync early is about a quarter of a `28`k-cycle poll period.
The error is the service time's own variation (the frame's masked sections and the calc's work, `4.3` to `7.8`k cycles a poll averaged over a frame), which no figure the port carries can supply. The port keys every flush at the usual stage. Grade `disassembly` for the chain, `capture` for the two places and the law.

Two facts of Call Wave (`zeto_call_wave_mid_cast`), both from the disassembly and both confirmed by the recording:

- **The voice is Call Wave's own branch's.** PROT 0946's arm 0 forks on the caster's latch: clear, Call Wave's branch calls `0x150` (`XA11` channel `0`); set, Big Wave's calls `0x151` (channel `1`), and a head cue scan reads the first call laid out, Big Wave's. The recording's residual places `XA11` channel `0` at correlation `0.995`, channel `1` at `0.03`. PROT 0953 has the same shape (the charge `0x159`, the punch `0x15A`); the port resolves both branches ([cast module](../cast-module.md#the-cast-voice-cd-xa)).
- **Call Wave lands no hit.** Its branch never reaches the module's one damage site ([cast module](../cast-module/camera-capture-band.md)), so no knockback cues (`0x23B`, three of `0x18`) sound on its target; the recording holds the score alone there.

Over the six seconds the per-second levels sit within `0.15` dB, and second six at `-0.4` dB. The first second keeps `+0.65` dB in its first `100` ms, which is the recorder's start: the track channel skips that window for the same reason.

<a id="the-mix-channel"></a>

## The `mix` channel: what the player hears

Every other channel stands something of the state's under the engine: its score, its SPU, its held voices. The `mix` channel stands nothing. The child plays on from the seeded state with both buses open (`LEGAIA_DIAG_AUDIO_WAV_BUS=all`) for as long as the recording, through whatever the state leads into with no input: a fight's end and the field's return, a cutscene's fade into its next scene, a minigame's front end.
Its score and its scene changes are the engine's own, so no waveform lines up with the recording's; each second is compared on its band envelopes (four bands and both sides, twenty a second) at its own best lag. `mix_within` is the share of seconds within `2.5` dB and `mix_lag` the widest lag among them.

A score that starts late is late in every second after it, and each second is read over two, so a true lag is one its neighbours share. A second whose best lag stands alone (more than `0.1` s from both neighbours') has found a bar that repeats: it is read at the nearest shared lag, and the driver says so.

| State | `mix_within` | `mix_lag` | What it crosses |
|---|---|---|---|
| `noa_levelup_fight_pre` | `0.84` | `0.10` s | the battle score's ramp, the close and the field track's head |
| `rim_elm_gimard_seru_capture_after` | `0.91` | `0.10` s | the same from a scripted fight, with the river behind it |
| `minigame_muscle_dome` | `1.00` | `0.10` s | the ROUND card's line, silence, the battle theme |
| `minigame_baka_fighter` | `1.00` | `0.10` s | the duel's theme |
| `new_game_cutscene_intro_a` | `1.00` | `0.10` s | the prologue |
| `vahn_walks_out`, `rim_elm_zoom_intro` | `1.00`, `1.00` | `0.05`, `0.15` s | Rim Elm's opening: the river alone, then the town's track over it |

A battle end is read from its score's ramp on, because a replay stands anywhere in the fight's score. Both returns' fields open within `0.1` s of mednafen's, on the [seeking drive's reads](../cutscene/credits-hold.md#a-return-on-a-seeking-drive).
Three seconds at the Gimard field's head (`17` to `19`) fit best alone, at `+1.40`, `-0.15` and `-1.25` s; every second from `20` on fits at `0.05` s, and at the shared lag `18` and `19` stand within `1.9` dB.

Seconds `16` and `17` are out of it for one cue the replay plays and retail does not, `0x24B` on the first field frames. `town0b` `P1[7]` calls it (`36 00 80 4B 02`), commits the fight (`3E 00 02`) and then parks its actor off the map (`23 7F 7F`); a state taken inside the fight holds no such record to resume, so the replay's Gimard still stands by the player and speaks again.
A fight walked into plays the cue once, ahead of it (`town0b_battle_softlock.rs`, `the_gimard_is_gone_and_silent_after_its_fight`).

<a id="the-round-cards-line-waits-for-the-sled"></a>
