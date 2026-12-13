# SsAPI sequencer: pitch, voice allocation and the event handlers

Part of [audio](../audio.md): the key-on pitch law, the voice allocator and flush, the SPU shims and the per-channel handlers.

## The key-on pitch law - `note` against the tone's `center`

Both key-on paths converge on one arithmetic, written straight into the SPU voice's pitch register with no later rescale.

```text
  fine, carry = per-path from the tone's shift byte
  n           = note + 60 - center + carry
  pitch       = PITCH[(n % 12) * 16 + fine]  shifted by  (n / 12 - 5)
```

`PITCH` is the 192-entry `u16` table at `DAT_8007A940` (`SCUS_942.54` file offset `0x6B140`), exactly `floor(0x1000 * 2^(k/192))` for every entry - one octave at 1/16-semitone resolution. `n / 12` and `n % 12` truncate toward zero (MIPS `div`). So `note == center` selects `PITCH[0] = 0x1000`:

- **Unity is 44.1 kHz, what a tone plays at on its own centre note**, with no separate source-rate factor: a 22.05 kHz VAG body is authored with `center` twelve semitones above the key it sounds at, so the law lands on `0x800`. Folding a `22050/44100` ratio in as well puts every voice an octave low.
- **`shift` raises the pitch** by `shift/128` of a semitone, quantised to 1/16: a positive fine-tune in 1/128-semitone units, not centi-semitones and not a downward correction.

The two paths differ only in how the fine index is formed:

| Path | Entry | Fine index |
|---|---|---|
| Sequencer note-on | `FUN_80066308` → `FUN_80066d8c` | `min(shift >> 3, 15)`; saturates, never carries a semitone |
| SFX / direct key-on | `FUN_80065034` → `FUN_80066e50` | `(0x40 + shift) >> 3`; `>= 16` carries one whole semitone and keeps the remainder |

`FUN_80065034`'s sixth argument is that `fine`: the literal `0x40` at every traced call site (the cue-ring drainer `FUN_80016B6C`'s both arms, the per-actor trigger under `FUN_80021DF4`, the slot-machine / dance / debug overlays' direct key-ons). So a **cue keys half a semitone above** the sequencer's pitch for the same `(tone, note)`. Both paths hand the result to `FUN_80067550`, which stores it at `0x801CE084 + voice*16` (SPU voice `+4` = pitch) and ORs the flush flags.

Across catalogued mednafen states, 126 of the 128 voices whose note-staging record (`0x801CDB50 + voice*54`) holds a non-zero pitch match this law from the record's `(note, program, tone)` and the live bank - sequencer and SFX voices (record `+0x10 == 0x21`) alike; the two misses' banks were swapped after the key-on.

Port: `compute_pitch` + `PitchPath` in [`crates/engine-audio/src/vab_bind.rs`](../../../crates/engine-audio/src/vab_bind.rs); `play_note` takes the sequencer arm and `play_tone` the cue arm. The table is computed from its closed form rather than carried as data. `see ghidra/scripts/funcs/80065034.txt`, `80066e50.txt`, `80066d8c.txt`, `80067550.txt`, `80066308.txt`.

## Voice allocator + key-on/off flush (the middle tier)

Between the SEQ event dispatch and the 24-voice SPU broadcaster `FUN_8006C048` sits the voice allocator and the key-on/off mask accumulator - the tier `engine-audio`'s `spu::voice` + `Spu::key_on_mask` / `key_off_mask` reimplement, and where keying parity is decided.

| Function | Role |
|---|---|
| `FUN_80066B00()` | **The voice-allocation scan** (winner lands at `_DAT_801CE362`). Ascending scan over the `_DAT_801CDB50` records: the **first** unreserved + envelope-silent voice wins, scan stops. Else steal the minimum-priority voice with priority `<=` the request (threshold starts at the tone `prior`, tightens per lower priority seen); ties: lowest envelope, then largest age. No candidate → returns the voice count as an out-of-range sentinel; the note is **dropped** ([with a stray store](#a-dropped-layer-zeroes-voice-0s-staged-adsr2)). On success every age increments, the winner's resets and adopts the request priority. `0x63` is the sentinel 99 "no voice", not a loop count. |
| `FUN_80065BAC()` | **Per-frame voice flush** (SsSeqCalc tier). Advances ring index `_DAT_801CE204`, clears the new ring word, services each voice via `FUN_8006C9A8`, records envelope-silent voices into `_DAT_801CE208[ring]`; voices silent across the ring get the in-use marker cleared (marker-2 → reverb release `FUN_8006A7A4`). Stages per-voice vol/pitch/addr/ADSR attrs per the `_DAT_801CE060` flag bits through `FUN_8006C048`, flushes sounding/key-on/key-off masks to the SPU, zeroes the sounding + key-on accumulators. It does not choose voices. |
| `FUN_800675C8()` | **Key-OFF / release sweep** (no callees, pure state). Scans sounding voices, clears the per-voice flag `_DAT_801CE060`, sets the key-off accumulator `_DAT_801CDB4C/4E`, updates the sounding mask `_DAT_801CE248/24A`. |
| `FUN_80065FE8()` | **All-voice reset / calc-top.** Zeroes every mask (`DB48/4A/4C/4E`, `E248/24A`) + voice flags, drives `FUN_80065BAC` over the active set, installs the SPU transfer-callback block (`FUN_8006BC70`). A `Spu` reset + one `Sequencer` tick pass. |

### Port

`alloc_voice` is the scan (`// PORT: FUN_80066B00`), reading the held mark `+0x1D` and the envelope `+0x06` as the flush last read them (`Sequencer::read_envelopes`), not the live voice: retail reads `ENVX` ahead of the KON and KOFF it is about to write, a vsync after the note-on that staged them. A key-on raises the mark and stores `0x7FFF`; a note-off lowers it at once (`FUN_80067480`), freeing the voice when its envelope reads zero; a held note whose sample has ended is let go by the silent history. A cue's key-on marks the voice held at age zero and keeps the last note's priority (`FUN_80065034` writes neither `+0x1A` nor the ring beyond clearing it); the port detects it by the voice's key-on count at the next flush.

### A note-off goes by program and key, not by channel

`FUN_8006688C` releases every record whose owner, VAB, `+0x14` program and `+0x0E` key match, the program being the channel's as it stands now (`rec[+0x37 + ch]`). So a channel that changed program since it keyed does not find its note, which holds until something steals the voice, and a note on another channel sharing the program and key is released with it.

### A volume or pan move walks the records too

`0xB7` and `0xBA` (`FUN_80060EBC`, `FUN_80060F8C`) call `FUN_8006861C`, which rebuilds every voice whose record names the sequence and the channel's program, released ones included, from the record's velocity and the event's volume and pan, each floored at `1`. A pan move swings a tail still ringing (the Baka Fighter theme does this constantly), and a pan of `0` leaves the far side at a whisper, not silence.
The sequence-volume walk `FUN_80067E9C` rebuilds every record the sequence owns from its own channel volume and **the pan the note keyed with** (`+0x0A`, which no CC writes), so a duck or fade puts a moved note back where it keyed; the pause's zero level goes through it, cutting release tails too. Port: `Sequencer::remix_program`, `remix_all`, `note_off`, over the per-voice `VoiceNote` records.

### The walks run against the port one by one

`crates/retail-exec/tests/libsnd_voices.rs` seats one random record file on both sides over a synthetic bank (sounding or released notes, cue-taken voices, records of another sequence or bank; `Sequencer::seat_voice_record`), runs `FUN_8006688C` (note-off), `FUN_80067C1C` (bend), `FUN_8006861C` (re-volume), `FUN_80067E9C` (sequence volume), `FUN_80065BAC` (envelope read and silent history), `FUN_80065034` (cue key-on), `FUN_80026740` (BGM pause) and `FUN_80026520` (source close) off the disc, and compares the shadow registers and dirty bits with the port's voices.
They agree, with two folded, inaudible differences: retail's note-off re-sends KOFF to a released voice whose record still matches, and the port's pause keys off at once where retail's next calc does, under a level already zero.

Provenance: per-instruction read of the dumps' disassembly sections, and [the keying differential](differentials.md#the-keying-differential). `see ghidra/scripts/funcs/80066b00.txt`, `80065bac.txt`, `80065978.txt`, `80066308.txt`, `8006688c.txt`, `8006861c.txt`, `80067e9c.txt`.

### The silent history's phase

The flush steps its ring index `_DAT_801CE204` once a calc from boot, whatever plays (`0x80065BAC..0x80065BE4`), and the release test ANDs the fixed words `0..14` (`0x80065CA4..0x80065CB4`). So a voice falling silent with the index at `14` or below is let go after fifteen flushes if its run stays clear of word `15`, after sixteen if it crosses it.
A run from a fresh index frees such voices a vsync off retail, and the next note-on takes another voice: on `2013` from `theeder_summon_mid_cast` retail keys `6, 8, 9`, a run from index `0` keys `6, 9, 10` (voice `8` silent since index `0` on retail's side, `9` on the port's). Only voice numbers move. [The keying differential](differentials.md#the-keying-differential) seats the state's index on both sides (from index `0` it reads about twice the `voice` rows), and the [track render](pcm.md) starts its score on the phase that lands on the state's index. The phase changes no PCM row: no state's score contends for a voice there.

### A dropped layer zeroes voice 0's staged ADSR2

When the scan finds no voice it returns the voice count, and its tail still stores to the winner's record: `sh zero,-0x2486(at)` at `0x80066D74` is `rec + 0x2A` of record `24`, one past the table at `0x801CDB50` (stride `0x36`) - `0x801CE08A`, the ADSR2 word of voice `0`'s shadow registers at `0x801CE080`.
A voice-0 note-on staged earlier in the same calc (`FUN_80065978` writes the shadow, raises flag `0x30`) goes out at the next flush with ADSR2 `0` - a sustain rising at the fastest rate and an instant release - where the tone holds `5FC8`; one staged after the drop writes the shadow afresh. The retail interpreter shows it on `s2_rimelm_town01`'s `2064`: at calc `12651` the note-on's `0x80065B50` writes `5FC8` and `0x80066D74` writes `0` over it. Port: `Sequencer::note_dropped`, which zeroes the ADSR2 of the voice-0 key-on it finds staged; `2064` reads alike in every channel but `level`.

### A note-on keys one voice per covering tone

`FUN_80068568` records every tone of the program's page (count `0x801CE348`, page `0x801CE34F`) with `min (+6) <= key <= max (+7)`; `FUN_80066308` runs the scan and key-on once per recorded tone (`0x800664F0..0x8006684C`) with that tone's `prior`, skipping only a layer whose scan fails. A two-tone (two-sample) instrument sounds on two voices. Port: `VabBank::layer_tones`, `Sequencer::key_layer`; the [key-on census](trace-oracle.md#count-the-key-ons-not-the-edges) reads `173` against `173` on `vozz` (`2004`), where keying only the first covering tone reads `165`.

### A key-on waits for the flush, and a key-off before it cancels it

A note-on only ORs its voice into the key-on accumulator `_DAT_801CDB48/4A`; `FUN_80065BAC` writes it once per `SsSeqCalc`, after the key-off mask. The key-off `FUN_80067480` sets the voice's key-off bit and clears every accumulated key-off bit from the key-on accumulator (`0x80067500..0x80067544`), so a note released in the same vsync it keyed never sounds: it allocates a voice and appears only in the KOFF mask.
The port does the same (`Sequencer::flush_key_ons`, every `FLUSH_SAMPLES` = one 60 Hz vsync of SPU samples): the voice is reserved at the note-on and keyed at the period's end unless a note-off cancelled it. The census agrees exactly on `tunnelb` (`2007`, `291`) and `korb2` / `uru` (`2008`).

## SPU command shims (`*0x81` scaling = 0..127 → 0..16383)

| Function | Role |
|---|---|
| `FUN_80062AA0(x, y)` | `SsSetMVol` - packs `[cmd=3, x*0x81, y*0x81]`, calls `FUN_8006BCB4` (SPU-cmd dispatcher). |
| `FUN_80065440(p1, p2)` | Single-shot SPU command (likely `SsUtKeyOn` or `SsUtPitchBend`) - `[cmd=6, p1*0x81, p2*0x81]`, calls `FUN_8006ACBC` (sister of `FUN_8006BCB4`). |

## Per-channel event handlers over `_DAT_801CD2C0` (the `0x80060A1C..0x80061BF8` family)

Sixteen SCUS routines share one prologue: `(seq_no, channel_no, value)` as sign-extended halfwords, `seq_tab = *(u32 *)(_DAT_801CD2C0 + seq_no*4)`, plus `channel_no * 0xB0`. All but `FUN_80061B24` end by calling `FUN_80061C68` and storing the result at the stream cursor `+0x90`: they are the leaves of the dispatch `FUN_8006171C` drives, one per event class. The `0xB0` stride and `+0x90` cursor identify an unfamiliar `0x80060xxx` / `0x80061xxx` member.

| Function | Record bytes written | Reading |
|---|---|---|
| `FUN_80060A1C` | `+0x00` (cursor), `+0x26` | Re-seeds the program/bank byte from the stream and re-publishes the cursor. |
| `FUN_80060A94` | (voice fan-out only) | The largest leaf: walks the channel's active-voice list and calls `FUN_80064CF0` / `FUN_80064DF8` / `FUN_800655CC` per voice. Note-level event. |
| `FUN_80060EBC` | `+0x60` (per-voice halfword) | Writes a per-voice halfword then re-triggers through `FUN_8006861C`. |
| `FUN_80060F8C` | `+0x27` | Sets the tone/region byte then re-triggers through `FUN_8006861C`. |
| `FUN_80061054` | - | Calls `FUN_80067D0C` then `FUN_8006861C` with the `+0x60` halfword - a re-key of sounding voices. |
| `FUN_8006113C` | - | Branches on `value < 0x40`: `FUN_80065B88` (transpose reset) or `FUN_80065B98` (transpose mode 2). |
| `FUN_800611E4` | - | Forwards `value` to the SPU command shim `FUN_80065440`. |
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

## Further libsnd / libspu leaves

| Function | Role |
|---|---|
| `FUN_80064BD0` | VAB-slot teardown: builds a default voice-attr block on the stack (pitch `0x1000`, `0x80FF`, `0x4000`) and loops `_DAT_801CDB44` times over the `0x36`-stride voice-driver records from `_DAT_801CDB52`, clearing each and calling `FUN_8006C048` then `FUN_80067480(1)`. |
| `FUN_80065B98` | Transpose-mode setter - stores `2` to `_DAT_801CE2E8`, the global `FUN_80065B88` zeroes; `FUN_8006113C` picks between the two. |
| `FUN_80066D8C` | Octave/semitone → SPU pitch-step converter: divides the key by 12 for the octave, indexes the pitch table at `DAT_8007A940`, then shifts by `octave - 5` (left when positive, right when negative). Sibling of `FUN_80066E50`; [the key-on pitch law](#the-key-on-pitch-law---note-against-the-tones-center). |
| `FUN_80068C70` | `SsSetStereo` - zeroes the mono-fold flag `_DAT_801CE330`. (Its `SsSetMono` twin `FUN_80068C5C` sets it to `1`.) |
| `FUN_800693B8` | One-argument shim - tail-calls `FUN_800693D8(0)`, the SPU key/reset routine. |
| `FUN_8006B684` | Two-constant shim - calls `FUN_8006A7C8(a0, a1, 0xCC, 0xCD)`; the constants select the SPU register pair the callee programs. |
| `FUN_8006C9E4` / `FUN_8006CA04` / `FUN_8006D2F0` / `FUN_8006E600` | **Not libspu** - argument-free shims and helpers of the libpad driver; see [the `0x801CE628` cluster](libpad-rumble.md#not-ssapi-the-0x801ce628-cluster-is-libpad). |
| `FUN_8005EBFC` | Single-hop shim onto `FUN_8005F024`. |

Provenance: `see ghidra/scripts/funcs/80064bd0.txt`, `80065b98.txt`, `80066d8c.txt`, `80068c70.txt`, `800693b8.txt`, `8006b684.txt`, `8006c9e4.txt`, `8006ca04.txt`, `8006d2f0.txt`, `8006e600.txt`, `8005ebfc.txt`.

## Renderer-citation correction

None of the functions in this cluster is libgpu / libgs. `FUN_80061EDC` / `FUN_80067E9C` / `FUN_80066E50` / `FUN_80067550` are libsnd; they appear in xrefs from per-frame draw loops near `FUN_80026410+` only because battle / field code triggers SFX cues during render passes.

End to end: field-VM `0x35` writes `_DAT_8007BAC8 = bgm_id`, `FUN_800243F0` loads the track's stream via the [streaming-asset path](../../formats/scene-bundles.md), and the score chunk is handed to `FUN_80062340` for sequencer playback. The port replaces the whole cluster with `legaia-engine-audio`'s `Sequencer`.
