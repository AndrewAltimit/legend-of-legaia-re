# SsAPI sequencer: pitch and voices

Part of [audio](../audio.md): how a note's pitch is computed, how the library chooses and releases
voices, and the per-channel event handlers.

<a id="the-key-on-pitch-law---note-against-the-tones-center"></a>

## Key-on pitch

A note's pitch depends on its distance from the tone's `center` note, plus the tone's fine-tune.
Both key-on paths use the same arithmetic and write the result straight into the SPU voice's pitch
register, with no later rescale:

```text
  fine, carry = per-path from the tone's shift byte
  n           = note + 60 - center + carry
  pitch       = PITCH[(n % 12) * 16 + fine]  shifted by  (n / 12 - 5)
```

`PITCH` is the 192-entry `u16` table at `DAT_8007A940` (`SCUS_942.54` file offset `0x6B140`),
exactly `floor(0x1000 * 2^(k/192))` for every entry: one octave at 1/16-semitone resolution.
`n / 12` and `n % 12` truncate toward zero (MIPS `div`), so `note == center` selects
`PITCH[0] = 0x1000`.

- **A tone on its own centre note plays at 44.1 kHz.** There is no separate source-rate factor. A
  22.05 kHz VAG body is authored with `center` twelve semitones above the key it sounds at, so the
  formula gives `0x800`. Multiplying by a `22050/44100` ratio as well puts every voice an octave
  low.
- **`shift` raises the pitch** by `shift/128` of a semitone, quantised to 1/16. The unit is 1/128
  semitone, not a hundredth, and the correction is never downward.

The two paths differ only in how the fine index is formed:

| Path | Entry | Fine index |
|---|---|---|
| Sequencer note-on | `FUN_80066308` → `FUN_80066d8c` | `min(shift >> 3, 15)`; saturates, never carries a semitone |
| SFX / direct key-on | `FUN_80065034` → `FUN_80066e50` | `(0x40 + shift) >> 3`; `>= 16` carries one whole semitone and keeps the remainder |

A sound effect therefore plays **half a semitone above** the sequencer's pitch for the same
`(tone, note)`. `FUN_80065034`'s sixth argument is the `0x40` in its formula, and it is the
literal `0x40` at every traced call site (the cue-ring drainer `FUN_80016B6C`'s both arms, the
per-actor trigger under `FUN_80021DF4`, the slot-machine / dance / debug overlays' direct
key-ons). Both paths pass the result to `FUN_80067550`, which stores it at `0x801CE084 + voice*16`
(SPU voice `+4` = pitch) and ORs the flush flags.

Across catalogued mednafen states, 126 of the 128 voices whose note-staging record
(`0x801CDB50 + voice*54`) holds a non-zero pitch match this formula from the record's
`(note, program, tone)` and the live bank, sequencer and SFX voices (record `+0x10 == 0x21`)
alike. The two misses' banks were swapped after the key-on.

Port: `compute_pitch` + `PitchPath` in
[`crates/engine-audio/src/vab_bind.rs`](../../../crates/engine-audio/src/vab_bind.rs); `play_note`
takes the sequencer arm and `play_tone` the cue arm. The table is computed from its closed form
and not carried as data. `see ghidra/scripts/funcs/80065034.txt`, `80066e50.txt`, `80066d8c.txt`,
`80067550.txt`, `80066308.txt`.

<a id="voice-allocator--key-onoff-flush-the-middle-tier"></a>

## Voice allocation and flush

Between the SEQ event dispatch and the 24-voice SPU write `FUN_8006C048`, libsnd chooses a voice
for each note and collects the key-ons and key-offs, and it writes them to the SPU once per calc.
The choice takes the first silent voice, and otherwise takes over the voice with the lowest
priority. `engine-audio`'s `spu::voice` + `Spu::key_on_mask` / `key_off_mask` reimplement this
tier.

| Function | Role |
|---|---|
| `FUN_80066B00()` | **The voice-allocation scan** (winner lands at `_DAT_801CE362`). Ascending scan over the `_DAT_801CDB50` records: the **first** unreserved + envelope-silent voice wins, scan stops. Else steal the minimum-priority voice with priority `<=` the request (threshold starts at the tone `prior`, tightens per lower priority seen); ties: lowest envelope, then largest age. No candidate → returns the voice count as an out-of-range sentinel; the note is **dropped** ([with a stray store](#a-dropped-layer-zeroes-voice-0s-staged-adsr2)). On success every age increments, the winner's resets and adopts the request priority. `0x63` is the sentinel 99 "no voice", not a loop count. |
| `FUN_80065BAC()` | **Per-frame voice flush** (SsSeqCalc tier). Advances ring index `_DAT_801CE204`, clears the new ring word, services each voice via `FUN_8006C9A8`, records envelope-silent voices into `_DAT_801CE208[ring]`; voices silent across the ring get the in-use marker cleared (marker 2 → `SpuSetNoiseVoice(0, all)`, `FUN_8006A7A4`). Stages per-voice vol/pitch/addr/ADSR attrs per the `_DAT_801CE060` flag bits through `FUN_8006C048`, flushes sounding/key-on/key-off masks to the SPU, zeroes the sounding + key-on accumulators. It does not choose voices. |
| `FUN_800675C8()` | **Key-OFF / release sweep** (no callees, pure state). Scans sounding voices, clears the per-voice flag `_DAT_801CE060`, sets the key-off accumulator `_DAT_801CDB4C/4E`, updates the sounding mask `_DAT_801CE248/24A`. |
| `FUN_80065FE8()` | **All-voice reset / calc-top.** Zeroes every mask (`DB48/4A/4C/4E`, `E248/24A`) + voice flags, drives `FUN_80065BAC` over the active set, installs the SPU transfer-callback block (`FUN_8006BC70`). A `Spu` reset + one `Sequencer` tick pass. |

<a id="port"></a>

### Port of the allocator

`alloc_voice` is the scan (`// PORT: FUN_80066B00`). It reads the held mark `+0x1D` and the
envelope `+0x06` as the flush last read them (`Sequencer::read_envelopes`) and not from the live
voice, because retail reads `ENVX` ahead of the KON and KOFF it is about to write, a vsync after
the note-on that staged them.

- A key-on raises the mark and stores `0x7FFF`.
- A note-off lowers the mark at once (`FUN_80067480`), which frees the voice when its envelope
  reads zero.
- A held note whose sample has ended is released by the silent history.
- A cue's key-on marks the voice held at age zero and keeps the last note's priority
  (`FUN_80065034` writes neither `+0x1A` nor the ring beyond clearing it). The port detects it by
  the voice's key-on count at the next flush.

<a id="a-note-off-goes-by-program-and-key-not-by-channel"></a>

### Note-off matching

A note-off matches voices by program and key and does not look at the channel. `FUN_8006688C`
releases every record whose owner, VAB, `+0x14` program and `+0x0E` key match, with the program
taken from the channel as it stands now (`rec[+0x37 + ch]`). Two effects follow: a channel that
changed program since it keyed does not find its note, which holds until something takes the
voice; and a note on another channel with the same program and key is released with it.

<a id="a-volume-or-pan-move-walks-the-records-too"></a>

### Volume and pan changes

A volume or pan change also finds its voices through the records, released voices included.

- **Channel volume and pan** (`0xB7` and `0xBA`, `FUN_80060EBC`, `FUN_80060F8C`) call
  `FUN_8006861C`. It rebuilds every voice whose record names the sequence and the channel's
  program, from the record's velocity and the event's volume and pan, each floored at `1`. A pan
  change moves a tail that is still ringing (the Baka Fighter theme does this constantly), and a
  pan of `0` leaves the far side very quiet but not silent.
- **Sequence volume** (`FUN_80067E9C`) rebuilds every record the sequence owns from its own
  channel volume and **the pan the note keyed with** (`+0x0A`, which no CC writes). A duck or fade
  therefore returns a panned note to its original position. The pause's zero level also goes
  through this routine, so it cuts release tails too.

Port: `Sequencer::remix_program`, `remix_all`, `note_off`, over the per-voice `VoiceNote` records.

<a id="the-walks-run-against-the-port-one-by-one"></a>

### Comparison with the retail code

`crates/retail-exec/tests/libsnd_voices.rs` runs the retail routines off the disc against the
port. It places one random record file on both sides over a synthetic bank (sounding or released
notes, cue-taken voices, records of another sequence or bank; `Sequencer::seat_voice_record`) and
compares the shadow registers and dirty bits with the port's voices. The routines are
`FUN_8006688C` (note-off), `FUN_80067C1C` (bend), `FUN_8006861C` (re-volume), `FUN_80067E9C`
(sequence volume), `FUN_80065BAC` (envelope read and silent history), `FUN_80065034` (cue key-on),
`FUN_80026740` (BGM pause) and `FUN_80026520` (source close).

They agree, with two inaudible differences the test accepts: retail's note-off re-sends KOFF to a
released voice whose record still matches, and the port's pause keys off at once where retail's
next calc does, under a level that is already zero.

Provenance: per-instruction read of the dumps' disassembly sections, and [the sequencer differential](differentials.md#the-keying-differential). `see ghidra/scripts/funcs/80066b00.txt`, `80065bac.txt`, `80065978.txt`, `80066308.txt`, `8006688c.txt`, `8006861c.txt`, `80067e9c.txt`.

<a id="the-silent-historys-phase"></a>

### Silent history

A voice whose note was never released is freed after its envelope has read zero for fifteen or
sixteen flushes. The flush steps its ring index `_DAT_801CE204` once a calc from boot, whatever
plays (`0x80065BAC..0x80065BE4`), and the release test ANDs the fixed words `0..14`
(`0x80065CA4..0x80065CB4`). A voice falling silent with the index at `14` or below is released
after fifteen flushes if its run stays clear of word `15`, and after sixteen if it crosses it.

A run from a fresh index can therefore free such voices a vsync off retail, and the next note-on
takes another voice ([a measured case](case-notes.md#voice-numbers-and-the-silent-history)). Only
voice numbers change. [Sequencer differential](differentials.md#the-keying-differential) sets the
state's index on both sides (from index `0` it reads about twice the `voice` rows), and the [track
render](pcm.md) starts its score on the phase that arrives at the state's index. The phase changes
no PCM row, because no state's score contends for a voice there.

<a id="a-dropped-layer-zeroes-voice-0s-staged-adsr2"></a>

### Dropped notes

When the scan finds no voice the note is dropped, and a stray store damages voice `0`. The scan
returns the voice count, and its tail still stores to the winner's record: `sh zero,-0x2486(at)`
at `0x80066D74` is `rec + 0x2A` of record `24`, one past the table at `0x801CDB50` (stride
`0x36`). That address is `0x801CE08A`, the ADSR2 word of voice `0`'s shadow registers at
`0x801CE080`.

A voice-0 note-on staged earlier in the same calc (`FUN_80065978` writes the shadow, raises flag
`0x30`) goes out at the next flush with ADSR2 `0`, a sustain rising at the fastest rate and an
instant release, where the tone holds `5FC8`. One staged after the drop writes the shadow again.
Port: `Sequencer::note_dropped`, which zeroes the ADSR2 of the voice-0 key-on it finds staged ([a
track that shows it](case-notes.md#dropped-note-in-track-2064)).

<a id="a-note-on-keys-one-voice-per-covering-tone"></a>

### Layered tones

A note-on keys one voice for each tone whose key range covers the note, so a two-tone (two-sample)
instrument sounds on two voices. `FUN_80068568` records every tone of the program's page (count
`0x801CE348`, page `0x801CE34F`) with `min (+6) <= key <= max (+7)`. `FUN_80066308` runs the scan
and key-on once per recorded tone (`0x800664F0..0x8006684C`) with that tone's `prior`, and skips
only a layer whose scan fails.

Port: `VabBank::layer_tones`, `Sequencer::key_layer`. The [key-on
census](trace-oracle.md#count-the-key-ons-not-the-edges) reads `173` against `173` on `vozz`
(`2004`), where keying only the first covering tone reads `165`.

<a id="a-key-on-waits-for-the-flush-and-a-key-off-before-it-cancels-it"></a>

### Key-on and key-off in one vsync

A note released in the same vsync it was keyed never sounds. A note-on only ORs its voice into the
key-on accumulator `_DAT_801CDB48/4A`, and `FUN_80065BAC` writes it once per `SsSeqCalc`, after
the key-off mask. The key-off `FUN_80067480` sets the voice's key-off bit and clears every
accumulated key-off bit from the key-on accumulator (`0x80067500..0x80067544`), so such a note
allocates a voice and appears only in the KOFF mask.

The port does the same (`Sequencer::flush_key_ons`, every `FLUSH_SAMPLES` = one 60 Hz vsync of SPU
samples): the voice is reserved at the note-on and keyed at the period's end unless a note-off
cancelled it. The census agrees exactly on `tunnelb` (`2007`, `291`) and `korb2` / `uru` (`2008`).

<a id="spu-command-shims-0x81-scaling--0127--016383"></a>

## SPU command functions

Both take `0..127` on each side:

| Function | Role |
|---|---|
| `FUN_80062AA0(x, y)` | `SsSetMVol` - packs `[cmd=3, x*0x81, y*0x81]` (`0..16383`), calls `FUN_8006BCB4` (SPU-cmd dispatcher). |
| `FUN_80065440(l, r)` | `SsUtSetReverbDepth` - packs `[mask=6, l*0x7FFF/127, r*0x7FFF/127]` at `0x801CE250`, calls `SpuSetReverbModeParam` (`FUN_8006ACBC`). |

<a id="per-channel-event-handlers-over-_dat_801cd2c0-the-0x80060a1c0x80061bf8-family"></a>

## Event handlers

One routine handles each event class of a channel, in the `0x80060A1C..0x80061BF8` range. Sixteen
SCUS routines share one prologue: `(seq_no, channel_no, value)` as sign-extended halfwords,
`seq_tab = *(u32 *)(_DAT_801CD2C0 + seq_no*4)`, plus `channel_no * 0xB0`. All but `FUN_80061B24`
end by calling `FUN_80061C68` and storing the result at the stream cursor `+0x90`. `FUN_8006171C`
dispatches to them. The `0xB0` stride and `+0x90` cursor identify an unfamiliar `0x80060xxx` /
`0x80061xxx` member.

| Function | Record bytes written | Reading |
|---|---|---|
| `FUN_80060A1C` | `+0x00` (cursor), `+0x26` | Re-seeds the program/bank byte from the stream and re-publishes the cursor. |
| `FUN_80060A94` | (voice fan-out only) | The largest leaf: walks the channel's active-voice list and calls `FUN_80064CF0` / `FUN_80064DF8` / `FUN_800655CC` per voice. Note-level event. |
| `FUN_80060EBC` | `+0x60` (per-voice halfword) | Writes a per-voice halfword then re-triggers through `FUN_8006861C`. |
| `FUN_80060F8C` | `+0x27` | Sets the tone/region byte then re-triggers through `FUN_8006861C`. |
| `FUN_80061054` | - | Calls `FUN_80067D0C` then `FUN_8006861C` with the `+0x60` halfword - a re-key of sounding voices. |
| `FUN_8006113C` | - | Branches on `value < 0x40`: `FUN_80065B88` (transpose reset) or `FUN_80065B98` (transpose mode 2). |
| `FUN_800611E4` | - | Controller 91, reverb depth: calls `SsUtSetReverbDepth(value, value)` (`FUN_80065440`). No score on the disc carries it. |
| `FUN_8006126C` | `+0x15`, `+0x1A`, `+0x1C`, `+0x1D`, `+0x1F` | Loop/repeat bookkeeping: latches a pending count at `+0x1D`, clears `+0x1C`, sets the busy flag `+0x15`. |
| `FUN_8006139C` | `+0x00`, `+0x08`, `+0x15`, `+0x1B`, `+0x1C`, `+0x1D`, `+0x1F`, `+0x90` | The loop-close twin of the above: rewinds the cursor from the saved pointer at `+0x08` and clears the busy flag. |
| `FUN_800614D0` | `+0x18`, `+0x1E` | Sets state byte `+0x18`, bumps the nesting counter `+0x1E`. |
| `FUN_80061540` | `+0x19`, `+0x1E` | Same shape for the sibling state byte `+0x19`. |
| `FUN_800615B0` | `+0x18`, `+0x19` | Clears both of the above, then `FUN_8006558C` / `FUN_80065B88`. |
| `FUN_8006166C` | `+0x00` | Cursor-only skip; forwards to `FUN_80067C1C`. |
| `FUN_80061954` | `+0x00`, `+0x52`, `+0x54`, `+0x94` | The tempo meta: `+0x94` = the integer BPM, `+0x54` = the per-vsync tick budget and `+0x52` = the sub-frame divider ([tempo](sequencer.md#where-wall-clock-tempo-becomes-an-integer-tick-step)) - not a volume pair or a cursor. |
| `FUN_80061B24` | - | The one member that does **not** end in `FUN_80061C68`: it calls `FUN_80066308` (note-trigger dispatch) and `FUN_8006688C` directly. |
| `FUN_80061BF8` | - | Minimal leaf - decode the varint, store the cursor, return. |

Provenance: `see ghidra/scripts/funcs/80060a1c.txt`, `80060a94.txt`, `80060ebc.txt`, `80060f8c.txt`, `80061054.txt`, `8006113c.txt`, `800611e4.txt`, `8006126c.txt`, `8006139c.txt`, `800614d0.txt`, `80061540.txt`, `800615b0.txt`, `8006166c.txt`, `80061954.txt`, `80061b24.txt`, `80061bf8.txt`.

<a id="further-libsnd--libspu-leaves"></a>

## Further libsnd and libspu functions

| Function | Role |
|---|---|
| `FUN_80064BD0` | VAB-slot teardown: builds a default voice-attr block on the stack (pitch `0x1000`, `0x80FF`, `0x4000`) and loops `_DAT_801CDB44` times over the `0x36`-stride voice-driver records from `_DAT_801CDB52`, clearing each and calling `FUN_8006C048` then `FUN_80067480(1)`. |
| `FUN_80065B98` | Transpose-mode setter - stores `2` to `_DAT_801CE2E8`, the global `FUN_80065B88` zeroes; `FUN_8006113C` picks between the two. |
| `FUN_80066D8C` | Octave/semitone → SPU pitch-step converter: divides the key by 12 for the octave, indexes the pitch table at `DAT_8007A940`, then shifts by `octave - 5` (left when positive, right when negative). Sibling of `FUN_80066E50`; [the key-on pitch law](#the-key-on-pitch-law---note-against-the-tones-center). |
| `FUN_80068C70` | `SsSetStereo` - zeroes the mono-fold flag `_DAT_801CE330`. (Its `SsSetMono` twin `FUN_80068C5C` sets it to `1`.) |
| `FUN_800693B8` | One-argument shim - tail-calls `FUN_800693D8(0)`, the SPU key/reset routine. |
| `FUN_8006B684` | `SpuSetReverbVoice` - calls `FUN_8006A7C8(a0, a1, 0xCC, 0xCD)`, the halfword indices of the `EON` pair. |
| `FUN_8006C9E4` / `FUN_8006CA04` / `FUN_8006D2F0` / `FUN_8006E600` | **Not libspu** - argument-free shims and helpers of the libpad driver; see [the `0x801CE628` cluster](libpad-rumble.md#not-ssapi-the-0x801ce628-cluster-is-libpad). |
| `FUN_8005EBFC` | Single-hop shim onto `FUN_8005F024`. |

Provenance: `see ghidra/scripts/funcs/80064bd0.txt`, `80065b98.txt`, `80066d8c.txt`, `80068c70.txt`, `800693b8.txt`, `8006b684.txt`, `8006c9e4.txt`, `8006ca04.txt`, `8006d2f0.txt`, `8006e600.txt`, `8005ebfc.txt`.

<a id="renderer-citation-correction"></a>

## Relation to the renderer

None of the functions in this cluster belongs to libgpu / libgs. `FUN_80061EDC` / `FUN_80067E9C` /
`FUN_80066E50` / `FUN_80067550` are libsnd. They appear in xrefs from per-frame draw loops near
`FUN_80026410+` only because battle / field code triggers SFX cues during render passes.

## From script to sequencer

Field-VM op `0x35` writes `_DAT_8007BAC8 = bgm_id`, `FUN_800243F0` loads the track's stream via
the [streaming-asset path](../../formats/scene-bundles.md), and the score chunk is passed to
`FUN_80062340` for sequencer playback. The port replaces the whole cluster with
`legaia-engine-audio`'s `Sequencer`.
