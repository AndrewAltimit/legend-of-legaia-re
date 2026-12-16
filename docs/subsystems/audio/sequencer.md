# SsAPI sequencer: API, tempo and events

Part of [audio](../audio.md): the globals and functions of Sony's sequencer, how tempo becomes
ticks per vsync, and how the event decoder and its handlers split the work.

Legaia plays `.SEQ` music through Sony's PsyQ sequencer library, **libsnd / SsAPI**, statically
linked at SCUS `0x80061B18..0x800681D8` with the standard SsAPI globals. Its update routine
`SsSeqCalc` (`FUN_80062F98`) runs once a vsync; these pages call one run a **calc**. The port's
replacement is [`Sequencer`](port-sequencer.md).

## Globals

| Global | Role |
|---|---|
| `_DAT_801CD2B8` | 16-bit slot-allocation bitmap (`MAX_SEQ_SLOTS = 16`). |
| `_DAT_801CD2C0[16]` | Per-slot pointer table - each entry points at a `0xB0`-byte SsAPI sequence-state struct. |
| `_DAT_801CD2C0[i] + 0x58/0x5A` | Per-slot vol/pan, clamped `0..0x7F`. |
| `_DAT_801CD2C0[i] + 0x88` | Running tick (advanced by the varint delta-time decoder). |
| `_DAT_801CD2C0[i] + 0x98` | Per-slot status flags (bit 0 = paused, bit 1 = active/playing, bit 2 = stopped, bit 3 = end-of-sequence, bit 4/5 = volume-ramp scheduling, bit 8 = ramp lock, bit 0xA = repeat). |
| `_DAT_801CE060` | Per-voice flag bank (32 voices, bit-packed). |
| `_DAT_801CE080..AC` | Voice-attribute slots (per-voice pitch + vol working state). |
| `_DAT_801CE088[voice]` | Voice base-note table (stride 2). |
| `_DAT_801CE204` | Ring index (0..15) into `_DAT_801CE208`, advanced once per `FUN_80065BAC` flush. |
| `_DAT_801CE208` | **16-word silent-history ring**, not a free/busy bitmap: bit `v` of a word is set when voice `v`'s envelope read zero that flush. The release test ANDs words `0..=14` (`slti s1,0xf` at `0x80065CB0`; word 15 is written and never read); a voice set through all of them loses its held mark. |
| `_DAT_801CDB50` | Per-voice driver records (24 × stride `0x36`): `+0x02` allocation age, `+0x06` live envelope level, `+0x1A` note priority, `+0x1D` in-use marker. The state the allocation scan (`FUN_80066B00`) reads. |
| `_DAT_801CE362` | Chosen-voice halfword: the allocation scan's winner, consumed by `_SsVoKeyOnDirect` (`FUN_80065978`). |
| `_DAT_801CDB48 / _DAT_801CDB4A` | **Key-ON mask accumulator** (lo/hi 16 of the 24-voice key-on word). OR'd by the voice-alloc path, flushed to the SPU by `FUN_8006C048`, cleared at flush. Port twin: `Spu::key_on_mask`. |
| `_DAT_801CDB4C / _DAT_801CDB4E` | **Key-OFF mask accumulator** (lo/hi 16), set by the release sweep. Port twin: `Spu::key_off_mask`. |
| `_DAT_801CE248 / _DAT_801CE24A` | Currently-sounding voice mask (lo/hi 16). |
| `_DAT_801CE2E8` | Pitch transpose base. |
| `_DAT_801CE334` | Program region table (stride `0x10`). |
| `_DAT_801CE344` | Sequence-active voice scan target. |
| `_DAT_8007A940` | MIDI-key pitch table (used by `FUN_80066E50`; [the key-on pitch law](sequencer-voices.md#the-key-on-pitch-law---note-against-the-tones-center)). |
| `s_Can_t_Open_Sequence_data_any_mor_80015D34` | Error string emitted by `FUN_80062340` when the slot bitmap is full. |
| `s_This_is_not_SEQ_Data_*` / `s_This_is_an_old_SEQ_Data_Format_*` | Header-validation strings emitted by `FUN_80062410`. |

<a id="public-seq-api"></a>

## Public API

| Function | Role |
|---|---|
| `FUN_80062340(seq_data, slot_hint)` | `SsSeqOpen` - walks the slot bitmap, marks the first free slot, calls `FUN_80062410`. Returns slot ID or `-1`. |
| `FUN_80061D18(slot)` | `SsSeqClose` - calls `FUN_80067E9C(slot,0,0,1)` + `FUN_800684CC`, clears bitmap bit, memsets all 16 channel records (size `0xB0`) to defaults (vol=`0x7F`, pan=`0x7F`). |
| `FUN_80061E94(seq_id)` | `SsSeqClose` short-arg shim - sign-extends, tail-calls `FUN_80061D18`. |
| `FUN_8006275C(slot,0)` | Pause - clears flags `0x1` / `0x8` in `+0x98`, raises `0x2` (the next calc keys the notes off); the read cursor is untouched. |
| `FUN_8006282C(slot)` | The pause's 1-arg shim - tail-calls `FUN_8006275C(slot,0)`. BGM sub-op `3`'s primitive under `FUN_80026740`. |
| `FUN_80062880(slot, mode, arg)` | Play shim - tail-calls `FUN_800628F0(slot,0,mode,arg)`. |
| `FUN_800628F0(slot,_,mode,_)` | Play core - resets the read cursor (`+0x0` / `+0x8` / `+0xC`) to the sequence start `+0x4` for **every** mode, then `mode==1` sets flag `0x1` and calls `FUN_80067E9C`, `mode==0` sets flag `0x2`. BGM sub-op `4` reaches it in mode `1` - a replay from the top. |
| `FUN_800641EC(slot, channel)` | Stop - clears flags `0x1/0x2/0x8/0x400`, sets `0x4`, kills the channel's notes (`FUN_800684CC`), full slot reset to start. BGM sub-op `2`'s primitive, under `FUN_800266E0` -> `FUN_80064370`. |

<a id="seq-internals"></a>

## Internal functions

| Function | Role |
|---|---|
| `FUN_80062410(seq_data)` | `_SsSeqInit` - validates `'S'`/`'p'` magic + version byte `0x01`, reads PPQN base (`0x393_8700` = 60 000 000), BPM, ticks-per-quarter from the SEQ header. |
| `FUN_80061C68(slot)` | `_SsSeqGetVar` - MIDI-style 7-bit-with-continuation varint decode for delta-time bytes; accumulates into `+0x88` running tick. |
| `FUN_80061EDC(slot, channel, vol, ...)` | `SsSeqSetVol` - calls `FUN_800683D8` to fetch `(vol_l, vol_r)`, clamps target ≥ requested, calls `FUN_8006206C` (slewer), sets bit `0x20`, clears bit `0x10` in `+0x98`. |
| `FUN_8006206C(...)` | `_SsSetSlideVolume` - ramp from→to over N ticks. Touches `+0x48/0x4A/0x9C/0xA0/0x4C`, signed-divide per-tick delta. Gated by flags `4 & 0x100` in `+0x98`. |
| `FUN_8006171C(vab, prog, ev)` | Per-program SEQ controller/meta dispatch - post-increments the program's stream cursor (`_DAT_801CD2C0[vab] + prog*0xB0`, deref `+0`), switches on the event byte `ev`, routes through the installed handler vector `_DAT_801CD238..248`, and falls to the varint decoder `FUN_80061C68` for value events, storing the result at `+0x90`. |

<a id="the-calcs-lock"></a>

### Calc lock

A calc that starts while a sound effect is being keyed is skipped, and that vsync's flush and
score events are not made up later. `FUN_80062F98` first tests the word `0x801CD2B4` and returns
at its first branch (`0x80062FCC`) when it is set. The one-shot cue key-on `FUN_80065034` holds
the word while it allocates and stages (`0x800650A4` to `0x80065288` / `0x80065388`), so a vblank
that lands inside the ring drainer's key-on costs the score a vsync
([settled](../../reference/re-settled-threads/audio.md#does-the-scores-calc-run-once-a-vsync-across-a-summon)).

Which drains do so depends on the frame's CPU time to a few hblanks. Mednafen loses two calcs over
a Theeder cast, PCSX-Redux none from the same pre-cast state. The port's calc never skips, which
matches PCSX-Redux, the scale the frame-cost model uses.

<a id="per-frame-tick-call-graph"></a>

### Call graph of a calc

`FUN_80062F98` (per-slot fan-out) → `FUN_8006320C` / `FUN_8006352C` ([the volume-slide ticks](#the-volume-slide-pair)) → `FUN_80067E9C` ([the sequence-volume set](port-sequencer.md#a-sequence-volume-change-re-volumes-the-held-notes)) → `FUN_80066308` (note-trigger dispatch; `×0x81` velocity scale, per-slot status `_DAT_801CE34x`) → `FUN_80066B00` (voice-allocation scan) → `FUN_80065978` (`_SsVoKeyOnDirect`), with `FUN_80065BAC` / `FUN_800675C8` ([the voice flush and release sweep](sequencer-voices.md#voice-allocator--key-onoff-flush-the-middle-tier)) carrying the result to the SPU. The SEQ-stream cursor advances through `FUN_80063CEC` (calls the varint decoder `FUN_80061C68`, steps `_DAT_801CD220..230`).
The per-`+0x98`-flag-bit map of everything `FUN_80062F98` fans out to is tabulated in [`reference/functions/audio.md`](../../reference/functions/audio.md); this page carries the handlers that need more than a table row.

<a id="the-volume-slide-pair"></a>

### Volume slides

`FUN_8006320C` and `FUN_8006352C` are the **ascending** and **descending** halves of one volume
slide. They are not note or expression handlers, and neither computes a pitch. Both read exactly
the fields their installer `FUN_8006206C` writes (`+0x48` / `+0x4A` / `+0x4C` / `+0x9C` / `+0xA0`)
and fetch `(vol_l, vol_r)` through `SsSeqSetVol`'s helper `FUN_800683D8`:

- `FUN_8006320C` adds the step and raises both sides (`addu` at `0x8006331C`, `addiu …,1` at
  `0x8006332C` / `0x80063340`);
- `FUN_8006352C` subtracts it and lowers both (`subu` at `0x8006363C`, `addiu …,-1` at
  `0x8006368C` / `0x80063698`).

<a id="the-slide-pair-is-not-a-pitch-kernel"></a>

The one `div` in each is the step-rate modulo of [the positive-step
mode](#the-sign-of-a-step-field-selects-the-rate-mode-not-the-direction): `FUN_8006320C` at
`0x8006329C..0x800632C4` and `FUN_8006352C` at `0x800635BC..0x800635E4` divide the
just-decremented remaining-tick counter `+0xA0` by the step `+0x4C` and read the **remainder**
with `mfhi`. The fixed-point note→pitch math is confined to `FUN_80066E50` (`_SsPitchFromKey`) and
`FUN_8006C6E4` (`_SsKey2Pitch`).

<a id="the-calc-tiers-two-shared-conventions"></a>

## Conventions of the calc

Everything `SsSeqCalc` fans out to is ported as reference kernels for [`Sequencer`](port-sequencer.md): the envelope kernels in `legaia_engine_audio::seq_calc`, the stream readers (start / stop arms, delta-time pump, event decoder) in `seq_events`. `note-trace --seq-calc` runs them over a real `music_01` SEQ body.

<a id="the-flag-word-is-re-read-from-memory-before-every-test"></a>

### Flag word

`FUN_80062F98` reloads the flag word `+0x98` from memory ahead of each `andi`, so a handler that
clears its own bit affects the next test in the same calc. Two results of this order matter to a
port:

- The bit-`0x4` arm runs `SsSeqRewind` and then **zeroes the whole word**, so the `0x200`
  "finished" flag that `FUN_80063AA8` sets (with `0x4`) on a track's last repeat never survives
  into the next frame.
- `0x40` and `0x80` both dispatch to the tempo slide, so a tempo tick that does *not* settle is
  called **twice** in one frame. One that settles clears both bits and is called once.

<a id="nothing-in-retail-arms-the-tempo-slide"></a>

### Tempo slide

libsnd has a tempo slide, and nothing in the shipped game starts it. In `SCUS_942.54` the bits
`0x40` / `0x80` are only ever cleared (`0x80064A18`, `0x80064BA8`, `0x80064BC4`, the slide's own
settle). The slide's step `+0x4E`, target `+0xAC` and count `+0xA8` are only zeroed by the two
open inits (`0x80061E1C..0x80061E4C`, `0x800645F0..0x80064620`) and decremented by the tick
(`0x800649FC`). libsnd's accelerando / ritardando setters are not linked; the disc's ritardandos
are tempo metas ([`seq.md`](../../formats/seq.md)). The ported tick `seq_calc::tempo_slide_tick`
runs only under `note-trace` and the tests.

<a id="the-sign-of-a-step-field-selects-the-rate-mode-not-the-direction"></a>

### Step fields

The sign of a slide's step selects its rate mode and not its direction. Both the volume slide
(`+0x4C`) and the tempo slide (`+0x4E`) read a signed step and branch on `blez`:

| Step | Movement |
|---|---|
| positive | one unit every `step` ticks (only when `remaining % step == 0`) |
| zero or negative | `\|step\|` units every tick, clamped at the target, so `0` moves nothing |

The direction comes from the function (`FUN_8006320C` up toward `(0x7F, 0x7F)`, `FUN_8006352C`
down toward `(0, 0)`) or, for tempo, from the target `+0xAC`.

<a id="where-wall-clock-tempo-becomes-an-integer-tick-step"></a>

## Tempo

A track plays at a whole number of tenths of a tick per vsync, so its speed differs slightly from
the written tempo. A tempo set stores an integer BPM at `+0x94` and installs the per-vsync budget
`+0x54` that the delta-time pump spends, in tenths of a tick:

```text
+0x54 = (+0x50 * +0x94 * 10) / (*0x801CD2BC * 60)
```

`+0x50` is the resolution (ticks per quarter); the divisor `0x801CD2BC` reads `60` in every catalogued save state (`seq_calc::RETAIL_TICK_DIVISOR`), libsnd's per-vsync tick mode. `FUN_80061C68` multiplies every decoded delta by `10` before returning and accumulating it into `+0x88`, so the pump's `+0x90 >= +0x54` comparison is tenths against tenths. The pump spends the budget once per `SsSeqCalc` and carries the overshoot, so only the budget's rounding is lost.

- **The SEQ open `FUN_80062410` and the tempo meta `FUN_80061954`** share one tail
  (`0x8006265C..0x80062738`, `0x800619D4..0x80061AF4`) that rounds the budget to nearest
  (remainder against `(divisor * 15) << 1`; a half rounds down). They differ in the BPM: the meta
  truncates `60000000 / us_per_qn` (`div` / `mflo` at `0x800619D4`), and the open rounds the
  **header** tempo to nearest (`0x800625CC..0x800625E4`). Battle theme `2026` (PROT `1014`, 421052
  us/qn, 142.5 BPM), whose header tempo is its only one, opens at `143` and a budget of `191`, not
  `142` and `189`.
- **The tempo slide `FUN_800649B0`** floors instead (`if ((s16) +0x54 <= 0) +0x54 = 1`), so a very slow tempo cannot stall the pump. The multiply is signed on `+0x50` but the divide is `divu`, so a negative tempo yields a huge quotient that the `i16` truncation and the floor catch. A positive `+0x4E` off its boundary returns before the tail.

A track therefore runs at `budget * 6` ticks a second. Over the disc's `music_01` scores that
differs from the written tempo by `0.44 %` on average (weighted by occurrence). `120` BPM and
every tempo whose budget divides evenly are exact, `80` BPM plays at `80.25`, and `24.83` BPM, the
slowest ending, truncates to `24` and plays `3.4 %` slow.

An event fires at the first `SsSeqCalc` after it falls due and keys at that call's flush, so every
onset falls on a vsync. Port: [the tempo a track plays
at](port-sequencer.md#the-tempo-a-track-actually-plays-at).

<a id="the-decoder-does-not-consume-a-whole-event"></a>

## Event decoding

The event decoder reads only part of each event, and an installed handler reads the rest.
`FUN_80063CEC` reads a status byte, latches running status at `+0x16` and the channel nibble at
`+0x17`. It then reads two operands plus the delta-time for `0x9n`, one operand for `0xBn` /
`0xCn`, skips one unread for `0xEn`, and reads the kind byte for a meta. It tail-calls the handler
through the 17-entry vector `FUN_80026234` writes at `0x801CD220`:

| class | vector slot | handler | further operands | reads the delta |
|---|---|---|---|---|
| `0x9n` note | `+0x00` | `FUN_80061B24` | 0 | no - the decoder did |
| `0xCn` program | `+0x04` | `FUN_80061BF8` | 0 | yes |
| `0xEn` bend | `+0x08` | `FUN_8006166C` | 1 | yes |
| `0xFF` meta | `+0x0C` | `FUN_80061954` | 3 | yes |
| `0xBn` control | `+0x10` | `FUN_8006171C` | 1 | yes |

The stream is the conventional `[status][operands][delta]`, and a walker has to implement both
halves. The decoder alone would decode each trailing delta as a status, pairing every program
change with a phantom running-status one of operand `0`. The SEQ open `FUN_80062410` reads the
body's **leading** delta before the first frame, so a host that seeds a channel by hand has to do
the same. `FUN_80061954` reads its three bytes big-endian and computes `60000000 / v` into
`+0x94`, which confirms that the tempo meta has no length byte ([`seq.md`](../../formats/seq.md)).

<a id="track-end-is-a-loop-repeat-chain-not-a-vab-release"></a>

### End of a track

On the last repeat of a track `FUN_80063AA8` can **chain to another `(slot, channel)`**, named by
its own `+0x22` / `+0x23` bytes. `beq +0x22, 0xFF` at `0x80063C84` skips the chain; otherwise
`FUN_80064090(+0x22, +0x23)` starts the successor and `+0x14` is zeroed. Both arms then kill the
finished track's notes through `FUN_800684CC`. Nothing in the body releases a VAB.

<a id="voice--mixer-audible-output-critical-path"></a>

## Volume and key-on functions

| Function | Role |
|---|---|
| `FUN_80067550(voice, key, vel, ...)` | `_SsVoNoteOn` - the key-on volume chain: `vel × bank_mvol(hdr+0x18) × 0x3FFF / 0x3F01`, then `× prog_mvol(801CE352) × tone_vol(801CE355) / 0x3F01`; seq path folds channel vol L/R (`+0x58/+0x5A`, `/0x7F` per side), then three one-sided pan attenuations (tone pan, prog `mpan`, staged channel pan), a mono fold on `_DAT_801CE330`, and - seq path only, not SFX slot `0x21` - a closing square taper `v²/0x3FFF` per side. Writes `&DAT_801CE080[voice]`, flags `0x7`, active-voice masks `_DAT_801CDB48/4A/4C/4E` + `_DAT_801CE248/24A`. Engine port: `VabBank::fire` (head + pans) and `Sequencer::note_volume` + `sequencer::channel_tail` (channel fold + taper). |
| `FUN_80067E9C(owner, vol_l, vol_r, ...)` | **Sequence-volume set** (the `SsSeqSetVol` core): stores `+0x58` / `+0x5A` (clamped `0x7F`), then recomputes every voice record (`DAT_801CE344` of them) whose owner key `+0x10` matches, after `FUN_80068B98`, through the `FUN_80067550` chain; stages at `0x801CE080/82 + voice*16`, flags `0x3`. Reached from `FUN_80064890` on a playing slot, each slide step and the play core ([held notes](port-sequencer.md#a-sequence-volume-change-re-volumes-the-held-notes)). Port: `Sequencer::set_master_vol`. |
| `FUN_80065978(...)` | `_SsVoKeyOnDirect` - consumes the **already-chosen** voice at `_DAT_801CE362` (the `FUN_80066B00` scan's winner): clears that voice's bit from all 16 silent-history ring words at `_DAT_801CE208`, sets its envelope word to `0x7FFF`, looks up region in `_DAT_801CE334` (stride `0x10`), writes pitch + base note to `&DAT_801CE088 + voice*2`, ORs flags `0x8/0x30` into `&DAT_801CE060`. |
| `FUN_80066E50(key, fine)` | `_SsPitchFromKey` - indexes the pitch table `&DAT_8007A940`, octave-shift by `(oct-5)`. Returns 16-bit SPU PITCH register value. |
| `FUN_80065B88` | `SsResetTranspose` - single-store stub: zeros `_DAT_801CE2E8` (a base-note offset shifted in by `FUN_80065978`). |

<a id="vab-attribute-accessors--utility-note-triggers"></a>

## VAB attributes and utility triggers

SsAPI utility accessors (`SsUt*` shape) copy VAB metadata in and out of the open-bank tables, gated on the open-state byte `_DAT_801CE368[vab] == 1` (`-1` when closed): the retail source of the attributes `engine-audio`'s `VabBank` reads.

| Function | Role |
|---|---|
| `FUN_80064CF0(vab, prog, out[8])` | Program-attribute getter - copies the 8-byte ProgAtr record at `_DAT_801CE334 + prog*0x10` (mvol / mpan / prior / mode) into the caller buffer. |
| `FUN_80064DF8(vab, prog, note, out[0x18])` | Tone-region **getter** - selects the tone page via `FUN_80068B98`, then copies the 0x18-byte tone descriptor at `_DAT_801CE340 + (note + tone_page*0x10)*0x20` (ADSR words, pitch, SPU addr, pan) into the buffer. |
| `FUN_800655CC(vab, prog, note, in[0x18])` | Tone-region **setter** - the exact mirror of `FUN_80064DF8`, writing the 0x18-byte block back into the tone table. |
| `FUN_8006861C(packed, seq, prog, vel, dur)` | Utility velocity key-on - runs the full `FUN_80067550` vol/pan chain (bank/prog/tone vol, channel vol `+0x58/+0x5A` each `/0x7F`, three one-sided pan attenuations) after matching the voice-driver record (stride `0x36` at `_DAT_801CDB50`) on `(seq, prog, note)`. |
| `FUN_80067A1C(voice, seq, note, prog, wheel)` | **Pitch-bend apply** - offsets the key by the sounding tone's own bend range (`tone+0xD` = pbmax for `wheel > 0x40`, `tone+0xC` = pbmin for `wheel < 0x40`), calls `FUN_80066E50` (`_SsPitchFromKey`), writes the SPU PITCH to `&DAT_801CE084[voice]` and ORs flag `0x4` into `&DAT_801CE060`. |
| `FUN_80066F4C(voice)` | **Per-voice vol/pan/reverb recompute** - re-derives one sounding voice's L/R from the current channel vol (`prog_attr +0x58/+0x5A`), prog/tone vol, three pan attenuations and the `_DAT_801CE330` mono fold, commits reverb depth via `FUN_8006AA90(_DAT_801CE34A - _DAT_801CE358)`, and stages the result into `&DAT_801CE080/082[voice]` with flags `0x3`. |

`FUN_80067A1C` scales the wheel by the *sounding tone's* own `pbmin`/`pbmax` bytes, so a `(0,0)`-range tone does not bend above centre; the port is `VabBank::bent_pitch` ([pitch bend](port-sequencer.md#pitch-bend-0xen)). `FUN_80066F4C` runs the `FUN_80067550` vol/pan chain standalone rather than at note-on. Provenance: `see ghidra/scripts/funcs/80064cf0.txt`, `80064df8.txt`, `800655cc.txt`, `8006861c.txt`, `80067a1c.txt`, `80066f4c.txt`.
