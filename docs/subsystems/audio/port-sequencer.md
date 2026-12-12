# Engine audio: the Sequencer port

Part of [audio](../audio.md): the port's `Sequencer` and the tempo a track actually plays at.

The `legaia-engine-audio::Sequencer` is the runtime side of the SsAPI
sequencer cluster above. Surface mirrors `SsSeqOpen` / `SsSeqPlay` /
`SsSeqClose` / `SsSeqSetVol` without copying any Sony bytes:

| Method | Maps to |
|---|---|
| `Sequencer::new(seq, bank)` | `SsSeqOpen` - bind one SEQ + one VAB bank, allocate channel state |
| `Sequencer::tick_sample(spu)` | production playback clock - advance exactly one SPU sample (44.1 kHz) |
| `Sequencer::tick_us(spu, dt_us)` | wall-clock / per-frame poller (parity oracles, tests) - converts µs to whole samples with a carry |
| `Sequencer::set_master_vol(vol)` | `SsSeqSetVol` master |
| `Sequencer::set_loop_to(idx)` | external loop-point fallback (`_DAT_801CD2C0[i] + 0x98` repeat bit equivalent) for tracks with no in-stream markers |
| `Sequencer::stop(spu)` | `_SsSeqCtrl(mode=1)` - silences and freezes |
| `Sequencer::rewind_to(idx, spu)` | `SsSeqRewind` |

Voice allocation is the retail scan
([voice allocator](sequencer-voices.md#voice-allocator--key-onoff-flush-the-middle-tier)). The
sequencer tracks `(channel, key) → voice` so the matching key-off can
shut down the right slot. Tempo events from the SEQ override the running
tempo at the event's absolute tick (matching libsnd's mid-stream
`0xFF 0x51`).

## The tempo a track actually plays at

Retail does not clock a track in samples. A tempo set - the SEQ open
`FUN_80062410` (`0x8006265C..0x80062738`) and the tempo meta `FUN_80061954`
(`0x800619D4..0x80061AF4`), which share one tail - stores an integer BPM and
installs a budget of tenths of a tick
per call, `resolution * bpm * 10 / (divisor * 60)` **rounded to nearest**
(the remainder is compared against `(divisor * 15) << 1`; a half rounds down).
The pump spends that budget once per `SsSeqCalc` and carries the overshoot,
so the rate is exact in the budget and only the rounding is lost. The
divisor `0x801CD2BC` reads `60` in every catalogued save state - the libsnd
per-vsync tick mode. (The tempo *slide* `FUN_800649B0` recomputes the same
budget with a floor rather than a rounding; no shipped track reaches it
through the engine.)

The two paths derive that BPM differently. The tempo meta truncates
`60000000 / us_per_qn` (`div` / `mflo` at `0x800619D4`). The SEQ open rounds the
**header** tempo to nearest: it increments the quotient when the remainder
exceeds `tempo / 2` (`0x800625CC..0x800625E4`). A track whose header tempo is
its only tempo plays at the rounded BPM - the battle theme `2026` (PROT
`1014`, 421052 us/qn, 142.5 BPM) opens at `143` and a budget of `191`, not the
truncated `142` and `189`. Played at the truncated rate it drifts a frame late
every hundred vsyncs against a key-on census of a battle state; at the
rounded rate `166` of its `167` notes land within a frame. `Sequencer` keeps
the header's rounding until a tempo meta fires
(`seq_calc::retail_effective_header_us_per_qn`).

So a track runs at `budget * 6` ticks a second, not at its written tempo.
Over the disc's `music_01` scores the two differ by `0.44 %` on average
(tempos weighted by occurrence); `120` BPM and every tempo whose budget divides
evenly are exact, `80` BPM plays at `80.25`, and the slow tempos the scores
end on drift furthest - `24.83` BPM truncates to `24` and plays `3.4 %` slow.
`Sequencer` plays the retail rate by default
(`seq_calc::retail_effective_us_per_qn`); `Sequencer::set_exact_tempo(true)`
plays the score as written. The port's frame is a flat 60 Hz, which is the
rate the budget is spent at here; the console's own vsync is a little under
that. Retail fires an event at the first `SsSeqCalc` after it falls due and
writes its key-on at that call's flush, so every onset lands on a vsync. The
`Sequencer` runs the same pump: once per `FLUSH_SAMPLES` it spends one vsync's
budget the way `FUN_800639A0` does (`seq_events::pump_delta_time` is the
standalone port) - a wait that outlives the budget shrinks by it; otherwise
events fire until the accumulated waits reach the budget, re-read after every
event so a tempo meta retunes the vsync it lands in, and the overshoot carries
- then writes the period's key-ons
([voice allocator](sequencer-voices.md#voice-allocator--key-onoff-flush-the-middle-tier)).
With the pump, `s3_rimelm_freeroam` matches all `292` census key-ons and
`rugi` all `201`; firing each event on its own sample instead moves notes near
a vsync boundary into the neighbouring flush after any tempo change.
`set_exact_tempo(true)` keeps the sample clock at the written tempo.

### Pitch bend (`0xEn`)

The retail score uses pitch bend - the corpus sweep
(`engine-audio/tests/real_seq_expressive_events.rs`) finds thousands of `0xEn`
events concentrated in a handful of music banks - and retail **stores no
wheel**. The decoder skips the first operand unread; `FUN_8006166C` reads the
second and hands it to `FUN_80067C1C`, which scans every voice through
`FUN_80067A1C`; the handler's only writes are the cursor and the next wait. So
a bend re-pitches what is sounding and is gone, and the next note on the channel
keys at its own pitch whatever the score last bent to. Track `2026` glides
channel 0 down to wheel `0x0F` and never recentres; a port that held the wheel
played the channel's every later note nine semitones flat
(`party_battle_gobu_gobu`'s voices read `0x80E`, the port's `0x4C2`).

`FUN_80067A1C` selects by the voice's driver record, `0x801CDB50 + voice*0x36`:
the sequence, the VAB and the program. Not the channel, and not whether the note
is held, so another channel on the program and a releasing voice bend too; a cue's
record names sequence `0x21`, so a voice a cue took does not. The pitch is the
note's, through the tone's own range: `+pbmax` semitones at wheel `0x7F`, `-pbmin`
at `0`, the remainder passed to `FUN_80066E50` as `fine` in 1/128 semitones. Below
centre the arm is `key + whole - 1` with `fine + 0x7F` whatever the range, so a
`(0, 0)` tone still drops a sixteenth of a semitone under its note there. Port:
`Sequencer::bend_program`, `VabBank::bent_pitch`, over a per-voice `VoiceNote`.

A bend between a note's staging and its flush reaches the shadow pitch register
the flush writes, so that note keys bent (`VoiceNote::staged_wheel`).

A disc-wide tone census (`engine-audio/tests/real_vab_tone_attributes.rs`) pins
the ranges: the common non-zero range is 2 semitones, with a few tones at
4/12/24/40; vibrato (`vibw`/`vibt`) and portamento (`porw`/`port`) are zero on
every tone, so the voice model needs no LFO.

Channel and polyphonic aftertouch (`0xDn` / `0xAn`) are parsed but the
expressive-event sweep confirms the retail score never emits them, so they
have no consumer to drive.

### Loop points

SEQ loop markers are read from the stream, with the count retail's
handlers keep: a Loop Start with a count (a data entry or an NRPN LSB) repeats from
the last Loop Start, an uncounted one runs on, and end-of-track stops the score, because the field
BGM attach plays with a count of `1`
([`formats/seq.md`](../../formats/seq.md#loop-markers)). The rewind resets the integer
sample-clock, so the looped body re-fires on the same sample offset every pass.
`set_loop_to` is a viewer's choice to repeat a score at its end.

`Sequencer::loop_count` exposes a monotonic rewind counter (bumped on every
`rewind_to`), and `render_bgm_loop_region` (in `legaia-engine-audio`) uses it
to render one **seamless loop period** off-line: it renders until the second
rewind and returns the PCM trimmed to that boundary plus the
`[loop_start, loop_end)` sample offsets. The playhead tick alone cannot mark
the boundary - on a zero-delta EOT the tick peaks and resets inside a single
sample. The site plays the result as an `AudioBufferSourceNode` with
`loopStart`/`loopEnd` set to one true period, so minigame BGM repeats without
a seam. An off-line render has to build its SPU the way the live mixer core
does (`StreamResampler`, which every output drives: cpal, WebAudio and the
test sink): `Spu::new()` plus `set_retail_reverb()`. A bare `Spu::new()`
renders the score dry. With the reverb installed the pre-render equals the
live core sample for sample (at the interpolator's two-sample lag;
`test_sink::the_pre_render_path_matches_the_live_mixer_core`).

### Controller census

A disc-wide sweep of every SEQ-bearing PROT entry
(`engine-audio/tests/real_seq_expressive_events.rs`) fixes which control
changes the retail score actually emits: CC7 (channel volume) and CC10 (pan)
carry the bulk; CC99 carries **only** the two loop-marker values 20 and 30
(so the loop handler drops nothing); and the loop's count is a constant 127,
carried by CC6 (Data Entry) on most scores and by CC98 (the NRPN LSB) on
`2057`, `2072` and `2073`. Retail's two handlers store it alike, so both
loop for good ([`formats/seq.md`](../../formats/seq.md#loop-markers)). Notably **absent**: expression (CC11)
and reverb-depth (CC91). So per-channel volume swells and reverb sends are not
encoded in the SEQ stream - consistent with reverb being a fixed global
network (Studio C, master-on) whose per-voice send comes from the keyed tone,
not from the score ([reverb](libspu.md#per-voice-reverb-send-is-the-tones-mode-bit-2)).

### Dynamic channel expression (CC7 volume + CC10 pan)

Volume and pan are
the two most-used controllers, and both are **dynamic** - the score swells
volume and pans voices around mid-note, not just at note-on (a corpus sweep
finds the majority of CC7 events fire while a note is already sounding). A
voice's volume is the sequencer path of `FUN_80067550` end to end, in retail's
order and integer steps (`Sequencer::note_volume`):

1. CC7 folded into the **velocity**: `FUN_80066308` stages `vel * chvol / 127`
   (the channel record's `+0x60 + ch * 2`) as the velocity the chain reads;
2. the head, `vel * bank_mvol * 0x3FFF / 0x3F01`, then
   `* prog_mvol * tone_vol / 0x3F01`;
3. the **sequence volume** (`SsSeqSetVol`, the record's `+0x58` / `+0x5A`)
   per side, `/ 0x7F`. The game gives every BGM sequence `107`:
   `FUN_8002614C` passes `(DAT_8007B6EC << 15) >> 16` = `(215 << 15) >> 16`
   to `FUN_80064890` for each sound-source record
   (`sequencer::RETAIL_BGM_SEQ_VOL`);
4. the tone, program and channel pans, each attenuating its far side by
   `pan / 63` or `(0x7F - pan) / 63`;
5. the square taper `v * v / 0x3FFF`.

A mid-note CC7 or CC10 re-runs the whole chain for every sounding voice on the
channel (`remix_channel`), as libsnd's re-key does.

### A sequence-volume change re-volumes the held notes

`SsSeqSetVol`
(`FUN_80064890`) on a playing slot, and every step of its slide, runs
`FUN_80067E9C`, which writes the new `+0x58` / `+0x5A` and then recomputes
every voice the sequence owns (`0x80067F4C..0x800683A0`, the loop over the
`0x801CDB50` records matching the owner key). A note held across a summon duck
therefore comes down with the duck; it does not keep the volume it keyed at.
`Sequencer::set_master_vol` does the same at the next flush (`remix_all`).

### What the voices measure

Every library mednafen state with a sounding
sequence voice is paired with the engine (`parity/tests/mednafen_voice_parity.rs`):
the track is read off the state itself - the owner key's sequence record holds
the score's start at `+0x04`, and the `music_01` entry carrying those bytes
under the VAB header installed in the note's slot names it (`2044` and `2063`
share a score, as do `2013` / `2071` and `2070` / `2074`) - and so are the
sequence volume (`+0x58`) and mono (`_DAT_801CE330`). Over 94 states, field,
town, battle, summon, minigame, menu and ending, every sounding sequence voice's
pitch, ADSR words, left and right volume and reverb send is one the engine
programs for that track at that volume. Two conditions are load-bearing:

- **The engine trace covers the score twice.** Channel state - a pan, a CC7 -
  carries across the loop point, so a track's second pass keys
  notes its first never does (`2009` under `cort_evil_seru_magic_mid_cast`).
  `build_pinned_track_trace` stops two loops in.
- **A ramping duck reads one step behind.** In a state captured mid-ramp the
  voices sit at the record's previous volume (`104` where `+0x58` already
  reads `103`): the SPU registers trail the staged shadow `FUN_80067E9C`
  writes by one flush. A ducked record accepts its neighbouring volume; an
  un-ducked one does not.

### The duck's volume is the level halved

The same states pin the duck law:
each playing record's `+0x58` equals the applied audio level `DAT_8007B6EC`
halved, `105` for `210`, `103` for `207`, `80` for `161`. Every site that turns
a level into a sequence volume halves the word (`(level << 15) >> 16` in
`FUN_80019898` / `FUN_8002614C`, `sra 1` in `FUN_80026478` / `FUN_800243F0`),
so the level loses its low bit first; a `107 * level / 215` scaling floors an
even level one unit low. Port: `duck::ducked_master_vol`.

### The BGM plays the level one frame back

`DAT_8007B6EC` is `gp+0x3D4`, the
last level applied. The per-frame driver `FUN_8001698C` compares it with the
duck cell `_DAT_8007B910` (`gp+0x5F8`) at the top of each frame, and on a
change stores the cell there (`sw a0,0x3d4(gp)` at `0x80016A30`) and calls
`FUN_8002614C(level >> 1)`, which sets every sound source's sequence volume.
The action SM steps the cell later in the same frame, so the applied level
trails it by one frame's step: a PCSX-Redux write watch over a summon
([`autorun_audio_level_watch.lua`](../../../scripts/pcsx-redux/autorun_audio_level_watch.lua))
logs that one store, once per vsync of the ramp, with `+0x58` following the
applied word halved; the mednafen summon states, captured where a frame spans
more than one vsync, read the cell two or three units ahead. Port:
`AudioDirector::tick_duck` applies the level before it steps it.

### Monaural

libsnd's mono mode (`_DAT_801CE330 == 1`, the options screen's
"Sound: Monaural") sounds each voice at the larger of its two volumes on both
sides (`0x800677F4..0x80067818`) - every voice of a mono-mode state reads
`L == R == max` - not at their average. `SsSetMono` (`FUN_80068C5C`) is a
single `sh` of the flag, and the flag's only readers are the voice-volume
paths: the key-on chain `FUN_80067550`, the channel remix `FUN_80066F4C`, the
sequence-volume set `FUN_80067E9C` and the utility key-on `FUN_8006861C`, each
with the same `sltu` / `move` fold. Nothing touches the CD input volume or
the reverb return, so in retail mono mode XA voice and FMV audio keep their
stereo image and the Studio C wet signal stays two-channel. `Spu::mono`
applies the fold at mix time (`AudioSink::set_mono`), and that is all the
Monaural row does in the port.

### Full downmix (engine-only)

The options file's `downmix_mono` (the
launcher's and the play page's "Mono output") averages the finished mix -
voices, reverb return and XA alike - into both channels
(`AudioSink::set_downmix`, applied inside the shared mixer core so the cpal
and Web Audio backends cannot diverge). It is a host output setting for
single-speaker setups, independent of the Monaural row; off is the retail
output. A one-channel output device is averaged by the cpal callback either
way.

### BGM / SFX buses (engine-only)

Retail has one SPU mix; the engine tags
each voice at key-on with the bus of whoever keyed it - a sequencer note
(`PitchPath::Sequencer`) is `VoiceBus::Bgm`, a cue key-on (`PitchPath::Cue`)
is `VoiceBus::Sfx` - and `Spu::bus_gain` scales the voice before the dry sum
and the reverb send. The config file's `bgm_volume` / `sfx_volume` (`0..=10`,
linear, level 8 = unity) set the two gains through
`AudioSink::set_bus_volumes` on both play hosts. At the default the mix is
bit-identical to the single-bus one; XA streams ride neither bus.

### Master volume (engine-only, desktop hosts)

`AudioSink::set_master_volume`
scales the finished frame - voices, reverb and XA alike - after the downmix,
`0..=100` percent of the mixer output. An output that never sets it renders at
unity, bit-identical, which is the level every parity oracle measures. The
native play window applies the options file's `master_volume` (default
`25`, `DESKTOP_MASTER_VOLUME_DEFAULT`); Legaia Explorer and the asset viewer
start their previews at the same default. The browser play page keeps the same
option on the same scale and parks the level on `WebAudioOut`'s gain node
instead (`play_page_gain`: the mix at `pct / 100`, the gain node's site trim
`WEB_MASTER_TRIM` divided back out); the minigames page and the viewer keep the
site trim alone.

### Timebase

The production path ticks the sequencer once per SPU sample
(`tick_sample`), so the music clock is locked to the audio clock. Under
`set_exact_tempo(true)` timing is an **exact integer accumulator** (units of
`sample × ppqn × 1_000_000`; an event of delta `d` fires when the accumulator
reaches `d × tempo_us × 44100`) - no per-tick float, no long-track drift, and
bit-deterministic for the replay oracle. The header tempo is a 240 BPM
placeholder that the first body `0xFF 0x51` overrides
([`formats/seq.md`](../../formats/seq.md)).

Implementation:
[`crates/engine-audio/src/sequencer.rs`](../../../crates/engine-audio/src/sequencer.rs);
its unit tests use synthetic SEQs and a stubbed `VabBank`, and the disc-gated
tests named above run it over real scores.
