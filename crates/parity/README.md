# legaia-parity

The engine measured against retail: the parity oracles and the retail
comparison corpus. Each drives the native engine session
(`legaia_engine_session::BootSession` over the cpal output) and scores it
against an emulator save state's own RAM, VRAM or SPU, or against a recorded
trace. Tool code - it reads mednafen / PCSX-Redux states and links the wgpu
renderer for frame captures - so no play host ships it: only
`legaia-engine`'s oracle subcommands call into it, and those build only
with `engine-shell`'s default-off `oracles` feature. The seed vocabulary a
capture's `play-window` child reads back from its environment is
[`legaia-engine-capture`](../engine-capture/README.md), which this crate
fills from retail RAM.

## Retail comparison corpus

- [`retail_compare`](src/retail_compare.rs) (+ `retail_compare_battle`,
  `retail_compare_image`, `retail_compare_script`, `retail_compare_cache`,
  `retail_compare_cli`, over the worker pool `parallel`) -
  the corpus behind `legaia-engine retail-compare`: enumerate the state
  library, seed the engine from each walkable and battle state, score every
  channel, ratchet the result
  ([`docs/tooling/retail-compare.md`](../../docs/tooling/retail-compare.md)).

## Oracles

These modules implement the "engine vs. retail" comparison harnesses. Each
boots the engine on a scene, samples a per-frame trace, and (in scenario
mode) compares against a snapshot lifted from a mednafen `.mc{slot}` save:

- [`vram_oracle`](src/vram_oracle.rs) - software-VRAM bytes vs. a runtime
  VRAM dump (per-tile overlap + texpage-region byte-exactness).
- [`mode_trace_oracle`](src/mode_trace_oracle.rs) - `(scene_mode,
  active_scene)` per frame.
- [`seq_differential`](src/seq_differential.rs) - retail's libsnd run off a state's RAM in `retail-exec` beside the port's sequencer, every voice register at every vsync; `--track` seats any `music_01` track into one state's RAM through retail's own bank open and sequence init. CLI `seq-differential`.
- [`cue_differential`](src/cue_differential.rs) - every cue keyed both ways in a state: retail's drainer in `retail-exec`, the port's director seeded into the state. CLI `cue-differential`.
- [`pcm_retail`](src/pcm_retail.rs) - the engine's mix against mednafen's own recorded output from a library state: the SPU resumed sample for sample, and the track from the state's libsnd read cursor on, scored by correlation and level. Driver `scripts/ci/audio-pcm.py`; `--stems` feeds the per-note fit `scripts/ci/audio-note-fit.py`.
- [`pcm_lag`](src/pcm_lag.rs) - the lags of one signal in another that can
  hold the best fit, off an FFT: `pcm_retail` sums only those exactly.
- [`audio_trace_oracle`](src/audio_trace_oracle.rs) - `(voice_mask,
  voices[24], master_volume)` per frame, vs. the SPU section.
- [`pcm_oracle`](src/pcm_oracle.rs) - rendered stereo PCM windows from both
  sides (the I2 sibling of the audio trace).
- [`sim_trace`](src/sim_trace.rs) - the engine side of the frame-tagged
  differential against the static recomp: per-frame simulation channels in
  **retail** units (PSX 12-bit angles, retail world units), so
  `scripts/recomp/trace_diff.py` can align the two timelines. See
  [`docs/tooling/recomp-differential.md`](../../docs/tooling/recomp-differential.md).
- [`cast_sequence`](src/cast_sequence.rs) - one cast scored against retail
  frame by frame, behind `legaia-engine cast-sequence-score`
  ([`docs/tooling/cast-sequence-oracle.md`](../../docs/tooling/cast-sequence-oracle.md)).
- [`cast_sequence_strict`](src/cast_sequence_strict.rs) - that oracle's strict half:
  pixel scores, ranked worst moments, the `rand()` ledger and the one
  configuration they hold under.
- [`cast_sequence_camera`](src/cast_sequence_camera.rs),
  [`cast_sequence_sound`](src/cast_sequence_sound.rs) - that oracle's camera
  and sound channels: each side's camera on the pairing's own clock, and the
  cues each side plays through the cast matched on id and action-SM clock.
- [`cast_sequence_voices`](src/cast_sequence_voices.rs) - that oracle's voice channel: every SPU
  key-on's level, pitch, envelope, reverb send and voice, off a recording made with `--voice-log`.
- [`audio_sweep`](src/audio_sweep.rs) - what the music and sound effects are
  doing in each retail library state against the engine seeded into it,
  behind `legaia-engine audio-sweep`.
- [`retail_coverage`](src/retail_coverage.rs) - capture coverage: what the
  corpus shows, read off each library state's RAM with no engine run, beside
  the disc's own lists of what there is to show
  ([`docs/tooling/capture-coverage.md`](../../docs/tooling/capture-coverage.md)).
- [`window_child`](src/window_child.rs) - spawning a `play-window` child
  that survives winit's X11 startup race (one retry).

[`capture_observations`](src/capture_observations.rs) codifies byte-level
findings from `mednafen-state diff` pairs as pinned offsets the tests assert
against.

Both audio oracles take the same cold scene-entry sequence the playable hosts
take - free-roam story staging, then `enter_field_live`, then a director that
implements the global-pool start hook - because each of those three is on its
own enough to leave the trace silent. What that silence is *not* evidence of,
and why `converged` on a `.mc` comparand is a statement about the comparand
rather than about playback, is in
[`docs/subsystems/audio.md`](../../docs/subsystems/audio/trace-oracle.md#why-converged-is-not-the-audio-oracles-fidelity-measure).
The assertion the `.mc` axis does carry is the floor: where retail had voices,
the engine's own mask must be non-empty.
