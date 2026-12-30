# Audio trace oracle

Part of [audio](../audio.md): how the SPU's voices are captured from retail and from the engine,
which of the captured values can be compared, and the key-on census that compares them exactly.

The audio trace compares what the SPU voices are doing, frame by frame, in the engine against
retail. It is the third parity axis beside the VRAM-byte and mode-trace oracles. Whether music
starts on scene entry is a hard gate. Whether the engine plays the same notes is answered exactly
by the [key-on census](#count-the-key-ons-not-the-edges), and only approximately by a captured
envelope.

| Comparand | Retail source | Decides | Strength |
|---|---|---|---|
| Voice mask + sample start, one frame | mednafen save state (`.mc`) SPU section | music starts at all; master volume; reverb setup | hard floor, weak beyond it |
| Per-vsync voice state | PCSX-Redux save-state dump per vsync | pitch / ADSR-word vocabulary of the sounding voices | good for register writes, not for envelopes |
| Key-on census | PCSX-Redux breakpoint on `SpuSetKey` | every note the score keys, with timing | exact |
| Per-voice programming | every library state, mednafen and PCSX-Redux | pitch, ADSR words, L/R volume, reverb send of each sequence voice; the duck's volume law | exact per state (`parity/tests/mednafen_voice_parity.rs`) |
| Global registers | every library PCSX-Redux state | reverb preset, depth and work area, master volume, `SPUCNT`, noise and pitch-modulation masks ([reverb setting](libspu.md#global-reverb-setting)) | exact per state (`parity/tests/spu_global_registers.rs`) |
| CD input | every library mednafen state | CD audio enable, CD input volume, CD reverb send ([CD input](libspu.md#the-cd-input-enable-volume-and-reverb-send)) | exact per state (`parity/tests/cd_input_parity.rs`) |

## Capture shapes and the trace record

The retail side has two capture shapes with one `AudioTraceFrame` JSONL wire format:

1. **Single-cycle snapshot** lifted from a mednafen save state's `SPU` section via `psx_mednafen::PsxSpu`
   (24 voice records, master volume sweep, voice-on/-off masks, reverb registers, 512 KiB SPU RAM). One
   `.mc{slot}` save → one retail `AudioTraceFrame`.
2. **Multi-frame trace** captured by
   [`autorun_audio_trace.lua`](../../tooling/pcsx-redux-automation/catalogue-coverage.md) inside
   PCSX-Redux and decoded offline into JSONL by
   [`extract_audio_trace_from_sstates.py`](../../../scripts/pcsx-redux/extract_audio_trace_from_sstates.py),
   compared frame by frame via
   [`first_audio_trace_divergence_multi`](../../../crates/parity/src/audio_trace_oracle.rs).

PCSX-Redux's Lua API does not expose the SPU register file (`SPUInterface::lockSPURAM` is
C++-internal). The probe therefore calls `PCSX.createSaveState()` each vsync, walks the ~20 MiB
protobuf slice in place via FFI and writes only the ~600 KiB SPU sub-message, which keeps GC
pressure from disrupting `GPU::Vsync` delivery (the `readAt(2 MiB)` caveat in
[`pcsx-redux-automation.md`](../../tooling/pcsx-redux-automation.md)). The schema is PCSX-Redux's
`src/core/sstate.h` + `src/spu/types.h`.

### Engine side

The engine side runs a standalone `legaia_engine_audio::Spu` + `Sequencer` alongside a headless
`BootSession::tick` (a real cpal `AudioOut` cannot open in CI) and samples voice, master and
reverb state after each frame. A private `TraceBgmDirector` holds that `Spu` as `AudioDirector`
holds the cpal one, runs the [cold scene-entry
sequence](bgm-scene-entry.md#the-cold-scene-entry-sequence-and-what-each-missing-step-sounds-like),
and routes op-`0x35` events in lock-step with `SceneHost::route_bgm_events`. The private SPU is
built through `set_retail_reverb`, as the shipped mixer core builds its own, so the oracle
measures the shipped engine.

### Record

`AudioTraceFrame { frame, sequencer_playhead_ticks, sequencer_finished, master_volume,
reverb_mode, reverb_eon, reverb_depth, reverb_work_area, spu_control, active_voice_mask,
voices[24] }`, each voice `{ active, start_addr, loop_addr, pitch, env_level, vol_left, vol_right,
adsr_control, reverb_send, key_ons }`. Every field is optional and omitted when its emitter cannot
fill it. `reverb_mode` is a libspu mode *number*, which no hardware capture holds, and
`spu_control` is a hardware register the engine has no equivalent of.

In a PCSX-Redux ports blob (the hardware window `0x1F801C00..0x1F801DFF` verbatim) offset `0x1AA`
is **`SPUCNT`** and `EON` is at `0x198` / `0x19A`. `0xC081` at `0x1AA` means SPU enabled, unmuted,
reverb master on, CD audio on; it is not a voice-routing mask.

### Convergence rule

A retail frame converges when at least one engine frame's `active_voice_mask` is a superset of
retail's and, for every retail-active voice, the engine matches `start_addr` (when both sides
report it). `NoFrameMatched` is tolerable drift in both capture shapes. `VoiceStartAddrMismatch`,
`MasterVolumeMismatch`, and an engine trace whose voice mask is empty where retail had voices are
hard failures. The engine produces `frames + 1` records either way.

### Entry points

- Library: [`legaia_parity::audio_trace_oracle`](../../../crates/parity/src/audio_trace_oracle.rs) -
  `build_engine_audio_trace`, `load_runtime_audio_trace_from_save`, `load_runtime_audio_trace_jsonl`,
  `first_audio_trace_divergence`, `first_audio_trace_divergence_multi`, JSONL round-trip.
- CLI (an `oracles` feature build of `legaia-engine`): `legaia-engine audio-trace --scene NAME`
  (explicit), `--scenario LABEL` (single-snapshot vs `.mc{slot}` SPU), `--retail-jsonl PATH` (multi-frame
  vs PCSX-Redux capture), `--per-voice`, `--retail-keyon-csv`.
- Disc-gated tests:
  - [`audio_trace`](../../../crates/parity/tests/audio_trace.rs) - auto-discovers scenarios with both
    `expected_active_scene` and an on-disk `.mc{slot}` save.
  - [`audio_trace_multi`](../../../crates/parity/tests/audio_trace_multi.rs) - same scenario walk but
    skips unless `LEGAIA_AUDIO_TRACE_JSONL_DIR` points at a directory containing `<label>.jsonl` files
    from the PCSX-Redux probe.

<a id="why-converged-is-not-the-audio-oracles-fidelity-measure"></a>

<a id="audible-means-a-non-zero-envelope-on-every-emitter"></a>

## Limits of the convergence rule

### Active voices

A voice counts as active when its envelope level is not zero, on both sides. Mednafen's
`ADSR.Phase` runs `0 = Attack` .. `3 = Release` with **no** `Off` member: a key-off puts a voice
in `Release`, and it stays there once the envelope drains. A `phase != 0` test therefore counts
the residue of every cue since boot as audible. Over the retail state corpus it marks all but a
couple of dozen of 2352 voice slots active, 69% of them at envelope level zero, and it calls a
voice that has just keyed on silent.

`SpuVoiceState::is_active` reads `ADSR.EnvLevel`, the retail analogue of the engine's `Phase::Off`
line. The PCSX-Redux extractor reads `ADSRInfoEx.EnvelopeVol` (`Channel.Data.stop` stays set after
the tail drains, and `ADSRInfoEx.state` reads Sustain even for unused voices). On that definition
both sides are in the same range: a median of seven or eight audible voices per retail state
against the engine's single-digit concurrent score.

### Meaning of a zero score

`0 converged` is a weak signal, because a freeze frame and a cold scene-entry window are different
moments of a track and the superset rule can miss on timing alone. The `.mc` axis decides only the
**floor**: with the scene's track playing, the engine's mask must be non-empty. That catches a
scene-entry BGM regression, such as the field VM never reaching op `0x35`, the director declining
a global-pool start, or an entry-script pause parking the track.

<a id="which-channel-differs-first-on-the-per-vsync-comparand"></a>

## Global channels

Master volume and reverb are identical on both sides, and the number of sounding voices depends on
which stretch of the track is compared.

<a id="pair-by-the-loaded-track-not-by-the-scene"></a>

### Pairing by track

Two traces have to be paired by the track that is playing. Neither the scene nor the track word is
enough. An engine `--scene town01` trace plays the id that scene's prescript selects, global
`2016`. A retail capture taken in `town01` can hold a different track: one holds
`_DAT_8007BAC8 = 2000`, the overworld theme, because the save reached the town by chaining forward
from the world map (`0x8007BA9C` / `0x8007BC64` both read `990`, the pool's first entry). Even
that word does not name the sounding track: the capture's field-BGM source is playing `2064`
(sound-test #64, the opening's act 2) under the `2000` word ([the audio state
sweep](state-sweep.md), `s2_rimelm_town01`).

In the table that capture is paired with an engine trace of a scene that selects `2000` (`map01`),
so the agreement in voice count is not evidence of a match:

| Channel | Engine | Retail | Verdict |
|---|---|---|---|
| master volume | `(0x3FFF, 0x3FFF)` every frame | identical | not a difference |
| reverb `EON` / depth / work area | `0x00FFFFFF` / `0x3264` / `0x79020` | identical | not a difference |
| concurrent voices, same track, 60-second engine window | mean 9.67, max 18 | mean 9.78, max 19 | not a comparand |
| concurrent voices, 4-second engine window | mean 7.03, max 8 | mean 9.78, max 19 | window, not engine |

Every voice is in `EON` here because of the track. Every tone of track `2000`'s bank carries
`mode & 4`, and the send is set per keyed tone ([reverb per
voice](libspu.md#per-voice-reverb-send-is-the-tones-mode-bit-2)), so a battle bank's dry hit tones
leave their voices out of `EON`.

The voice-count rows measure the window. The engine trace starts a track at tick 0, and a retail
save is frozen somewhere inside it. Decoded straight from the SEQ, track `2000`'s note concurrency
peaks at **9** over the first 4.3 seconds, 14 by 15 seconds, and **19** over the whole piece,
which is the retail capture's maximum. The port drops no notes on the way: with trace logging on,
the sequencer's three note-drop paths (no tone for the program/key, tone not playable, no voice
free) fire **zero** times across the 60-second window.

<a id="comparing-per-voice"></a>

## Per-voice comparison

`legaia-engine audio-trace --per-voice`
([`compare_voice_allocation`](../../../crates/parity/src/audio_trace_oracle.rs)) compares what the
sounding voices are doing. `first_audio_trace_divergence_multi` only asks whether some engine
frame's mask *covers* a retail frame's, which two windows at different moments of one track can
fail while playing identically.

Two values can be compared although the two sides allocate SPU RAM independently. **Pitch** is a
hardware register computed from note against the tone's centre. The packed **ADSR config word** is
the closest thing the SPU keeps to the tone that programmed the voice.

Four others cannot: a voice's `start_addr` (counted, never equated), the sounding-voice **count**,
pitch or tone *vocabulary* counts across two windows of different length, and the **voice index**
a note is assigned ([count the key-ons](#count-the-key-ons-not-the-edges)).

The **slots-per-note** factor, sounding voices divided by distinct `(sample, pitch)` pairs, is a
property of the arrangement and not a fixed difference between the two sides:

| Pairing | Retail | Engine |
|---|---|---|
| track `2000` (`map01`), retail capture taken in town01 | `1.158` | `1.002` |
| track `2016` (`town01`), retail capture `s3_rimelm_freeroam` | `1.002` | `1.037` - `1.061` |

The rows point opposite ways, and a second retail capture in the same streets reports `1.002`, so
the first row's doubling is track `2000`'s arrangement and not town sound effects.

<a id="align-the-windows-before-comparing-them"></a>

## Window alignment

The two windows have to be aligned to the same bar before they are compared. An engine trace opens
its track at tick `0`, and a capture is wherever the playthrough was saved, so pairing frame 0 of
each compares two different bars of one piece.

[`best_alignment_offset`](../../../crates/parity/src/audio_trace_oracle.rs) slides the retail
window over the engine trace and scores each offset by the mean per-frame **Jaccard** of the two
frames' sounding-pitch multisets. The score has to be symmetric: an intersection-only score ranks
the busiest engine window first whatever it is playing.
[`compare_voice_allocation_aligned`](../../../crates/parity/src/audio_trace_oracle.rs) is
`compare_voice_allocation` over the best-scoring window, and `audio-trace --per-voice` reports the
offset it used.

The engine trace must be at least the aligned frame plus the retail window's length. A trace only
as long as the retail window has nowhere to slide and aligns on frame `1`; an edge-rate pairing
there reads `0.244` against `0.488` because the bars differ.

### Aligned example

On the track-`2016` pairing the retail window from `s3_rimelm_freeroam` aligns at engine frame
`3103` of a 3601-frame trace (`3111` at the written tempo), with both scores peaking there. The
aligned windows agree in every channel that is a property of the score:

- The **same ten packed ADSR words**, with neither side carrying one the other does not.
- The **same key-on count per tone**: `8, 13, 4, 12, 2, 8, 4, 6, 2` on both sides across nine of
  the ten tones, the tenth reading twelve engine edges against eight retail ones, and `71` engine
  edges against `67` retail over the 120 frames (edge counts; the
  [census](#count-the-key-ons-not-the-edges) is the exact measure).
- **The same note lengths wherever the tone's release is instant.** The one tone whose `adsr2`
  selects a *linear* release at shift `7` (packed `0x0D07AAD9`, draining from peak inside one
  frame) sounds a mean of `22.62` frames per key-on on the engine against `22.38` on retail.

Every tone that does *not* drain instantly sounds two to six times longer on the engine side of
the same window: `0xCDAC80FF` `29.00` frames against `5.25`, `0xCDAA80FF` `13.08` against `4.85`.
That difference comes from the capture ([the envelope
channel](#the-envelope-channel-is-not-on-emulated-time)).

<a id="the-envelope-channel-is-not-on-emulated-time"></a>

## Envelope channel

Envelope levels from a PCSX-Redux capture cannot be compared, because that emulator steps its
envelopes on the host's audio clock and not on emulated time. Its SPU runs on **its own thread**
(`PCSX::SPU::impl::MainThread`), paced by the audio device accepting samples
(`m_audioOut.feedStreamData`), and `PCSX::SPU::ADSR::mix` steps the envelope once per sample the
thread produces. A capture that writes a ~19 MiB save state every vsync runs far below real time,
so each captured "frame" carries an uncontrolled amount of envelope motion.

### Evidence

Two measurements show it:

- Across a 250-frame capture the wall-clock gap between consecutive captured vsyncs averages `169`
  ms (min `61`, max `282`) against the emulated `16.67` ms, and the observed per-frame envelope
  decay rises across the quartiles of that gap.
- Two captures of **the same save state with no pad input**, over the same 250 emulated vsyncs,
  differ only in a host-side delay after each snapshot (mean gap `169` ms against `260` ms). They
  agree on the voice *pitch* register for `5285` of `6000` voice-frames, but on `env_level` for
  only `404` of the `1000` voice-frames either side reports non-zero (median absolute difference
  `8190` of `32767`). The `active_voice_mask` is identical on `109` of `250` vsyncs, the mean
  sounding-voice count reads `4.041` against `3.694`, and the envelope-edge counts read `122`
  against `130`.

Envelope level, note length, sounding-voice count and envelope *edges*
(`VoiceAllocationStats::onsets_per_frame`, `onset_ratio`) from such a capture are therefore not
parity values. A short note can attack and drain between two captures, and a note re-keyed while
its voice still rings is no edge. The probe that carries the wall-clock stamp is
[`autorun_w1a_audio_clock.lua`](../../../scripts/pcsx-redux/autorun_w1a_audio_clock.lua), with
`scripts/pcsx-redux/analyze_audio_clock.py` as its offline half. A mednafen `.mc` save is a single
frozen SPU cycle, with no per-frame rate to distort or to measure.

### The engine's envelope

The engine's own envelope matches the hardware model. Off its trace, a voice on `0xCDAA80FF`
(exponential release, shift `10`, one step of `-16 x level / 32768` per sample) falls by a factor
of `0.68` per frame, a time constant near `1900` samples against the formula's `2048`. A voice on
`0xCDAC80FF` (shift `12`, one step of `-8 x level / 32768` per two samples) falls by `0.907` per
frame, near `7500` samples against `8192`. The remainder is the `>> 15` floor turning the tail
linear at `-1` per step, which the hardware does too.

<a id="count-the-key-ons-not-the-edges"></a>

## Key-on census

The census counts key-ons, which gives an exact comparison. A key-on is a register write the score
performs from the game's vsync handler, on the emulated clock on both sides, and counting it needs
no SPU state:

- **Retail:** [`autorun_keyon_census.lua`](../../../scripts/pcsx-redux/autorun_keyon_census.lua)
  breaks on `FUN_8006B854` (`SpuSetKey`) and logs every KON mask the per-frame flush
  `FUN_80065BAC` passes it (`a0 = 1`, called from `0x80065F74`), with the voice allocator's
  verdict at `0x80066C84` beside it. It logs per call, so it runs without the per-vsync save-state
  dump.
- **Engine:** each trace voice carries `key_ons`, the voice's running `Voice::key_on_count`, and
  `engine_key_on_counts` takes the differences of consecutive frames.

### Matching rules

`audio-trace --retail-keyon-csv <census.csv>` aligns the census on timing
(`compare_key_on_census`) and prints both totals. It follows four rules:

- **Match key-on for key-on, with retail's lag.** Each retail KON takes the nearest unclaimed
  engine key-on up to three vsyncs earlier or one later. On `rugi` the census's KON rows trail the
  engine's flush by up to three vsyncs, enough on a sparse score to put a strict alignment on the
  wrong bar. The window is the alignment's tolerance and not a mechanism ([key-on
  deferral](#a-key-on-is-never-deferred)). Matching key-ons and not the census's `note` rows keeps
  a layered program, one note keying two voices on both sides, from penalising the right offset.
- **Score each offset symmetrically.** The offset maximises the Jaccard of matched key-ons against
  both sides' totals, so a dense engine window that merely contains every retail key-on does not
  outscore the one that plays those notes and no others.
- **Compare the span the score sounds in.** The window runs from the census's first score activity
  to its last. The engine trace starts its track at once, so a minigame's countdown or a
  cutscene's silence has nothing to pair with.
- **Count one score.** A field's ambient cues key voices next to the music and are left out
  (libsnd note owner `0x21`, the cue slot). A state can also hold two sequences, such as the Baka
  Fighter cabinet's duel track while the casino floor's is still open, so `--retail-keyon-owner`
  keeps one (`1` the field slot, `3` a battle or minigame track), and `--pin-bgm` keeps `--bgm-id`
  playing over the scene's own op-`0x35` starts.

### Result

On `s3_rimelm_freeroam` (track `2016`) a 597-vsync census reads **`292` engine key-ons against
`292` retail**, every one matched. The allocator never returns its out-of-range sentinel, so every
note-on reaches the KON register. The same holds across the field states cold-booted from a memory
card, the Gobu Gobu battle (`2026`), the title menu (`2065`) and the minigames: the casino floor
(`2018`), the Baka Fighter duel (`2055`), the dance (`2060`) and the fishing pond (`2017`).

Drake Castle's track (`2021`) reads **`1094` against `1094`** over 2986 vsyncs of
`dolk2_field_door_hop`. An older census of the same track on `dolk2_market_noa` read `358` against
`357`; that state runs a patched executable and overlays (`resident_patch` in
[`scenarios.toml`](../../../scripts/scenarios.toml)), so its count is not a measurement of retail.

### Sequencer rules the census confirms

Breaking any of these changes the count:

- Every tone layered over a key keys a voice ([voice
  allocator](sequencer-voices.md#voice-allocator--key-onoff-flush-the-middle-tier)).
- A note on an unused program slot keys none
  ([`vab.md`](../../formats/vab.md#program-slots-vs-packed-tone-pages)).
- A note released inside its own flush period never keys.
- A repeated note-on of a key already sounding on its channel keys fresh voices without releasing
  the first (`FUN_80061B24` calls `FUN_80066308` straight).

Two states need a different track than their scene's. `rikuroa_pre_caruban` plays `2028` from
sequence slot `3` while `_DAT_8007BAC8` still names `2006`, and `retock_field_card_boot`'s story
flags select `2015` where the port's free-roam staging starts `2005`.

### Reading a capture beside a census

- A pitch-Jaccard alignment finds a bar that *rings* the same pitches, which need not be the bar
  that *keys* the same notes. On `s3_rimelm_freeroam` the capture aligns at engine frame `3103`
  and the census's key-on rhythm at `2936`, one phrase earlier, so an edge ratio of `1.148` there
  is not a key-on surplus.
- The allocator's free-voice test reads each voice's envelope back off the SPU (`FUN_80065BAC`
  stores `ENVX`, fetched by `FUN_8006C9A8`, into `+0x06` of the `0x801CDB50` record at
  `0x80065C24`), so on PCSX-Redux even the voice index a note is assigned varies from run to run
  of one state.

<a id="a-key-on-is-never-deferred"></a>

### Key-on deferral

Retail never delays a key-on behind an SPU transfer. `FUN_8006B854` (`SpuSetKey`) has a second
path under `_DAT_8007AF38 & 1` (the branch at `0x8006B88C`) that writes the mask into shadow words
for a later flush and not the KON register, and `FUN_8006A7C8` has the same fork for the voice
attributes. The word is libspu's event-queueing switch, not a transfer-busy flag, and nothing
turns it on: across SCUS and every based overlay image its one store is `SpuInit`'s `sw zero`
(`FUN_800693D8`, `0x800694B8`), with no gp-relative, `lui`-pair or base-plus-displacement writer
(`find-address-word-refs.py`, `find-gp-relative-refs.py --va 0x8007af38`).

A PCSX-Redux run agrees
([`autorun_seq_calc_clock.lua`](../../../scripts/pcsx-redux/autorun_seq_calc_clock.lua)). On
`rugi_field_card_boot` (1200 vsyncs) and across `s4_rimelm_door_transition`'s scene load (900
vsyncs) the calc `FUN_80062F98` runs exactly once a vsync, and every KON (168 and 102 of them)
comes from the flush (`ra = 0x80065F7C`) within `17300` cycles of its calc's entry, under a
twentieth of a vsync.

That flush runs at the head of the calc (`jal 0x80065BAC` at `0x80062FDC`), ahead of the calc's
own event read, so it keys what the previous calc staged. On `kor5_post_436_organic`
([`autorun_score_first_key.lua`](../../../scripts/pcsx-redux/autorun_score_first_key.lua)) calc
`24` reads the score's first note (read offset `118 -> 148`, the voice records' `+0x6` up) and
calc `25`'s flush writes its KON. The port stages the note in the vsync it fires in and writes the
KON at that vsync's end, which is the same instant.

<a id="the-fieldbattle-swap-is-not-on-this-axis"></a>

## Battle music

This oracle pairs no battle-entry window. What a fight does to the music is measured by the
[battle music timeline](bgm-scene-entry.md#the-battle-music-timeline), and the [key-on
census](#result) covers the battle theme's notes once it is playing.

The default battle track is the global-pool id `2026` (`music_labels::BATTLE_THEME_1_BGM_ID`),
which resolves through the `music_01` bank arm of `route_bgm_events` (`music_bank_entry_bytes` →
`start_owned_vab`), the path the disc-gated `global_bgm_owned_vab_disc` test pins. The *contract*
of the swap (track stash, battle start, field restore) is pinned at the `World` level
(`battle_bgm_swaps_on_encounter_and_restores_on_finish`,
`playable_default_swaps_to_the_standard_battle_theme`).
