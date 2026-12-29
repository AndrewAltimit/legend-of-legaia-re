# Engine audio: the sequencer

Part of [audio](../audio.md): the port's `Sequencer`, the tempo, bend, loop and volume rules it
reproduces, and the engine's own mix settings.

`legaia-engine-audio::Sequencer` replaces the [SsAPI sequencer](sequencer.md) at run time. Its
surface mirrors `SsSeqOpen` / `SsSeqPlay` / `SsSeqClose` / `SsSeqSetVol` without copying any Sony
bytes:

| Method | Maps to |
|---|---|
| `Sequencer::new(seq, bank)` | `SsSeqOpen` - bind one SEQ + one VAB bank, allocate channel state |
| `Sequencer::tick_sample(spu)` | production playback clock - advance exactly one SPU sample (44.1 kHz) |
| `Sequencer::tick_us(spu, dt_us)` | wall-clock / per-frame poller (parity oracles, tests) - converts µs to whole samples with a carry |
| `Sequencer::set_master_vol(vol)` | `SsSeqSetVol` master |
| `Sequencer::set_loop_to(idx)` | a viewer's repeat-at-end loop point ([loop points](#loop-points)) |
| `Sequencer::stop(spu)` | `_SsSeqCtrl(mode=1)` - silences and freezes |
| `Sequencer::rewind_to(idx, spu)` | `SsSeqRewind` |

Voice allocation is the retail scan ([voice allocator](sequencer-voices.md#voice-allocator--key-onoff-flush-the-middle-tier)). Each voice carries a `VoiceNote` record (program, tone, key, channel, velocity, keyed pan), which the note-off, bend and volume walks match the way retail's driver records are matched ([a note-off goes by program and key](sequencer-voices.md#a-note-off-goes-by-program-and-key-not-by-channel)). Tempo events override the running tempo at the event's absolute tick, as libsnd's mid-stream `0xFF 0x51` does.

<a id="the-tempo-a-track-actually-plays-at"></a>

## Playback tempo

The port plays a track at retail's rate, which differs slightly from the written tempo. Retail
clocks a track in vsyncs: each `SsSeqCalc` spends an integer budget of tenths of a tick, rounded
differently by the SEQ open and the tempo meta, so a track plays at `budget * 6` ticks a second
([tempo in retail](sequencer.md#where-wall-clock-tempo-becomes-an-integer-tick-step)).

`Sequencer` uses that rate by default (`seq_calc::retail_effective_us_per_qn`) and keeps the
header's rounded BPM until a tempo meta fires (`seq_calc::retail_effective_header_us_per_qn`). The
rounding matters: at the truncated rate battle theme `2026` drifts a frame late every hundred
vsyncs against a key-on census of a battle state, and at the rounded rate `166` of its `167` notes
fall within a frame. `Sequencer::set_exact_tempo(true)` plays the score as written, on the sample
clock. The port's frame is a flat 60 Hz; the console's own vsync is a little under that.

Once per `FLUSH_SAMPLES` the `Sequencer` spends one vsync's budget as `FUN_800639A0` does
(`seq_events::pump_delta_time` is the standalone port):

1. A wait that outlives the budget shrinks by it.
2. Otherwise events fire until the accumulated waits reach the budget. The budget is read again
   after every event, so a tempo meta takes effect in its own vsync, and the overshoot carries
   over.
3. The period's key-ons are written ([voice
   allocator](sequencer-voices.md#voice-allocator--key-onoff-flush-the-middle-tier)).

`s3_rimelm_freeroam` matches all `292` census key-ons and `rugi` all `201`. Firing each event on
its own sample would move notes near a vsync boundary into the neighbouring flush after any tempo
change. No shipped track reaches the tempo slide, whose budget is floored and not rounded.

<a id="pitch-bend-0xen"></a>

### Pitch bend

A bend changes the pitch of the notes that are sounding and is not remembered, so the next note
keys at its own pitch. The score has thousands of `0xEn` events in a handful of music banks
(`engine-audio/tests/real_seq_expressive_events.rs`), and retail **stores no wheel**. The decoder
skips the first operand; `FUN_8006166C` passes the second to `FUN_80067C1C`, which scans every
voice through `FUN_80067A1C`, and writes only the cursor and the next wait. A port that keeps the
wheel plays wrong notes: track `2026` glides channel 0 down to wheel `0x0F` and never recentres,
so the channel's every later note would be nine semitones flat (`party_battle_gobu_gobu`'s voices
read `0x80E`, not `0x4C2`).

`FUN_80067A1C` selects voices by the driver record (`0x801CDB50 + voice*0x36`): sequence, VAB and
program. It does not test the channel or the held state, so another channel on the program and a
releasing voice bend too, but a voice a cue took (record sequence `0x21`) does not.

The pitch is the note's through the tone's own range: `+pbmax` semitones at wheel `0x7F`, `-pbmin`
at `0`, the remainder passed to `FUN_80066E50` as `fine` in 1/128 semitones. Below centre the arm
is `key + whole - 1` with `fine + 0x7F` whatever the range, so a `(0, 0)` tone still drops a
sixteenth of a semitone there. A bend between a note's staging and its flush reaches the shadow
pitch register, so that note keys bent. Port: `Sequencer::bend_program`, `VabBank::bent_pitch`,
over a per-voice `VoiceNote` (`VoiceNote::staged_wheel`).

A disc-wide tone census (`engine-audio/tests/real_vab_tone_attributes.rs`) gives the ranges: the
common non-zero range is 2 semitones, with a few tones at 4/12/24/40. Vibrato (`vibw`/`vibt`) and
portamento (`porw`/`port`) are zero on every tone, so the voice model needs no LFO. Channel and
polyphonic aftertouch (`0xDn` / `0xAn`) are parsed, but the retail score never emits them.

### Loop points

A score's loop is written in the stream, and the port keeps the count that retail's handlers keep.
A Loop Start with a count (a data entry or an NRPN LSB) repeats from the last Loop Start, and an
uncounted one runs on. End-of-track stops the score, because the field BGM attach plays with a
count of `1` ([`formats/seq.md`](../../formats/seq.md#loop-markers)). The rewind resets the
integer sample-clock, so the looped body fires on the same sample offsets every pass.
`set_loop_to` is a viewer's choice to repeat a score at its end.

`render_bgm_loop_region` renders one **seamless loop period** off-line for the site's minigame
pages. It runs until the second rewind by `Sequencer::loop_count`, a monotonic counter bumped by
every `rewind_to`, and returns the trimmed PCM plus the `[loop_start, loop_end)` sample offsets.
The playhead tick cannot mark the boundary, because on a zero-delta EOT it peaks and resets inside
one sample. The site plays the result as an `AudioBufferSourceNode` with `loopStart`/`loopEnd` on
that period.

The render builds its SPU as the live mixer core `StreamResampler` (behind cpal, WebAudio and the
test sink) does: `Spu::new()` plus `set_retail_reverb()`, without which the score renders dry. It
then equals the live core sample for sample at the interpolator's two-sample lag
(`test_sink::the_pre_render_path_matches_the_live_mixer_core`).

<a id="controller-census"></a>

### Controllers in the score

A disc-wide sweep of every SEQ-bearing PROT entry
(`engine-audio/tests/real_seq_expressive_events.rs`) shows which control changes the retail score
emits:

| Controller | Use |
|---|---|
| CC7 (channel volume), CC10 (pan) | most of the events |
| CC99 | **only** the two loop-marker values 20 and 30 |
| CC6 (Data Entry) | the loop's count, a constant 127, on most scores |
| CC98 (the NRPN LSB) | the same count on `2057`, `2072` and `2073` |
| CC11 (expression), CC91 (reverb depth) | **absent** |

Retail's two handlers store the count alike, so both forms loop for good
([`formats/seq.md`](../../formats/seq.md#loop-markers)). Reverb sends are not in the score: the
reverb is a fixed global network (Studio C, master-on) whose per-voice send comes from the keyed
tone ([reverb](libspu.md#per-voice-reverb-send-is-the-tones-mode-bit-2)).

<a id="dynamic-channel-expression-cc7-volume--cc10-pan"></a>

### Volume and pan

Volume and pan change during notes: most CC7 events fire while a note is already sounding. A
voice's volume is [the sequencer path of
`FUN_80067550`](sequencer.md#voice--mixer-audible-output-critical-path) in retail's order and
integer steps (`Sequencer::note_volume`):

1. CC7 folded into the **velocity**: `FUN_80066308` stages `vel * chvol / 127` (the channel record's `+0x60 + ch * 2`);
2. the head, `vel * bank_mvol * 0x3FFF / 0x3F01`, then `* prog_mvol * tone_vol / 0x3F01`;
3. the **sequence volume** (`+0x58` / `+0x5A`) per side, `/ 0x7F`. It is `107` for every BGM
   sequence: `FUN_8002614C` passes `(DAT_8007B6EC << 15) >> 16` = `(215 << 15) >> 16` to
   `FUN_80064890` per sound-source record (`sequencer::RETAIL_BGM_SEQ_VOL`);
4. the tone, program and channel pans, each attenuating its far side by `pan / 63` or `(0x7F - pan) / 63`;
5. the square taper `v * v / 0x3FFF`.

A mid-note CC7 or CC10 re-runs the chain for every voice of the channel's program (`Sequencer::remix_program`), as [`FUN_8006861C`'s walk](sequencer-voices.md#a-volume-or-pan-move-walks-the-records-too) does.

<a id="a-sequence-volume-change-re-volumes-the-held-notes"></a>

### Sequence volume and held notes

A change of sequence volume applies to the notes already sounding, so a note held while a summon
lowers the music (a **duck**) comes down with it. `SsSeqSetVol` (`FUN_80064890`) on a playing
slot, and every step of its slide, runs `FUN_80067E9C`. It writes the new `+0x58` / `+0x5A` and
then recomputes every voice the sequence owns (`0x80067F4C..0x800683A0`, the loop over the
`0x801CDB50` records matching the owner key). `Sequencer::set_master_vol` does the same at the
next flush (`remix_all`).

<a id="what-the-voices-measure"></a>

### Comparison with retail states

Every sounding sequence voice in the save library matches the engine: its pitch, ADSR words,
volumes and reverb send are ones the engine programs for that track at that volume. The library
holds mednafen and PCSX-Redux states.
`parity/tests/mednafen_voice_parity.rs` pairs every state with a sounding sequence voice (field,
town, battle, summon, minigame, menu and ending). It reads the track off the state: the owner
key's sequence record holds the score's start at `+0x04`, and the `music_01` entry carrying those
bytes under the VAB header in the note's slot names it (`2044` / `2063`, `2013` / `2071` and
`2070` / `2074` share scores). The sequence volume (`+0x58`) and mono (`_DAT_801CE330`) come from
the state as well. The comparison follows these rules:

- **The engine trace covers the score twice.** Channel state such as a pan or a CC7 carries across
  the loop point, so a track's second pass keys notes its first never does (`2009` under
  `cort_evil_seru_magic_mid_cast`). `build_pinned_track_trace` stops two loops in.
- **A ramping duck reads one step behind.** In a state captured mid-ramp the voices hold the
  record's previous volume (`104` where `+0x58` already reads `103`), because the SPU registers
  trail the staged shadow `FUN_80067E9C` writes by one flush. A ducked record accepts its
  neighbouring volume; an un-ducked one does not.
- **A timed release is replayed.** A record with a running or finished decrescendo (`+0x9C` its
  length, `+0xA0` the ticks left) is compared with the port's own slide after the same number of
  ticks. A stopped track (`+0x98` bit 0 clear) is at volume 0 and is left out.
- **A dropped layer clears voice 0's second ADSR word.** The store at `0x80066D74` does it, so voice
  0 may read 0 there with the rest of its registers unchanged.
- **PCSX-Redux keeps no envelope on the emulated clock.** libsnd reads back a level that does not
  fall, so it continues to bend and pan a voice that is already silent on a console. Such a voice
  reaches a pitch and pan that no sounding note has. The test counts these separately, compares only
  their ADSR words and reverb send, and fails if they exceed one voice in a hundred. A PCSX-Redux
  voice whose registers differ from the staged shadow (`0x801CE080`) was caught between two flushes
  and is skipped.

<a id="the-ducks-volume-is-the-level-halved"></a>

### Volume under a duck

The sequence volume is the audio level halved. In the library states each playing record's `+0x58`
equals the applied audio level `DAT_8007B6EC` halved: `105` for `210`, `103` for `207`, `80` for
`161`. Every site that turns a level into a sequence volume halves the word (`(level << 15) >> 16`
in `FUN_80019898` / `FUN_8002614C`, `sra 1` in `FUN_80026478` / `FUN_800243F0`), so the level
loses its low bit first. A `107 * level / 215` scaling rounds an even level one unit too low.
Port: `duck::ducked_master_vol`.

<a id="the-bgm-plays-the-level-one-frame-back"></a>

### Level timing

The music follows the audio level one frame late. `DAT_8007B6EC` is `gp+0x3D4`, the last level
applied. The per-frame driver `FUN_8001698C` compares it with the target level `_DAT_8007B910`
(`gp+0x5F8`) at the top of each frame. On a change it stores the target there (`sw a0,0x3d4(gp)`
at `0x80016A30`) and calls `FUN_8002614C(level >> 1)`, which sets every sound source's sequence
volume. The action SM steps the target later in the same frame, so the applied level trails it by
one frame's step.

A PCSX-Redux write watch over a summon
([`autorun_audio_level_watch.lua`](../../../scripts/pcsx-redux/autorun_audio_level_watch.lua))
logs that one store once per vsync of the ramp, with `+0x58` following the applied word halved.
The mednafen summon states, captured where a frame spans more than one vsync, read the target two
or three units ahead.

Port: `AudioDirector::level_frame`. The vsync that opens a game frame applies the level it finds,
and the passes of that frame store into it afterwards. A battle on step `4` therefore steps the
music once every four vsyncs, by four units down or eight up, as retail's recordings do.

<a id="monaural"></a>

### Monaural option

The options screen's "Sound: Monaural" plays each voice at the larger of its two volumes on both
sides, not at their average (`_DAT_801CE330 == 1`, `0x800677F4..0x80067818`; every voice of a
mono-mode state reads `L == R == max`). `SsSetMono` (`FUN_80068C5C`) is a single `sh` of the flag.
Only the voice-volume paths read it: the key-on chain `FUN_80067550`, the channel remix
`FUN_80066F4C`, the sequence-volume set `FUN_80067E9C` and the utility key-on `FUN_8006861C`, each
with the same `sltu` / `move` fold.

Nothing changes the CD input volume or the reverb return, so in retail mono mode XA voice and FMV
audio keep their stereo image and the Studio C wet signal stays two-channel. `Spu::mono` applies
the fold at mix time (`AudioSink::set_mono`), and that is all the Monaural row does in the port.

<a id="full-downmix-engine-only"></a>

## Engine mix settings

These have no retail counterpart, and each leaves the mix bit-identical at its neutral value.

### Full downmix

The options file's `downmix_mono` ("Mono output" in the launcher and play page) averages the
finished mix (voices, reverb return and XA) into both channels for a single speaker. It is
independent of the Monaural row, and off is retail. It runs inside the shared mixer core
(`AudioSink::set_downmix`), so cpal and Web Audio apply it alike. The cpal callback averages a
one-channel device either way.

<a id="bgm--sfx-buses-engine-only"></a>

### Music and effects volume

Retail has one SPU mix. The engine tags each voice at key-on by who keyed it
(`PitchPath::Sequencer` → `VoiceBus::Bgm`, `PitchPath::Cue` → `VoiceBus::Sfx`), and
`Spu::bus_gain` scales it before the dry sum and the reverb send. The config file's `bgm_volume` /
`sfx_volume` (`0..=10`, linear, level 8 = unity) set the two gains through
`AudioSink::set_bus_volumes` on both play hosts. At the default the mix is bit-identical to the
single-bus one. XA streams use neither bus.

<a id="master-volume-engine-only-desktop-hosts"></a>

### Master volume

`AudioSink::set_master_volume` scales the finished frame (voices, reverb, XA) after the downmix,
`0..=100` percent. Unset, it renders at unity, which is the level every parity oracle measures.
The native play window applies the options file's `master_volume` (default `25`,
`DESKTOP_MASTER_VOLUME_DEFAULT`), and Legaia Explorer and the asset viewer start their previews
there. The browser play page puts the same option on `WebAudioOut`'s gain node (`play_page_gain`:
`pct / 100`, with the site trim `WEB_MASTER_TRIM` divided back out); the minigames page and the
viewer keep the site trim alone.

<a id="timebase"></a>

## Clock

The production path ticks the sequencer once per SPU sample (`tick_sample`), so the music clock is
locked to the audio clock. Under `set_exact_tempo(true)` timing is an **exact integer
accumulator** in units of `sample × ppqn × 1_000_000`: an event of delta `d` fires when the
accumulator reaches `d × tempo_us × 44100`. It uses no per-tick float, so a long track does not
drift and the replay oracle is bit-deterministic. The header tempo is a 240 BPM placeholder that
the first body `0xFF 0x51` overrides ([`formats/seq.md`](../../formats/seq.md)).

### Keeping step with the game

Retail clocks the score and the game off one vsync. A host has two clocks, the output device's
and the display's, and they part: a display that is not quite 60 Hz runs the game at its own pace
([ticks per display frame](../engine/runtime.md)), and a frame that blocks costs the game the time
and the device none. A dance lesson counts its beats in game ticks, so it would leave its own song.

Both hosts report the ticks of every display frame (`AudioSink::follow_game`), and
[`score_clock`](../../../crates/engine-audio/src/score_clock.rs) keeps how far the score stands
from them since it started. Past 0.03 s the sequencer's clock slows or quickens by at most 3 %
until the distance closes. Only the score's tempo moves; pitch, voices and CD clips run at the
device's rate. On a steady 60 Hz display every sample ticks the sequencer once, so the mix is
sample for sample the one of a host that reports nothing. At 59 and 61 Hz the score stays within
0.07 s of the game over ten minutes, while an uncorrected score ends 8 to 9 s away.

When the window's frames stop for half a second, its whole mix fades out and waits for the next
frame, movie sound included. The page mixes on the thread that stalls, so its sound stops there by
itself. `crates/engine-shell/tests/frame_pacing_disc.rs` measures both hosts on a scripted clock.

Implementation: [`crates/engine-audio/src/sequencer.rs`](../../../crates/engine-audio/src/sequencer.rs) and its `sequencer/` submodules; the unit tests use synthetic SEQs and a stubbed `VabBank`, and the disc-gated tests named above run it over real scores.
