# Engine audio: the SPU port and the output path

Part of [audio](../audio.md): the from-scratch SPU, the output stage and the browser's output path.

`crates/engine-audio` ports the SPU side of the audio stack as a from-scratch model. No Sony bytes; the spec is this file plus the libspu API surface and the standard PSX SPU register layout. Surface:

| Module | Maps to |
|---|---|
| [`spu::Spu`](../../../crates/engine-audio/src/spu.rs) | The 24-voice mixer (one [`Voice`] per slot) + master volume + the [`spu::reverb`] network. |
| [`spu::voice::Voice`](../../../crates/engine-audio/src/spu/voice.rs) | Per-voice state: sample address, loop point, pitch, ADSR, L/R volume - the libspu `SpuSetVoiceAttr` surface. |
| [`spu::adsr`](../../../crates/engine-audio/src/spu/adsr.rs) | The 5-phase ADSR envelope (Attack-Decay-Sustain-Release-Off) with linear / exponential / increase / decrease modes per the standard PSX formula. Increasing phases step by the `+7..+4` (`7 - step_bits`) StepValue table; every *decreasing* phase (decay, linear/exponential release, sustain-decrease) steps by the `-8..-5` (`-8 + step_bits`) table - the two sign tables differ by one unit, so a decreasing phase driven from the increase table fades ~one step slow. The `(adsr1, adsr2)` words are read verbatim off the VAB tone metadata (a decoded tone's ADSR word equals the SPU `ADSRControl` register libspu writes at key-on - no transform). |
| [`spu::adpcm`](../../../crates/engine-audio/src/spu/adpcm.rs) | Streaming SPU-ADPCM block decoder (28 samples per 16-byte block). One stateful instance per voice carries the inter-block `prev1`/`prev2` history. |
| [`spu::ram`](../../../crates/engine-audio/src/spu/ram.rs) | 512 KB SPU RAM model + libspu-shaped transfer engine (`SpuRam::set_direction` / `write` / `read` + `SpuAllocator` for `SsSpuMalloc` / `SpuFree`). |
| [`vab_bind::VabBank`](../../../crates/engine-audio/src/vab_bind.rs) | Bridges `psx_vab::VabReport` into the SPU: `upload(spu, alloc, report, buf)` drops every VAG body into SPU RAM through the allocator - resolving the body origin off the stream first, see [`vab.md`](../../formats/vab.md#two-wrongs-that-cancel-and-the-six-entries-where-they-do-not) - and `play_note(spu, voice, prog, note, velocity)` translates a MIDI key into voice config + key-on. Pitch is the [key-on pitch law](sequencer-voices.md#the-key-on-pitch-law---note-against-the-tones-center); key-on volume and pans are the `FUN_80067550` chain ([voice / mixer (audible-output critical path)](sequencer.md#voice--mixer-audible-output-critical-path)). |
| [`AudioOut`](../../../crates/engine-audio/src/lib.rs) | Owns a single cpal output stream that drains the `Spu` at 44.1 kHz and resamples to the host device rate ([`host_resample`](../../../crates/engine-audio/src/host_resample.rs)). Engines call `with_spu(|spu| ...)` from outside the audio thread to push voice attributes / key-on masks. |

Decay ends on the step that takes the envelope below `(SL + 1) * 0x800`
(`level >> 11 <= SL`), and the envelope keeps the level that step left: it is
not raised to the sustain level. The mednafen save-state library pins it -
every sustaining voice sits one partial step below its line: `0x7FF7` for the
dominant `0x80FF` tones (SL 15, one `-8` decay step off the `0x7FFF` peak),
`0x3FFF` for SL 7, `0x4FFE` for SL 9, `0x57FC` for SL 10. Every Legaia tone
that sounds in the library decays at shift `11..=15`, so the overshoot is at
most a few units.

Not modelled:

- Pitch modulation, noise, FM. None of these are used by Legaia (verified
  against the libspu calls in the SCUS dumps - `SpuSetPitch` is the only pitch
  path).
- Asynchronous DMA timing. The transfer engine here is synchronous (the queue +
  drain are collapsed) - fine because the playback layer reads SPU RAM directly
  during voice ticks. The model preserves the *API shape*
  (`set_transfer_start_units_8` / `set_direction` / `write`) so the libspu
  callers map cleanly. No key-on waits on a transfer in retail either
  ([below](trace-oracle.md#a-key-on-is-never-deferred)).

## Below the mix: the output stage

A device not at 44.1 kHz goes through
[`host_resample`](../../../crates/engine-audio/src/host_resample.rs), on both hosts:
one mix core drives the cpal stream and the browser's output. The linear
interpolator it replaced lost `1.5` dB at 10 kHz and `3.5` dB at 15 kHz at 48 kHz, with
the images of a 5 to 10 kHz tone folding back at `-36` to `-23` dB; the windowed
sinc is flat within `0.1` dB to 15 kHz with its images below `-60` dB (its own
tests). A 44.1 kHz device still takes the mix untouched.

## The browser's output path

The browser's real difference from cpal is latency, not level. The mix runs on the
page's main thread, because the engine does: a cue keys the SPU directly and sounds
in the next block mixed, behind every block already handed over. So how blocks reach
the device decides how late a cue is.

[`WebAudioOut`](../../../crates/engine-audio/src/webaudio.rs) hands them to an
`AudioWorkletProcessor` by `postMessage`, which needs no `SharedArrayBuffer` and so
no COOP / COEP headers, which a static host cannot set. The processor's source is
inlined and loaded from a blob URL. It plays what it holds and reports every third
render quantum: frames played, frames it played as silence, and the fewest it held.
Each report tops the queue up to [`MixPump`](../../../crates/engine-audio/src/mix_pump.rs)'s
target, and each moves the target: a low point under 6 ms raises it at once by the
shortfall and any dry frames, a clear 4-second window gives half the excess back,
between a 25 ms floor and a 190 ms cap. A page's depth is what its own longest frames
need. The main thread's arithmetic cannot supply that low point, because reports stack
up behind a stall and read stale.

A long frame the page can see coming needs no learning. Across a battle's encounter
transition the page braces (`MixPump::brace`): the queue fills a third past the target,
and once the transition hands over it plays back down, asking for nothing until it is
at the target. The target does not move for it. The samples are the ones the mix would
have made; what moves is when a block is handed over, so a cue fired from the transition
to just past the hand-over sounds later by that third.

Where `audioWorklet` is missing (an insecure origin) or its module will not load, the
output takes the 4096-frame `ScriptProcessorNode`. `__LEGAIA_AUDIO_PATH = 'script'`
on the page forces it, which is how the two are compared. `LegaiaRuntime::audio_stats_json`
reports the path and the queue.

What either path mixes is the native mix. In Chromium at 48 kHz, the blocks the output
posts for the title BGM (over `7` s) and for the cues `0x20` and `0x21` (`2` s each), on the
worklet, on the forced fallback and on a page with `AudioWorkletNode` removed, match a
`TestAudioSink` render of the same session at the same rate with no differing sample once
aligned on the first non-zero frame, the leading silence included. Dry frames and queue depth
change when a block arrives, never its samples. The browser's only other stage is the output
gain, `WEB_MASTER_TRIM` times the page's slider, against the desktop's master volume.

Measured in Chromium on the play page at 48 kHz, cue fired from a frame callback,
onset read off a tap on the output node against `AudioContext.currentTime`, device
latency excluded. The tap's clock steps with the device buffer, which is part of
each spread, and the columns are separate runs on a shared machine.

| Main-thread load | `ScriptProcessorNode`: mean, SD, range | Worklet: mean, SD, range | Worklet target at end |
|---|---|---|---|
| Idle page | `168`, `28`, `104..232` ms | `75`, `16`, `52..124` ms | `33` ms |
| 8 ms frames | `159`, `29`, `115..223` ms | `86`, `16`, `52..125` ms | `62` ms |
| 14 ms frames | `151`, `26`, `92..199` ms | `80`, `23`, `42..126` ms | `55` ms |

The script processor's buffering is deep enough to ride anything: six stalls of 250 ms
through it left no gap in the music. The worklet holds through 60 ms stalls with no gap,
pays a few frames at 120 ms, and the first stalls of 250 ms cost silence (`24128` frames
over six) until the cap; a page under a software rasteriser, frames near a second, gapped
twice in ten seconds once the target was up. That is the trade the numbers buy, and the
page pays it only when its frames demand it. A backgrounded tab, its frame callbacks throttled to 1
Hz, played `9.98` s of `10` with no dry frame: reports are message events, which background
timer throttling does not touch.

<a id="whats-left"></a>
