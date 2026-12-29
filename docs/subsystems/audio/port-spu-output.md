# Engine audio: the SPU and the output path

Part of [audio](../audio.md): the port's SPU model, the resampler for devices that do not run at
44.1 kHz, and how the browser page delivers its audio.

`crates/engine-audio` models the SPU from scratch with no Sony bytes, from this page, the [libspu
API surface](libspu.md) and the standard PSX SPU register layout:

| Module | Maps to |
|---|---|
| [`spu::Spu`](../../../crates/engine-audio/src/spu.rs) | The 24-voice mixer (one `Voice` per slot) + master volume + the [`spu::reverb`](../../../crates/engine-audio/src/spu/reverb.rs) network. |
| [`spu::voice::Voice`](../../../crates/engine-audio/src/spu/voice.rs) | Per-voice state: sample address, loop point, pitch, ADSR, L/R volume - the libspu `SpuSetVoiceAttr` surface. |
| [`spu::adsr`](../../../crates/engine-audio/src/spu/adsr.rs) | The 5-phase ADSR envelope (Attack-Decay-Sustain-Release-Off) with linear / exponential / increase / decrease modes per the standard PSX formula. Increasing phases step by the `+7..+4` (`7 - step_bits`) StepValue table, every *decreasing* phase (decay, linear/exponential release, sustain-decrease) by the `-8..-5` (`-8 + step_bits`) table; the two differ by one unit, so a decreasing phase on the increase table fades ~one step slow. The `(adsr1, adsr2)` words are read verbatim off the VAB tone (equal to the `ADSRControl` register libspu writes at key-on). |
| [`spu::adpcm`](../../../crates/engine-audio/src/spu/adpcm.rs) | Streaming SPU-ADPCM block decoder (28 samples per 16-byte block). One stateful instance per voice carries the inter-block `prev1`/`prev2` history. |
| [`spu::ram`](../../../crates/engine-audio/src/spu/ram.rs) | 512 KB SPU RAM model + libspu-shaped transfer engine (`SpuRam::set_direction` / `write` / `read` + `SpuAllocator` for `SsSpuMalloc` / `SpuFree`). |
| [`vab_bind::VabBank`](../../../crates/engine-audio/src/vab_bind.rs) | Bridges `psx_vab::VabReport` into the SPU: `upload(spu, alloc, report, buf)` drops every VAG body into SPU RAM through the allocator - resolving the body origin off the stream first, see [`vab.md`](../../formats/vab.md#two-wrongs-that-cancel-and-the-six-entries-where-they-do-not) - and `play_note(spu, voice, prog, note, velocity)` translates a MIDI key into voice config + key-on. Pitch is the [key-on pitch law](sequencer-voices.md#the-key-on-pitch-law---note-against-the-tones-center); volume and pans are [the `FUN_80067550` chain](sequencer.md#voice--mixer-audible-output-critical-path). |
| [`AudioOut`](../../../crates/engine-audio/src/lib.rs) | Owns a single cpal output stream that drains the `Spu` at 44.1 kHz and resamples to the host device rate ([`host_resample`](../../../crates/engine-audio/src/host_resample.rs)). Engines call `with_spu(|spu| ...)` from outside the audio thread to push voice attributes / key-on masks. |

Decay ends on the step that takes the envelope below `(SL + 1) * 0x800` (`level >> 11 <= SL`), and
the envelope keeps the level that step left; it does not rise to the sustain level. In the
mednafen save-state library every sustaining voice is one partial step below its line: `0x7FF7`
for the dominant `0x80FF` tones (SL 15, one `-8` decay step off the `0x7FFF` peak), `0x3FFF` for
SL 7, `0x4FFE` for SL 9, `0x57FC` for SL 10. Every Legaia tone that sounds in the library decays
at shift `11..=15`, so the overshoot is at most a few units.

Not modelled:

- Pitch modulation, noise, FM: Legaia uses none (per the libspu calls in the SCUS dumps, `SpuSetPitch` is the only pitch path).
- Asynchronous DMA timing. The transfer engine is synchronous (queue and drain collapsed), since
  the playback layer reads SPU RAM directly during voice ticks. It keeps the *API shape*
  (`set_transfer_start_units_8` / `set_direction` / `write`) so the libspu callers map cleanly. No
  key-on waits on a transfer in retail either ([key-on
  deferral](trace-oracle.md#a-key-on-is-never-deferred)).

<a id="below-the-mix-the-output-stage"></a>

## Output resampling

A device that does not run at 44.1 kHz gets the mix through
[`host_resample`](../../../crates/engine-audio/src/host_resample.rs), on both hosts; a 44.1 kHz
device takes it unchanged. The windowed sinc is flat within `0.1` dB to 15 kHz with its images
below `-60` dB at 48 kHz (its own tests). A linear interpolator loses `1.5` dB at 10 kHz and `3.5`
dB at 15 kHz and folds the images of a 5 to 10 kHz tone back at `-36` to `-23` dB.

### No output device

A desktop session started with no output device plays silently and keeps asking for one
(`AudioOut::new_or_wait`), as it does after a device is unplugged. The mix runs on unheard at the
wall clock's pace meanwhile, so whatever waits for a clip to end still sees it end, and the sound
comes in where the score stands when a device appears.

<a id="the-browsers-output-path"></a>

## Browser output

The browser page plays the same samples as the desktop and adds latency. Its mix runs on the
page's main thread, because the engine does. A cue keys the SPU directly and sounds in the next
block mixed, behind every block already handed over, so the number of queued blocks sets how late
a cue is.

### AudioWorklet queue

[`WebAudioOut`](../../../crates/engine-audio/src/webaudio.rs) passes blocks to an
`AudioWorkletProcessor` by `postMessage`, which needs no `SharedArrayBuffer` and therefore no COOP
/ COEP headers, which a static host cannot set. The processor's source is inlined and loaded from
a blob URL. It plays what it holds and reports every third render quantum: frames played, frames
it played as silence, and the fewest it held.

Each report tops the queue up to [`MixPump`](../../../crates/engine-audio/src/mix_pump.rs)'s
target and adjusts that target, between a 25 ms floor and a 190 ms cap:

- A low point under 6 ms raises it at once by the shortfall and any dry frames.
- A clear 4-second window gives half the excess back.

The queue is therefore as deep as the page's own longest frames need. The main thread cannot
compute the low point itself, because reports stack up behind a stall and read stale.

When the page can predict a long frame it prepares for it. Across a battle's encounter transition
(`MixPump::brace`) the queue fills a third past the target, and once the transition ends it plays
back down, requesting nothing until it is at the target. The target itself does not change. The
samples are the same; a cue fired from the transition to just past its end sounds later by that
third.

A door is announced in the same way. The departing scene fades out with its transition parked
(`World::scene_transition_hold`), and the page reads, decodes and uploads the next scene on the
thread that mixes. `DoorBrace` (`web-play/src/play_loading.rs`) fills the queue while the transition
is parked: to 500 ms ahead of a session's first door, then to twice the time the last door took,
between 150 and 1500 ms. The queue plays back down after the load, and no sample is dropped. A load
longer than the queue still leaves a gap. The script processor has no queue to fill.

### ScriptProcessor fallback

Where `audioWorklet` is missing (an insecure origin) or its module will not load, the output takes
the 4096-frame `ScriptProcessorNode`. Setting `__LEGAIA_AUDIO_PATH = 'script'` on the page forces
it, which allows the two to be compared. `LegaiaRuntime::audio_stats_json` reports the path and
the queue.

### Comparison with the native mix

Either path plays the native mix. In Chromium at 48 kHz the blocks the output posts for the title
BGM (over `7` s) and for the cues `0x20` and `0x21` (`2` s each) match a `TestAudioSink` render of
the same session at the same rate, with no differing sample once aligned on the first non-zero
frame, the leading silence included. This holds on the worklet, on the forced fallback and on a
page with `AudioWorkletNode` removed. Queue depth changes when a block arrives and never its
samples. Where a long frame lets the queue run dry, the worklet lets the last frame die away over a
few milliseconds and brings the next block in over `128` frames, so a stall is a gap and not two
clicks. The browser's only other stage is the output gain, `WEB_MASTER_TRIM` times the
page's slider, against the desktop's [master
volume](port-sequencer.md#master-volume-engine-only-desktop-hosts).

`scripts/ci/host-pair.mjs --audio` makes the same comparison on the built page against the native
window, over one pad script and tick by tick ([the host pair
run](../../tooling/host-drift/host-pair.md#comparing-the-sound)). The two mixes are equal in every
tick of a town walk, a fight, a fight through its results and back to the field, a door into a
house, a Door of Wind, the pause menu, a shop, a dialogue, an arts string, two casts and the fishing
and dance minigames. They stay equal across a hidden tab and an unfocused window: the page is silent
while it is away and resumes on the same sample.

On the title screen of a cold boot the page's theme stands one sample (`23` microseconds) off the
window's, and the reverb's two-sample step then leaves a difference of at most `22` units of 32768 in
what follows.

### Measured latency

The worklet roughly halves the delay between a cue and its sound. Measured in Chromium on the play
page at 48 kHz, with the cue fired from a frame callback and the onset read off a tap on the
output node against `AudioContext.currentTime`, device latency excluded. The tap's clock steps
with the device buffer, which is part of each spread, and the columns are separate runs on a
shared machine.

| Main-thread load | `ScriptProcessorNode`: mean, SD, range | Worklet: mean, SD, range | Worklet target at end |
|---|---|---|---|
| Idle page | `168`, `28`, `104..232` ms | `75`, `16`, `52..124` ms | `33` ms |
| 8 ms frames | `159`, `29`, `115..223` ms | `86`, `16`, `52..125` ms | `62` ms |
| 14 ms frames | `151`, `26`, `92..199` ms | `80`, `23`, `42..126` ms | `55` ms |

The lower latency costs some protection against long stalls:

| Stall | `ScriptProcessorNode` | Worklet |
|---|---|---|
| 60 ms | | no gap |
| 120 ms | | a few frames |
| 250 ms, six times | no gap in the music | silence on the first stalls (`24128` frames over six) until the target reaches the cap |

A page under a software rasteriser, with frames near a second, gapped twice in ten seconds once
the target was up. A backgrounded tab, its frame callbacks throttled to 1 Hz, played `9.98` s of
`10` with no dry frame, because reports are message events, which background timer throttling does
not affect.

<a id="whats-left"></a>
