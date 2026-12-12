# The audio-trace parity oracle

Part of [audio](../audio.md): capture shapes, the trace record and how to compare per vsync, per voice and per key-on.

The third parity axis beside the VRAM-byte and mode-trace oracles: what the SPU
voices are doing, frame by frame, in the engine against retail. It answers two
questions of different strength. "Does music start on scene entry?" is a hard
gate. "Does the engine play the same notes?" is answered exactly by the
[key-on census](#count-the-key-ons-not-the-edges), and only approximately by
anything read off a captured envelope.

| Comparand | Retail source | Decides | Strength |
|---|---|---|---|
| Voice mask + sample start, one frame | mednafen save state (`.mc`) SPU section | music starts at all; master volume; reverb setup | hard floor, weak beyond it |
| Per-vsync voice state | PCSX-Redux save-state dump per vsync | pitch / ADSR-word vocabulary of the sounding voices | good for register writes, not for envelopes |
| Key-on census | PCSX-Redux breakpoint on `SpuSetKey` | every note the score keys, with timing | exact |
| Per-voice programming | every library mednafen state | pitch, ADSR words, L/R volume, reverb send of each sequence voice; the duck's volume law | exact per state (`parity/tests/mednafen_voice_parity.rs`) |
| CD input | every library mednafen state | CD audio enable, CD input volume, CD reverb send ([the CD input: enable, volume and reverb send](libspu.md#the-cd-input-enable-volume-and-reverb-send)) | exact per state (`parity/tests/cd_input_parity.rs`) |

## Capture shapes and the trace record

The retail side has two capture shapes with one `AudioTraceFrame` JSONL wire
format:

1. **Single-cycle snapshot** lifted from a mednafen save state's `SPU` section via `psx_mednafen::PsxSpu` (24 voice records, master volume sweep, voice-on/-off masks, reverb registers, 512 KiB SPU RAM). One `.mc{slot}` save → one retail `AudioTraceFrame`.
2. **Multi-frame trace** captured by [`autorun_audio_trace.lua`](../../tooling/pcsx-redux-automation.md#runtime-probes-lua-autorun) inside PCSX-Redux and decoded offline into JSONL by [`extract_audio_trace_from_sstates.py`](../../../scripts/pcsx-redux/extract_audio_trace_from_sstates.py), compared frame by frame via [`first_audio_trace_divergence_multi`](../../../crates/parity/src/audio_trace_oracle.rs).

PCSX-Redux's Lua API does not expose the SPU register file
(`SPUInterface::lockSPURAM` is C++-internal), so the probe calls
`PCSX.createSaveState()` each vsync, walks the ~20 MiB protobuf slice in place
via FFI and writes only the ~600 KiB SPU sub-message, which keeps GC pressure
from disrupting `GPU::Vsync` delivery (the `readAt(2 MiB)` caveat in
[`pcsx-redux-automation.md`](../../tooling/pcsx-redux-automation.md)). The schema
is PCSX-Redux's `src/core/sstate.h` + `src/spu/types.h`.

The engine side runs a standalone `legaia_engine_audio::Spu` + `Sequencer`
alongside a headless `BootSession::tick` (a real cpal `AudioOut` cannot open in
CI), sampling voice / master / reverb state after each frame. A private
`TraceBgmDirector` owns that `Spu` the way `AudioDirector` owns the cpal
one, takes the
[cold scene-entry sequence](bgm-scene-entry.md#the-cold-scene-entry-sequence-and-what-each-missing-step-sounds-like),
and routes op-`0x35` events in lock-step with `SceneHost::route_bgm_events`.
The private SPU is built through `set_retail_reverb`, exactly as the shipped
mixer core builds its own: an oracle whose engine differs from the engine
cannot report a difference.

Record: `AudioTraceFrame { frame, sequencer_playhead_ticks, sequencer_finished, master_volume, reverb_mode, reverb_eon, reverb_depth, reverb_work_area, spu_control, active_voice_mask, voices[24] }`, each voice `{ active, start_addr, loop_addr, pitch, env_level, vol_left, vol_right, adsr_control, reverb_send, key_ons }`. Every field is optional and omitted when its emitter cannot fill it. `reverb_mode` is a libspu mode *number*, which no hardware capture holds; `spu_control` is a hardware register the engine has no equivalent of. In a PCSX-Redux ports blob (the hardware window `0x1F801C00..0x1F801DFF` verbatim) offset `0x1AA` is **`SPUCNT`** and `EON` sits at `0x198` / `0x19A` - `0xC081` there means SPU enabled, unmuted, reverb master on, CD audio on, not a voice-routing mask.

Convergence rule per retail frame: at least one engine frame's
`active_voice_mask` is a superset of retail's mask, and for every retail-active
voice the engine matches `start_addr` (when both sides report it).
`NoFrameMatched` is tolerable drift in both capture shapes;
`VoiceStartAddrMismatch`, `MasterVolumeMismatch`, and an engine trace whose
voice mask is empty where retail had voices are hard failures. The engine
produces `frames + 1` records either way.

Entry points:

- Library: [`legaia_parity::audio_trace_oracle`](../../../crates/parity/src/audio_trace_oracle.rs) - `build_engine_audio_trace`, `load_runtime_audio_trace_from_save`, `load_runtime_audio_trace_jsonl`, `first_audio_trace_divergence`, `first_audio_trace_divergence_multi`, JSONL round-trip.
- CLI (an `oracles` feature build of `legaia-engine`): `legaia-engine audio-trace --scene NAME` (explicit), `--scenario LABEL` (single-snapshot vs `.mc{slot}` SPU), `--retail-jsonl PATH` (multi-frame vs PCSX-Redux capture), `--per-voice`, `--retail-keyon-csv`.
- Disc-gated tests:
  - [`audio_trace`](../../../crates/parity/tests/audio_trace.rs) - auto-discovers scenarios with both `expected_active_scene` and an on-disk `.mc{slot}` save.
  - [`audio_trace_multi`](../../../crates/parity/tests/audio_trace_multi.rs) - same scenario walk but skips unless `LEGAIA_AUDIO_TRACE_JSONL_DIR` points at a directory containing `<label>.jsonl` files from the PCSX-Redux probe.

## Why `converged` is not the audio oracle's fidelity measure

### Audible means a non-zero envelope, on every emitter

Mednafen's
`ADSR.Phase` runs `0 = Attack` .. `3 = Release` with **no** `Off` member: a
key-off parks a voice in `Release` and it stays there once the envelope
drains. A `phase != 0` test counts the residue of every cue since boot as
audible - over the retail state corpus it marks all but a couple of dozen of
2352 voice slots active, 69% of them at envelope level zero - and calls a
voice that has just keyed on silent. So `SpuVoiceState::is_active` reads
`ADSR.EnvLevel`, the retail analogue of the engine's `Phase::Off` line, and
the PCSX-Redux extractor reads `ADSRInfoEx.EnvelopeVol` (`Channel.Data.stop`
stays set after the tail drains, and `ADSRInfoEx.state` reads Sustain even for
unused voices). On that definition both sides sit in the same range: a median
of seven or eight audible voices per retail state against the engine's own
single-digit concurrent score.

A freeze frame and a cold scene-entry window are still different moments of a
track, so the superset rule can miss on timing alone: `0 converged` is a weak
signal, not a fidelity verdict. What the `.mc` axis decides is the **floor** -
with the scene's track playing, the engine's mask must be non-empty. That is
what a scene-entry BGM regression looks like: the field VM never reaching op
`0x35`, the director declining a global-pool start, an entry-script pause
parking the track.

## Which channel differs first on the per-vsync comparand

None of the global channels does, once both sides play the same track.

### Pair by the loaded track, not by the scene

An engine `--scene town01`
trace plays the id that scene's prescript selects, global `2016`. A retail
capture taken in `town01` can hold a different track: one such capture holds
`_DAT_8007BAC8 = 2000`, the overworld theme, because the save reached the town
by chaining forward from the world map (`0x8007BA9C` / `0x8007BC64` both read
`990`, the pool's first entry). `0x8007BAC8` names the track the scripts
asked for; the scene does not - and in this capture neither does the word.
Its field-BGM source holds `2064` (sound-test #64, the opening's act 2),
playing, under the `2000` word ([the audio state
sweep](state-sweep.md), `s2_rimelm_town01`), so the pairing below
sets `2000` against a different score, and its voice-count agreement is not
evidence of a match. Paired against an engine trace of a scene that selects
`2000` (`map01`):

| Channel | Engine | Retail | Verdict |
|---|---|---|---|
| master volume | `(0x3FFF, 0x3FFF)` every frame | identical | not a difference |
| reverb `EON` / depth / work area | `0x00FFFFFF` / `0x3264` / `0x79020` | identical | not a difference |
| concurrent voices, same track, 60-second engine window | mean 9.67, max 18 | mean 9.78, max 19 | not a comparand |
| concurrent voices, 4-second engine window | mean 7.03, max 8 | mean 9.78, max 19 | window, not engine |

The all-voices `EON` is a property of the track: every tone of track `2000`'s
bank carries `mode & 4`, and the send is set per keyed tone
([per-voice reverb send is the tone's mode bit 2](libspu.md#per-voice-reverb-send-is-the-tones-mode-bit-2)), so a battle bank's
dry hit tones leave their voices out of `EON`.

The voice-count rows measure the window. The engine trace starts a track at
tick 0; a retail save is frozen somewhere inside it. Decoded straight from the
SEQ, track `2000`'s note concurrency peaks at **9** over the first 4.3
seconds, 14 by 15 seconds, and **19** over the whole piece - the retail
capture's maximum. Nothing is dropped on the way: with trace logging on, the
sequencer's three note-drop paths (no tone for the program/key, tone not
playable, no voice free) fire **zero** times across the 60-second window.

## Comparing per voice

`first_audio_trace_divergence_multi` asks whether some engine frame's mask
*covers* a retail frame's, which two windows taken at different moments of the
same track can fail while playing identically. The per-voice comparison
([`compare_voice_allocation`](../../../crates/parity/src/audio_trace_oracle.rs),
`legaia-engine audio-trace --per-voice`) asks what the sounding voices were
*doing*.

Its currencies are the ones that survive the two sides' independent SPU-RAM
allocators. **Pitch** is a hardware register computed from note against the
tone's centre, so it compares directly. The packed **ADSR config word** is the
closest thing the SPU keeps to "which tone programmed this voice". A voice's
`start_addr` is not a comparand and is only counted, never equated. Neither is
the sounding-voice **count**, nor pitch / tone *vocabulary* counts across two
windows of different length, nor the **voice index** a note lands on (see
[below](#count-the-key-ons-not-the-edges)).

The **slots-per-note** factor - sounding voices divided by distinct
`(sample, pitch)` pairs - is a property of the arrangement, not a fixed
difference between the two sides:

| Pairing | Retail | Engine |
|---|---|---|
| track `2000` (`map01`), retail capture taken in town01 | `1.158` | `1.002` |
| track `2016` (`town01`), retail capture `s3_rimelm_freeroam` | `1.002` | `1.037` - `1.061` |

The two rows point opposite ways, and a second retail capture walking the same
town streets reports `1.002`, so the first row's doubling is track `2000`'s
own arrangement and not town SFX in the retail window.

## Align the windows before comparing them

An engine trace opens its track at tick `0`; a capture sits wherever the
playthrough parked it. Pairing frame 0 of each compares two different bars of
one piece.

[`best_alignment_offset`](../../../crates/parity/src/audio_trace_oracle.rs)
slides the retail window over the engine trace and scores each offset by the
mean per-frame **Jaccard** of the two frames' sounding-pitch multisets. The
symmetry matters: an intersection-only score ranks the busiest engine window
first whatever it is playing, because a window with more voices contains more
of retail's pitches by construction.
[`compare_voice_allocation_aligned`](../../../crates/parity/src/audio_trace_oracle.rs)
is `compare_voice_allocation` over the window that scores highest, and
`audio-trace --per-voice` reports the offset it used. The engine trace must be
at least the aligned frame plus the retail window's length: a trace only as
long as the retail window has nowhere to slide, lands on frame `1`, and an
edge-rate pairing there reads `0.244` against `0.488` - a statement about
which bars were compared.

On the track-`2016` pairing the retail window from `s3_rimelm_freeroam` lands
at engine frame `3103` of a 3601-frame trace (`3111` at the written tempo),
with both scores peaking there. The aligned windows agree in every channel
that is a property of the score:

- the **same ten packed ADSR words**, with neither side carrying one the
  other does not;
- the **same key-on count per tone** - `8, 13, 4, 12, 2, 8, 4, 6, 2` on both
  sides across nine of the ten tones, the tenth reading twelve engine edges
  against eight retail ones, and `71` engine edges against `67` retail over
  the 120 frames (edge counts, superseded by the census below);
- **the same note lengths wherever the tone's release is instant**: the one
  tone whose `adsr2` selects a *linear* release at shift `7` (packed
  `0x0D07AAD9`, draining from peak inside one frame) sounds a mean of `22.62`
  frames per key-on on the engine against `22.38` on retail.

Every tone that does *not* drain instantly sounds two to six times longer on
the engine side of the same window - `0xCDAC80FF` `29.00` frames against
`5.25`, `0xCDAA80FF` `13.08` against `4.85`. That difference is the capture's,
as the next section shows.

## The envelope channel is not on emulated time

The engine's envelope matches the hardware model. Off its own trace, a voice
on `0xCDAA80FF` (exponential release, shift `10`, one step of
`-16 x level / 32768` per sample) falls by a factor of `0.68` per frame, a
time constant near `1900` samples against the formula's `2048`; a voice on
`0xCDAC80FF` (shift `12`, one step of `-8 x level / 32768` per two samples)
falls by `0.907` per frame, near `7500` samples against `8192`. The residue is
the `>> 15` floor turning the tail linear at `-1` per step, which is the
hardware's behaviour too.

A PCSX-Redux per-vsync capture does not advance the envelope on the emulated
clock. That emulator's SPU runs on **its own thread**
(`PCSX::SPU::impl::MainThread`), paced by the audio device accepting samples
(`m_audioOut.feedStreamData`), not by the emulated CPU's cycle budget, and
`PCSX::SPU::ADSR::mix` steps the envelope once per sample the thread produces.
A capture that writes a ~19 MiB save state every vsync runs far below real
time, so each captured "frame" carries an uncontrolled amount of envelope
motion:

- across a 250-frame capture the wall-clock gap between consecutive captured
  vsyncs averages `169` ms (min `61`, max `282`) against the emulated
  `16.67` ms, and the observed per-frame envelope decay rises across the
  quartiles of that gap;
- two captures of **the same save state with no pad input**, over the same
  250 emulated vsyncs, differing only in a host-side delay after each
  snapshot (mean gap `169` ms against `260` ms), agree on the voice *pitch*
  register for `5285` of `6000` voice-frames but on `env_level` for only
  `404` of the `1000` voice-frames either side reports non-zero (median
  absolute difference `8190` of `32767`); the `active_voice_mask` is identical
  on `109` of `250` vsyncs, the mean sounding-voice count reads `4.041`
  against `3.694`, and the envelope-edge counts read `122` against `130`.

So envelope level, note length, sounding-voice count and envelope *edges*
(`VoiceAllocationStats::onsets_per_frame`, `onset_ratio`) from such a capture
are not parity comparands: a short note can attack and drain between two
captures, and a note re-keyed while its voice still rings is no edge. The
probe that carries the wall-clock stamp is
[`autorun_w1a_audio_clock.lua`](../../../scripts/pcsx-redux/autorun_w1a_audio_clock.lua),
with `scripts/pcsx-redux/analyze_audio_clock.py` as its offline half. A
mednafen `.mc` save is a single frozen SPU cycle, so it has no per-frame rate
to distort, and cannot measure a rate either.

## Count the key-ons, not the edges

A key-on is a register write the score performs from the game's own vsync
handler, so it is on the emulated clock on both sides, and counting it needs
no SPU state:

- **Retail**:
  [`autorun_keyon_census.lua`](../../../scripts/pcsx-redux/autorun_keyon_census.lua)
  breaks on `FUN_8006B854` (`SpuSetKey`) and logs every KON mask the per-frame
  flush `FUN_80065BAC` hands it (`a0 = 1`, called from `0x80065F74`), with the
  voice allocator's verdict at `0x80066C84` beside it. Per call, not per
  capture, so it runs without the per-vsync save-state dump.
- **Engine**: each trace voice carries `key_ons`, the voice's running
  `Voice::key_on_count`; `engine_key_on_counts` differences consecutive
  frames.

`audio-trace --retail-keyon-csv <census.csv>` aligns the census on timing
(`compare_key_on_census`) and prints both totals. Four rules keep that
comparison honest:

- **Match key-on for key-on, with retail's lag.** Each retail KON takes the
  nearest unclaimed engine key-on up to three vsyncs earlier or one later.
  The engine writes a key-on at the flush of the vsync its note fires in;
  on `rugi` the census's KON rows trail that by up to three vsyncs, enough on a
  sparse score to put a strict alignment on the wrong bar. The window is the
  alignment's tolerance, not a mechanism: retail's KON is written by the head
  flush of the calc after the one that read the note, never later
  ([below](#a-key-on-is-never-deferred)).
  Matching key-ons rather than the census's `note` rows keeps a layered
  program, one note keying two voices on both sides, from penalising the
  right offset.
- **Score each offset symmetrically.** The offset maximises the Jaccard of
  matched key-ons against both sides' totals, so a dense engine window that
  merely contains every retail key-on does not outscore the one that plays
  those notes and no others.
- **Compare the span the score sounds in.** The window runs from the
  census's first score activity to its last: a state captured in a
  minigame's countdown or a cutscene's silence has nothing the engine trace,
  which starts its track at once, could pair with.
- **Count one score.** A field's ambient cues key voices next to the music
  and are left out (libsnd note owner `0x21`, the cue slot). A state can also
  hold two sequences - the Baka Fighter cabinet's duel track while the casino
  floor's is still open - so `--retail-keyon-owner` keeps one (`1` the field
  slot, `3` a battle or minigame track), and `--pin-bgm` keeps `--bgm-id`
  playing over the scene's own op-`0x35` starts.

### Result

On `s3_rimelm_freeroam` (track `2016`) a 597-vsync census reads
**`292` engine key-ons against `292` retail**, every one matched. No drops:
the allocator never returns its out-of-range sentinel, so every note-on the
score issues reaches the KON register. The same holds across the field states
cold-booted from a memory card, the Gobu Gobu battle (`2026`), the title menu
(`2065`) and the minigames - the casino floor (`2018`), the Baka Fighter duel
(`2055`), the dance (`2060`), the fishing pond (`2017`) - with one exception:
`dolk2_market_noa` reads `358` against `357`. Its odd key-on is not explained:
it is not a KON parked behind a transfer ([below](#a-key-on-is-never-deferred)),
and the state is on the patched-disc audit's re-shoot list
([measurement threads](../../reference/open-rev-eng-threads.md#measurement--tooling)).

### A key-on is never deferred

`FUN_8006B854` (`SpuSetKey`) has a second path
under `_DAT_8007AF38 & 1` (the branch at `0x8006B88C`) that writes the mask into
shadow words for a later flush instead of the KON register, and `FUN_8006A7C8`
has the same fork for the voice attributes. The word is libspu's event-queueing
switch, not a transfer-busy flag, and nothing turns it on: across SCUS and every
based overlay image its one store is `SpuInit`'s `sw zero` (`FUN_800693D8`,
`0x800694B8`), with no gp-relative, `lui`-pair or base-plus-displacement writer
(`find-address-word-refs.py`, `find-gp-relative-refs.py --va 0x8007af38`). A
PCSX-Redux run agrees
([`autorun_seq_calc_clock.lua`](../../../scripts/pcsx-redux/autorun_seq_calc_clock.lua)):
on `rugi_field_card_boot` (1200 vsyncs) and across `s4_rimelm_door_transition`'s
scene load (900 vsyncs) the calc `FUN_80062F98` runs exactly once a vsync, and
every KON (168 and 102 of them) comes from the flush (`ra = 0x80065F7C`) within
`17300` cycles of its calc's entry, under a twentieth of a vsync. That flush
runs at the head of the calc (`jal 0x80065BAC` at `0x80062FDC`), ahead of the
calc's own event read, so it keys what the previous calc staged: on
`kor5_post_436_organic`
([`autorun_score_first_key.lua`](../../../scripts/pcsx-redux/autorun_score_first_key.lua))
calc `24` reads the score's first note (read offset `118 -> 148`, the voice
records' `+0x6` up) and calc `25`'s flush writes its KON. The port stages the
note in the vsync it fires in and writes the KON at that vsync's end, the same
instant, so its key-on is retail's, and no residual of a key-on census or of
the cast channel is a parked mask.

The sequencer rules the census pins, each of which moves the count when
broken: every tone layered over a key keys a voice
([voice allocator](sequencer-voices.md#voice-allocator--key-onoff-flush-the-middle-tier)); a note
on an unused program slot keys none
([`vab.md`](../../formats/vab.md#program-slots-vs-packed-tone-pages)); a note
released inside its own flush period never keys; and a repeated note-on of a
key already sounding on its channel keys fresh voices without releasing the
first (`FUN_80061B24` calls `FUN_80066308` straight). Two states need a
different track than their scene's: `rikuroa_pre_caruban` plays `2028` from
sequence slot `3` while `_DAT_8007BAC8` still names `2006`, and
`retock_field_card_boot`'s story flags select `2015` where the port's
free-roam staging starts `2005`.

Two cautions when reading a capture beside a census. A pitch-Jaccard alignment
lands on a bar that *rings* the same pitches, which need not be the bar that
*keys* the same notes: on `s3_rimelm_freeroam` the capture aligns at engine
frame `3103` and the census's key-on rhythm at `2936`, one phrase earlier, so
an edge ratio of `1.148` there is not a key-on surplus. And the allocator's
free-voice test reads each voice's envelope back off the SPU (`FUN_80065BAC`
stores `ENVX`, fetched by `FUN_8006C9A8`, into `+0x06` of the `0x801CDB50`
record at `0x80065C24`), so on PCSX-Redux even the voice index a note lands on
varies from run to run of one state.

## The Field↔Battle swap is not on this axis

The per-voice oracle above pairs no battle-entry window. What a fight does to the
music is measured separately, by the [battle music timeline](bgm-scene-entry.md#the-battle-music-timeline).
The default battle track is the global-pool id `2026`
(`music_labels::BATTLE_THEME_1_BGM_ID`), which resolves through the `music_01`
bank arm of `route_bgm_events` (`music_bank_entry_bytes` → `start_owned_vab`),
the path the disc-gated `global_bgm_owned_vab_disc` test pins. The swap *contract*
(track stash → battle start → field restore) is pinned at the `World` level
(`battle_bgm_swaps_on_encounter_and_restores_on_finish`,
`playable_default_swaps_to_the_standard_battle_theme`). The battle key-on
census above covers the battle theme's notes once it is playing.
