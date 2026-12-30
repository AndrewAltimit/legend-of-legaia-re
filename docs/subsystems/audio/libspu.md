# libspu: SPU control, transfers and reverb

Part of [audio](../audio.md): the driver layer under the sequencer, its transfer engine, the
reverb retail uses, the CD input and the voice resampler.

libspu is Sony's driver for the SPU, statically linked below the SsAPI sequencer. The function
names below are the public PsyQ names.

## SPU globals

| Global | Role |
|---|---|
| `_DAT_8007AF40` | SPU register base pointer (SPU MMIO at `0x1F801C00..0x1F801E00`). |
| `_DAT_8007AF40 + 0x180/0x182` | `MAIN_VOL_L/R`. |
| `_DAT_8007AF40 + 0x1AA` | `SPUCNT` (control register). |
| `_DAT_8007AF40 + 0x184/0x186` | Reverb output volume `vLOUT/vROUT` ; retail writes it once, through `SsUtSetReverbDepth` (`FUN_80065440`). |
| `_DAT_8007AF40 + 0x1B0/0x1B2` | CD input volume L/R (`SpuCommonAttr.cd.volume`, [the CD input](#the-cd-input-enable-volume-and-reverb-send)). |
| `_DAT_8007AF40 + 0x1C0..0x1FE` | Reverb config block (APF1, COMB1-4, IIR_ALPHA, …). |
| `_DAT_8007AF68` | SPU address-shift (typically `3` - the SPU 8-byte-word scale). |
| `_DAT_8007AF6C` | SPU address-alignment granule. |
| `_DAT_8007AFA4` | Block table base. Each entry: bit `0x80000000` = free, `0x40000000` = end-of-table. |
| `_DAT_8007AFF8` | Master attribute struct - 10 modes × `0x44` bytes = `0x2A8` bytes total. |
| `_DAT_8007AAC4 / _DAT_8007AAC8` | Pending-stream length / current slot (streaming SEP feeder). |
| `_DAT_801CDB60` | Per-slot SsApi record. Stride `0x36`. Indexed by VAB ID. |
| `_DAT_801CD2C0[i]` | Per-VAB program-attr table. Stride `0xB0` per program (`prog * 0xB0 + 0x58/0x5A`). |
| `_DAT_801CE344` | Open-seq-slot count. |
| `_DAT_801CE368` | Per-slot status byte (`0` = free, `1` = open, `2` = playing). |
| `_DAT_801CE564 / _DAT_801CE574` | **Not SPU globals** - the libpad driver's socket → port-context resolver and its port-busy check, installed by `PadInitDirect` / `FUN_8006E8D4`. See [the `0x801CE628` cluster](libpad-rumble.md#not-ssapi-the-0x801ce628-cluster-is-libpad). |

<a id="libspu-primitives"></a>

## Driver functions

| Function | PsyQ name | Notes |
|---|---|---|
| `FUN_80069E98` | `_SpuSetReg16` | Direct SPU register writer. |
| `FUN_80069EE0` | `_SpuAddrAlign` | Aligns + shifts an SPU address; conditionally writes to a register slot. |
| `FUN_8006A728` | `SpuFree` | Block-table free - flips matching addr's high bit (`|= 0x80000000`), calls `FUN_8006A420` (compactor). |
| `FUN_8006AC30` | `SpuMallocCheck` | Returns `1` if address is inside a live block. |
| `FUN_8006A7A4` | `SpuSetNoiseVoice` | Passes register halfwords `0xCA` / `0xCB` (`NON`, `0x1F801D94`) to `FUN_8006A7C8`. |
| `FUN_8006B684` | `SpuSetReverbVoice` | The same call with `0xCC` / `0xCD` (`EON`, `0x1F801D98`). |
| `FUN_8006A7C8` | `_SpuSetAnyVoice` | Shared body over a 24-voice mask. Modes: `0` clear, `1` or, `8` write. |
| `FUN_8006AA90` | `SpuSetNoiseClock` | Clamps `0..0x3F`, writes bits 8..13 of SPUCNT (`0x1AA`), the noise frequency. |
| `FUN_8006ACBC` | `SpuSetReverbModeParam` | Mask bits: `1` mode, `2` / `4` depth left / right (`+0x184` / `+0x186`), `8` delay, `0x10` feedback. The ten mode presets are `0x44` bytes each at `0x8007AFF8`, their work-area sizes at `0x8007AFA8`; mode bit `0x100` clears the work area. 1272 bytes. |
| `FUN_8006B1B4` | `_spu_setReverbAttr` | Commits one preset's registers, `0x1C0..0x1FE`, by a mask of 32. |
| `FUN_8006B6A8` | `SpuClearReverbWorkArea` | Zero-fills a mode's work area through 0x400-byte DMA chunks. |
| `FUN_8006BA50` | `SpuSetTransferStartAddr` | Clamps `<= 0x7EFF0`. |
| `FUN_8006BAB0` | `SpuGetTransferStartAddr` | Read-back of above; saves to `_DAT_8007AF58`. |
| `FUN_8006BB08` | `SpuSetTransferMode` | `_DAT_8007AF5C = (mode == 1)`. |
| `FUN_8006BB3C` | `SpuWrite` | Streaming-write continuation. |
| `FUN_8006BBC8` | `SpuIsTransferCompleted` | Polls the kernel event flag via `FUN_80056658` (`TestEvent` BIOS thunk). |
| `FUN_8006BC70` | `SpuSetTransferCallback` (block flag) | `_DAT_8007AF74 = (param != 1)`. |
| `FUN_8006BC9C` | `SpuIsTransferPaused` | Trivial predicate: `return _DAT_8007AF74 != 1`. |
| `FUN_8006BCB4` | `SpuSetCommonAttr` | Master vol L/R + reverb regs + SPUCNT bits. 7-mode jump table (`0x8000..0xE000` = master-vol attenuation). |
| `FUN_8006C048` | `SpuSetVoiceAttr` (24-voice broadcaster) | Loops `i=0..23` over `1<<i` mask, writes per-voice regs at `+i*0x10` (full SPU voice block: vol-L/R, pitch via `FUN_8006C6E4`, ADSR, env mode). 1548 bytes. |
| `FUN_8006C6E4` | `_SsKey2Pitch` | Two-octave-table pitch math: `((key1*0x80+fine1) - (key2*0x80+fine2)) / 0x600`, exponential build via `0x103B` factor. Returns 14-bit SPU PITCH (clamps `0x3FFF`). |

<a id="spu-init--reset--key-registers"></a>

## Initialisation and key registers

The lowest part of the library is the cold init, the SPU-RAM transfer reset and the raw KON/KOFF
register writer. All five functions are scope rows in `scripts/ci/port-catalog-ignore.toml` and
have no Rust port: `engine-audio`'s from-scratch `Spu` models the KON/KOFF masks and the reset at
the **register-value** level, with no MMIO window to write and no DMA channel to wait for.

| Function | PsyQ shape | Notes |
|---|---|---|
| `FUN_800693D8(mode)` | `SpuInit` / `SsInit` core | `FUN_8006954C` transfer reset, then (mode 0) fills the 0x18 reverb registers with `0xC000`, zeroes the whole SsApi transfer-state block (`_DAT_8007AAxx` / `_DAT_8007AFxx` masks + flags), and `FUN_80069E98(0xD1, reverb_base, 0)`. |
| `FUN_8006954C(mode)` | SPU transfer/DMA reset | ORs `0xB0000` into `SPUCNT`, warm-transfers 0x10 bytes via `FUN_800697E0`, and spins `FUN_8006A078` settle delays while polling for the reset to settle; on timeout logs `"SPU_T/O:%s"` (`wait` / `reset`). |
| `FUN_80062228()` | voice-block hardware clear | Zeroes the 24-voice register block from `0x1F801C00` and the reverb work area at `0x1F801D80`, then `FUN_80065FE8` (all-voice reset). The SPU half of a full audio-subsystem reset. |
| `FUN_800699AC()` | SPU DMA settle+kick | `FUN_8006A078` settle then `FUN_8005BD30(0xF0000009, 0x20)` - kicks the SPU DMA channel for a zero-fill sweep. |
| `FUN_8006B854(mode, mask24)` | `SpuSetKey` (KON/KOFF) | Writes a 24-bit voice mask to the SPU **KOFF** register (`_DAT_8007AF40 +0x18C/+0x18E`, `mode==0`) or **KON** (`+0x188/+0x18A`, `mode==1`). Under `_DAT_8007AF38 & 1` it would stage the mask into shadow accumulators (`_DAT_801CE518..51E`, `_DAT_8007AB00/AB04`) for a later flush; that is libspu's event-queueing mode, and Legaia never enters it ([key-on deferral](trace-oracle.md#a-key-on-is-never-deferred)). |

Provenance: `see ghidra/scripts/funcs/800693d8.txt`, `8006954c.txt`, `80062228.txt`, `800699ac.txt`, `8006b854.txt`.

<a id="spu-dma-transfer-engine"></a>

## Transfer engine

The transfer engine moves SEQ and VAG bytes from main RAM into SPU RAM. It is called by the SsApi
layer and uses the register functions above.

| Function | PsyQ name | Notes |
|---|---|---|
| `FUN_80069B18(mode, addr, len)` | `_spu_t` core | 4-mode SPU transfer state machine. `mode=0`: arm READ (xfer-mode bits = `0x30`); `mode=1`: arm WRITE (`0x20`); `mode=2`: stage start address into SPU `+0x1A6`; `mode=3`: COMMIT - wait for SPUCNT bits `0x30` to settle, kick the DMA channel via `_DAT_8007AF44 / +0x48 / +0x4C` (DICR + BCR + CHCR) with packet `(addr, ((len+0x3F)>>6)<<16 \| 0x10, 0x1000201/0x1000200)`, then call `FUN_8006A020` (read) or `FUN_8006A04C` (write) to flip the SPU command-register direction bits. Times out at `0xF00` poll iterations and returns `0xFFFFFFFE`. |
| `FUN_800697E0(buf, len)` | `_SpuTransfer` outer wrapper | Saves SPUCNT `+0x1AE` mask, sets transfer addr `+0x1A6 = _DAT_8007AF58`, calls `FUN_8006A078` (settle), then loops over the transfer block in `0x40`-byte chunks. Alternative path to `FUN_80069B18` for non-DMA copies. |
| `FUN_80069DA8(addr, len)` | `SpuWrite` (top-level) | Picks between the two transfer paths: if `_DAT_8007AF5C == 0` (DMA mode), drives `FUN_80069B18` mode `2 → 1 → 3`; otherwise tail-calls `FUN_800697E0` (CPU copy). |
| `FUN_8006A020` | `_spu_a` (read direction) | Sets SPU command register `*_DAT_8007AF54` bits 24..27 = `0x2` (read) by clearing the field and OR-ing `0x20000000`. |
| `FUN_8006A04C` | `_spu_a` (write direction) | Sets SPU command register bits 24..27 = `0x22` by clearing the field and OR-ing `0x22000000`. The `0x2` upper-nibble flag selects write vs read direction. |
| `FUN_8006A078` | SPU register-settling delay | 60-iteration busy-wait spin (`for (i=0; i<0x3C; i++) {}`) between the command-register write and the transfer kick. |
| `FUN_8006A158` | `SsSpuMalloc` core | 712-byte block allocator. Walks the `_DAT_8007AFA4` block table, returns the start of the first free run of size `>= request`, marks header word `0x40000000` end-of-table where appropriate. Called from `FUN_80068D94` (the VAB-open head). |
| `FUN_8006A420` | `SpuFree` compactor | 776-byte coalescer. Iterates the block table, merges adjacent free entries (high-bit `0x80000000` set), shifts entries down to fill gaps. Called from `FUN_8006A728` (`SpuFree`). |

<a id="reverb-model-engine-audio"></a>

## Reverb

Every scene and battle runs the same reverb, Sony's `Studio C` preset, and each voice is sent to
it or not according to its tone. The SPU implements reverb as a same-side / different-side IIR
reflection pair feeding a 4-tap comb early-echo and two all-pass stages, run at 22050 Hz over a
work buffer at the top of SPU RAM (`mBASE = 0x80000 - work_size`). The 9 standard libspu modes
(`Room` / `StudioA-C` / `Hall` / `Space` / `Echo` / `Delay` / `Pipe`) plus `Off` each select a
32-register set (work-area size + IIR/comb/all-pass coefficients + tap addresses).

### Port of the reverb

`engine-audio` reproduces that network register for register in
[`spu::reverb`](../../../crates/engine-audio/src/spu/reverb.rs). Each `ReverbMode` loads the
standard libspu preset into a recirculating `i16` work buffer sized to that mode's work area. The
presets are public PSX hardware-reference constants, the tables every open SPU emulator ships, and
not Sony game data.

- Address-type registers are in 8-byte units, taps wrap within the work area, and the coefficients
  are signed Q15 (a `0x8000` coefficient inverts phase).
- The output volume scales the up-sampler's output and not the tank's samples, so the
  wet history contains the network's own values, the same as the history of a resumed
  state. The volume is
  not part of the mode preset; the engine installs the measured depth, overridable with
  `Reverb::set_output_volume`.
- `Voice::reverb_send` (the `SpuSetVoiceReverb` analogue) sums the voice's pre-master output into
  the send bus, set at key-on from [the tone's mode
  bit](#per-voice-reverb-send-is-the-tones-mode-bit-2). `Spu::tick` mixes the wet output back into
  the master.
- `Spu::write_reverb_mode_byte(raw)` matches the libspu byte API (1=Room, 2=StudioA, …, 9=Pipe;
  out of range → `Off`), the engine half of `SpuSetReverbModeParam` (`FUN_8006ACBC`, whose
  register commit is `FUN_8006B1B4`).
- The network runs behind the hardware's 39-tap half-band FIR (published hardware-reference
  coefficients) on both sides of 44.1 ↔ 22.05 kHz. The send is low-passed before decimation into
  the tank, and the output is zero-stuffed back up through the same kernel: the centre sample
  passes on one phase, and the 20 even taps interpolate the other at gain 2. Plain decimation
  would fold send content above 11 kHz back into the tank at full level.

<a id="the-networks-arithmetic-decays-to-zero"></a>

### Reverb arithmetic

The network does not use the textbook `(a * b) >> 15` formula, and the difference is audible only
as a tail decays:

- Every product is taken `>> 14` and each sum of two products halved with `>> 1`.
- The reflection's `(in - prev) * vIIR + prev` is two products, `in * vIIR` and
  `prev * (0x8000 - vIIR)`, summed before the shift.
- The four comb taps sum into an unclamped 32-bit accumulator that the first all-pass folds in.
- The two all-pass coefficients enter negated, `-0x8000` saturating to `0x7FFF`.

This is the decomposition mednafen's `RunReverb` runs (and, per its notes, the hardware-validated
MiSTer core), and mednafen's recordings are the measurement.

The two formulas agree on any loud signal. As a tail decays, a floored `(-1 * c) >> 15` is `-1`
for every positive `c`, so the textbook reflection keeps a tank of `-1`s forever and the wet
return stays at a constant `-1`, while retail's decays to zero. The resumed SPU matches a
[recording of a decaying tail](case-notes.md#reverb-tail-in-the-muscle-dome-hub) sample for
sample. Port: `Reverb::step`.

<a id="retail-reverb-routing---studio-c-always-on-capture-confirmed"></a>

### Global reverb setting

A sweep of the save-state corpus (`mednafen-state spu <state>`, reading the SPU register shadow
via [`PsxSpu::reverb_registers`](../../../crates/mednafen/src/spu.rs) / `voice_reverb_mask` /
`reverb_master_enabled` / `reverb_output_volume`) shows one setting everywhere (`capture`):

- **The reverb network is master-enabled in every captured state** (`SPUCNT` bit 7 set): field,
  town, battle, summon, title, minigames. No scene or cue toggles it.
- **The mode is `Studio C` everywhere.** The 32 reverb coefficient/address registers (`0x1F801DC0..0x1F801DFF`) are byte-identical across the corpus and match the `StudioC` libspu preset exactly (`dAPF1=0x00E3`, `dAPF2=0x00A9`, work area `0x6FE0`). [`ReverbMode::identify`](../../../crates/engine-audio/src/spu/reverb.rs) resolves the captured block to `StudioC`.
- **The output depth is `0x3264` on both sides**, in battle and field alike. `vLOUT` / `vROUT`
  (SPU `0x1F801D84` / `0x86`, written by `FUN_80065440`) are *outside* the 32-register preset
  block, so the preset match does not cover them. `mBASE` reads `0xF204`, a work area at `0x79020`
  of size `0x6FE0`. That is Studio C's own size, an independent confirmation of the preset.
  The writer is the sound init `FUN_8002689C`, which calls `FUN_80065440(0x32, 0x32)` once:
  `SsUtSetReverbDepth` scales each side by `0x7FFF / 127` (`0x80065440..0x800654BC`), and
  `0x32` gives `0x3264`. The one other route to it is the sequencer's controller-91 handler
  `FUN_800611E4`, and no score on the disc carries that controller.

`parity/tests/spu_global_registers.rs` compares the same registers in every PCSX-Redux state of the
library with the port's values. All of them have this preset, depth and work area, master volume
`0x3FFF`, no noise voice and no pitch modulation. The exception is `publisher_logos`, whose master
volume and reverb depth both read 0 because it was taken during the sound init. `SPUCNT` is `0xC081`,
or `0xC085` (CD reverb on) in some states of game mode 25, the minigame hub.

The engine installs this setting once at SPU init with
[`Spu::set_retail_reverb`](../../../crates/engine-audio/src/spu.rs), `ReverbMode::StudioC` at the
measured depth `reverb::RETAIL_OUTPUT_VOL`. The `StreamResampler` in
[`engine-audio`](../../../crates/engine-audio/src/lib.rs) calls it for the native and browser
hosts alike.

<a id="per-voice-reverb-send-is-the-tones-mode-bit-2"></a>

### Reverb per voice

A voice is sent to the reverb exactly when the tone it was last keyed from has `mode & 4` set. The
key-on volume chain `FUN_80067550`, used by the sequencer's note-on and the cue key-on
`FUN_80065034` alike, ends by testing the keyed tone's `mode` byte (`lbu v0,-0x1ca4(v0)`;
`andi v0,v0,0x4` at `0x80067944..0x8006794C`). It then either ORs the voice's bit into the staged
reverb-enable mask at `0x801CDB4C/4E` or clears it (`0x80067958..0x800679B4`). The per-frame flush
writes that mask to `EON`.

The states agree. Reading each voice's libsnd note-staging record (`0x801CDB50 + voice*0x36`:
`+0x12` tone page, `+0x16` tone index, `+0x18` VAB slot) against that slot's live `VagAtr`, across
the battle and minigame mednafen states, `EON` matches `mode & 4` on 1484 of 1520 sounding voices;
the misses are records whose bank was swapped after the key-on. Among cue voices alone (record
`+0x10 == 0x21`), 251 of 255 agree, and **153 of those 255 are dry**. The shipped banks divide the
same way: PROT 0869, the class-2 battle bank, carries 61 dry tones to 13 reverb-flagged ones.

`EON` therefore changes from moment to moment (`0x27DDFF` on a melee hit, `0x07FA7F` mid-cast),
because it holds whatever the last key-on on each voice left. Battle hit cues are mostly authored
dry, so routing every voice through Studio C would add a reverb tail to strikes that have none in
retail. Port: `VabBank::fire` sets `Voice::reverb_send` from `vab_bind::tone_reverb` at every
key-on, both arms.

<a id="the-cd-input-enable-volume-and-reverb-send"></a>

## CD input

Every CD-XA line (battle voices, announcer lines, movie audio) reaches the mix through the SPU's
CD input and uses no voice. Three registers control it, and the library states confirm each:

| Register | Retail | Port |
|---|---|---|
| `SPUCNT` bit 0, CD audio enable | set in every state | XA is always mixed |
| `0x1F801DB0/B2`, CD input volume | `0` between lines, `0x75EA` while a one-shot cue plays, `0x7FFE` for a movie | cues at `XA_CUE_GAIN`, movies at `XA_GAIN_UNITY` ([the playback level](voice-shouts.md#the-cd-input-volume)) |
| `SPUCNT` bit 2, CD audio reverb | set in the Baka Fighter duel and the Muscle Dome hub only | `Spu::cd_reverb`, from `World::cd_input_reverb` |

### CD volume

The volume is libsnd's `SsSetSerialVol` (`FUN_800643C4`) under mask `0xC0`: `vol * 0x102`
(`sll 7; addu; sll 1` at `0x80064414..0x8006441C`), `vol` clamped to `127`, so the full level
`0x7FFE` is one LSB under unity. [Playback level](voice-shouts.md#the-cd-input-volume) lists
its writers: the clip starter `FUN_8003D53C`'s mute while it seeks (`FUN_8003EE7C(0)` at
`0x8003D6DC`), the one-shot level `117` (`0x75EA`), and the `0x3FFF` re-apply of `FUN_8002614C` /
`FUN_8002657C`. `FUN_8003D764` sets the one-shot level's argument on a branch that does not
contain the shared `jal 0x8003EE7C` at `0x8003D9F4`.

### CD reverb

Only two minigames send the CD input to the reverb. The bit is `SpuCommonAttr.cd.reverb` under
mask `0x100`. Every disc call of libsnd's `SsSetSerialAttr` (`FUN_80062A0C`) passes the mix
attribute instead; two minigame overlays write mask `0x300` (CD reverb and CD mix) through
`SpuSetCommonAttr` directly:

| Site | Overlay | Routine | `cd.reverb` |
|---|---|---|---|
| `0x801CF364` | PROT 0976 | Baka Fighter init `FUN_801CF00C` | `1` |
| `0x801CF054` | PROT 0977 | Muscle Dome contest init / re-entry `FUN_801CEA6C` | `1` |
| `0x801D153C` | PROT 0977 | opponent installer `FUN_801D1510` | `0` |
| `0x801D0F9C` | PROT 0977 | contest settlement `FUN_801D0F60` | `0` |
| `0x801D1F10` | 0976 and 0977 (file `+0x36F8`) | the shared exit into `FUN_80026018` | `0` |

An announcer line therefore has Studio C reverb for the whole Baka Fighter duel and while the dome
hub is running (the first visit, the ROUND card, the between-legs INTERVAL); a dome leg is fought
dry. The same stack slot carries the live level `_DAT_8007B910` in `cd.volume`, which the mask
leaves alone. Capture: `SPUCNT = 0xC085` in the duel and dome-hub library states, `0xC081` in the
other 96.

Port: `Spu::tick_with_cd_input` adds the XA sample to the reverb send when `Spu::cd_reverb` is
set; the dry path is unchanged after the BGM fade, and with the bit clear the mix is
bit-identical. `BootSession::step_audio_frame` (and the two minigame XA starters) pass
`World::cd_input_reverb` to `AudioDirector::set_cd_reverb`, logged as `AudioCommand::CdReverb`.
The minigames page raises it on its one XA lane, which only the duel and the hub start. Tests:
`parity/tests/cd_input_parity.rs` (all three registers, every library state) and
`engine-session/tests/cd_reverb_minigame_disc.rs` (the door warp reaches the mix core).

<a id="voice-resampler---4-point-gaussian-interpolation-engine-audio"></a>

## Voice resampler

Each SPU voice resamples its ADPCM stream with 4-point Gaussian interpolation, through the
hardware's fixed 512-entry coefficient ROM. Legaia's VAG bodies are 22.05 kHz played through the
44.1 kHz SPU, so *every* voice runs at a non-unity pitch step, and nearest-sample resampling would
alias all of them.

Pitch-counter fraction bits 4..11 form the 8-bit interpolation index. The output mixes the four
most recent decoded samples (`gauss[0xFF-i]`, `gauss[0x1FF-i]`, `gauss[0x100+i]`, `gauss[i]`), the
four products summed before one `>> 15`, as mednafen sums them ([SPU core
comparison](pcm-residuals.md#the-spu-core-is-mednafens-to-the-sample)). The pitch step clamps at
`0x4000` (4.0×, 176.4 kHz), matching hardware.

The table is the published PSX hardware spec (no$psx "4-Point Gaussian Interpolation"), the same
provenance class as the reverb presets. The engine model is
[`spu::gauss`](../../../crates/engine-audio/src/spu/gauss.rs), applied per tick in
[`spu::voice`](../../../crates/engine-audio/src/spu/voice.rs) with a 4-sample history that
survives ADPCM block boundaries.

<a id="ssapi-seq-management-layer-above-libspu"></a>

## Sequence and bank management functions

| Function | Role |
|---|---|
| `FUN_800683D8(vab, prog)` | `SsVabTransfer`-shaped - VAB program-attr lookup at `DAT_801CD2C0[vab&0xFF] + (prog>>8)*0xB0 + 0x58/0x5A`. |
| `FUN_800684CC(owner_key)` | Key-off by owner - iterates the `0x36`-stride voice records at `0x801CDB60`, publishes the index at `0x801CE362` and calls `FUN_80067480(0)` for every voice whose `+0x0` halfword equals the argument. The key is `seq \| track << 8` - what `FUN_800638D8` and `FUN_80061D18` pass, and what the key-on `FUN_80066308` stamps at `+0x0` from its first argument (`0x8006661C`); `0xFF` / `-1` mark a free voice. Not a VAB id, and not `SsVabClose`. |
| `FUN_80068B98(vab_id, program)` | **VAB program-change.** Bounds-checks `vab_id < 0x10` + open-state, `program < _DAT_801CE332` (the bank's program-slot count), then installs the current-bank globals (`_DAT_801CE334` prog base / `_DAT_801CE33C` header / `_DAT_801CE340` tone base) and `DAT_801CE34F` = the `ProgAtr[program]+8` **packed tone-page index** the open wrote (below). Not `SsSeqOpen`. |
| `FUN_80068C5C` / `FUN_80068C70` | `SsSetMono` / `SsSetStereo` - `_DAT_801CE330 = 1 / 0`, the mono-fold flag `FUN_80067550` reads. |
| `FUN_80068C80(vab_id)` | VAB close (per-vab tables) - if the open-state byte at `0x801CE368+vab` is set, `SpuFree`s the bank's allocation from the addr table `0x801CE3C8+vab*4`, clears the state, decrements the open-bank count `_DAT_801CE3C0`. |
| `FUN_80068D34(hdr, vab_id, addr)` | `SsVabOpenHeadSticky`-shape wrapper - tail-calls `FUN_80068D94` with the caller-supplied SPU address (skips the `SsSpuMalloc`). |
| `FUN_80068D94(hdr, vab_id, sticky, addr)` | **`SsVabOpenHead` core.** Validates `pBAV` magic, sets `_DAT_801CE332` to 0x40 (0x80 for version >= 5), checks `ps` (`+0x12`) against it, registers header / ProgAtr / tone-region base pointers in the per-vab tables, and builds the **program-number → packed-tone-page rank map** into the ProgAtr `+8` reserved words ([`vab.md`](../../formats/vab.md#program-slots-vs-packed-tone-pages)). Sums VAG sizes, `SsSpuMalloc`s (`FUN_8006A158`) unless sticky, stashes per-VAG SPU addresses `>>3` in ProgAtr `+0xC/+0xE`. Engine port of the rank map: `VabBank::upload`. (Not an `SsSepOpen` / `VAP` SEP loader - [`re-do-not-re-walk.md`](../../reference/re-do-not-re-walk.md#audio--sound-driver).) |
| `FUN_80069170(slot)` | `SsSeqPlayResolved` - final play-start stage; calls `8006BB08(0)` (xfer-mode), `8006BAB0` (commit), `8006BA50` (data feed). |
| `FUN_80069230(...)` | Streaming SEP feeder - partial-buffer continuation via `_DAT_8007AAC4/AAC8`. |
| `FUN_80069390(...)` | `SsIsEos` - tail-call to `FUN_8006BBC8`. |

The runtime sequencer chain: slot bitmap @ `_DAT_801CD2B8` → ptr table @ `0x801CD2C0` → per-slot record (stride `0x36`) at `0x801CDB60` → VAB program-attr (stride `0xB0`) at `0x801CD2C0[i] + prog*0xB0`.
