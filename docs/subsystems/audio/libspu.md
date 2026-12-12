# libspu: SPU control, DMA, reverb and the resampler

Part of [audio](../audio.md): the SPU globals and primitives, the DMA engine, the reverb model, the Gaussian resampler and the seq-management layer.

Sits underneath the SsAPI sequencer and drives the SPU hardware directly. PsyQ `libspu` is statically linked here - the function names below correspond to the public PsyQ API.

## SPU globals

| Global | Role |
|---|---|
| `_DAT_8007AF40` | SPU register base pointer (SPU MMIO at `0x1F801C00..0x1F801E00`). |
| `_DAT_8007AF40 + 0x180/0x182` | `MAIN_VOL_L/R`. |
| `_DAT_8007AF40 + 0x1AA` | `SPUCNT` (control register). |
| `_DAT_8007AF40 + 0x184/0x186` | Reverb output volume `vLOUT/vROUT` (`SpuSetReverbDepth`). |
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

## libspu primitives

| Function | PsyQ name | Notes |
|---|---|---|
| `FUN_80069E98` | `_SpuSetReg16` | Direct SPU register writer. |
| `FUN_80069EE0` | `_SpuAddrAlign` | Aligns + shifts an SPU address; conditionally writes to a register slot. |
| `FUN_8006A728` | `SpuFree` | Block-table free - flips matching addr's high bit (`|= 0x80000000`), calls `FUN_8006A420` (compactor). |
| `FUN_8006AC30` | `SpuMallocCheck` | Returns `1` if address is inside a live block. |
| `FUN_8006A7A4 / 8006A7C8` | `SpuSetReverbVol` (3-mode wrapper) | Modes: `0` clear, `1` or, `8` write. |
| `FUN_8006AA90` | `SpuSetReverbDepth` | Clamps `0..0x3F`, writes bits 8..13 of SPUCNT (`0x1AA`). |
| `FUN_8006ACBC` | `SpuSetVoiceAttr` | Mask-driven dispatcher (`mask=0..9` selects defaults from `_DAT_8007AFF8 + i*0x44`). 1272 bytes. |
| `FUN_8006B1B4` | `SpuSetReverbModeParam` | 30-attr reverb commit; writes regs `0x1C0..0x1FE`. |
| `FUN_8006B6A8` | `SpuSetReverbWorkAreaStart` | SPU-RAM zero-fill via 0x400-byte DMA chunks. |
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

## SPU init / reset / key registers

The bottom of the libspu stack: cold init, the SPU-RAM transfer reset, and the raw KON/KOFF register writer. All are direct SPU MMIO or global-state resets, and all five leave the port worklist through scope rows in the `libspu` section of `scripts/ci/port-catalog-ignore.toml` rather than through Rust. The mechanism that covers them is `engine-audio`'s from-scratch `Spu`, which models the KON/KOFF masks and the reset at the **register-value** level - it has no MMIO window to poke and no DMA channel to settle, so a port of these would be a write into nothing.

| Function | PsyQ shape | Notes |
|---|---|---|
| `FUN_800693D8(mode)` | `SpuInit` / `SsInit` core | `FUN_8006954C` transfer reset, then (mode 0) fills the 0x18 reverb registers with `0xC000`, zeroes the whole SsApi transfer-state block (`_DAT_8007AAxx` / `_DAT_8007AFxx` masks + flags), and `FUN_80069E98(0xD1, reverb_base, 0)`. |
| `FUN_8006954C(mode)` | SPU transfer/DMA reset | ORs `0xB0000` into `SPUCNT`, warm-transfers 0x10 bytes via `FUN_800697E0`, and spins `FUN_8006A078` settle delays while polling for the reset to settle; on timeout logs `"SPU_T/O:%s"` (`wait` / `reset`). |
| `FUN_80062228()` | voice-block hardware clear | Zeroes the 24-voice register block from `0x1F801C00` and the reverb work area at `0x1F801D80`, then `FUN_80065FE8` (all-voice reset). The SPU half of a full audio-subsystem reset. |
| `FUN_800699AC()` | SPU DMA settle+kick | `FUN_8006A078` settle then `FUN_8005BD30(0xF0000009, 0x20)` - kicks the SPU DMA channel for a zero-fill sweep. |
| `FUN_8006B854(mode, mask24)` | `SpuSetKey` (KON/KOFF) | Writes a 24-bit voice mask to the SPU **KOFF** register (`_DAT_8007AF40 +0x18C/+0x18E`, `mode==0`) or **KON** (`+0x188/+0x18A`, `mode==1`). Under `_DAT_8007AF38 & 1` it would stage the mask into shadow accumulators (`_DAT_801CE518..51E`, `_DAT_8007AB00/AB04`) for a later flush; that is libspu's event-queueing mode, and Legaia never enters it ([below](trace-oracle.md#a-key-on-is-never-deferred)). |

Provenance: `see ghidra/scripts/funcs/800693d8.txt`, `8006954c.txt`, `80062228.txt`, `800699ac.txt`, `8006b854.txt`.

## SPU DMA transfer engine

Sits between the SsApi seq layer and the libspu register primitives. This is the path SEQ/VAG bytes take when moving from PSX RAM into SPU RAM.

| Function | PsyQ name | Notes |
|---|---|---|
| `FUN_80069B18(mode, addr, len)` | `_spu_t` core | 4-mode SPU transfer state machine. `mode=0`: arm READ (xfer-mode bits = `0x30`); `mode=1`: arm WRITE (`0x20`); `mode=2`: stage start address into SPU `+0x1A6`; `mode=3`: COMMIT - wait for SPUCNT bits `0x30` to settle, kick the DMA channel via `_DAT_8007AF44 / +0x48 / +0x4C` (DICR + BCR + CHCR) with packet `(addr, ((len+0x3F)>>6)<<16 \| 0x10, 0x1000201/0x1000200)`, then call `FUN_8006A020` (read) or `FUN_8006A04C` (write) to flip the SPU command-register direction bits. Times out at `0xF00` poll iterations and returns `0xFFFFFFFE`. |
| `FUN_800697E0(buf, len)` | `_SpuTransfer` outer wrapper | Saves SPUCNT `+0x1AE` mask, sets transfer addr `+0x1A6 = _DAT_8007AF58`, calls `FUN_8006A078` (settle), then loops over the transfer block in `0x40`-byte chunks. Alternative path to `FUN_80069B18` for non-DMA copies. |
| `FUN_80069DA8(addr, len)` | `SpuWrite` (top-level) | Picks between the two transfer paths: if `_DAT_8007AF5C == 0` (DMA mode), drives `FUN_80069B18` mode `2 → 1 → 3`; otherwise tail-calls `FUN_800697E0` (CPU copy). |
| `FUN_8006A020` | `_spu_a` (read direction) | Sets SPU command register `*_DAT_8007AF54` bits 24..27 = `0x2` (read) by clearing the field and OR-ing `0x20000000`. |
| `FUN_8006A04C` | `_spu_a` (write direction) | Sets SPU command register bits 24..27 = `0x22` by clearing the field and OR-ing `0x22000000`. The `0x2` upper-nibble flag selects write vs read direction. |
| `FUN_8006A078` | SPU register-settling delay | 60-iteration busy-wait spin (`for (i=0; i<0x3C; i++) {}`). Inserted between command-register write and transfer kick to give SPU MMIO time to latch. |
| `FUN_8006A158` | `SsSpuMalloc` core | 712-byte block allocator. Walks the `_DAT_8007AFA4` block table, returns the start of the first free run of size `>= request`, marks header word `0x40000000` end-of-table where appropriate. Called from `FUN_80068D94` (the VAB-open head). |
| `FUN_8006A420` | `SpuFree` compactor | 776-byte coalescer. Iterates the block table, merges adjacent free entries (high-bit `0x80000000` set), shifts entries down to fill gaps. Called from `FUN_8006A728` (`SpuFree`). |

## Reverb model (engine-audio)

The retail SPU implements reverb as a same-side / different-side IIR reflection pair feeding a 4-tap comb early-echo and two all-pass stages, run at 22050 Hz over a work buffer at the top of SPU RAM (`mBASE = 0x80000 - work_size`). The 9 standard libspu modes (`Room` / `StudioA-C` / `Hall` / `Space` / `Echo` / `Delay` / `Pipe`) plus `Off` each select a 32-register set (work-area size + IIR/comb/all-pass coefficients + tap addresses).

The `engine-audio` from-scratch port reproduces that network register-for-register in [`spu::reverb`](../../../crates/engine-audio/src/spu/reverb.rs): each [`ReverbMode`](../../../crates/engine-audio/src/spu/reverb.rs) loads the standard libspu preset (public PSX hardware-reference constants - the same tables every open SPU emulator ships, not Sony game data) into a recirculating `i16` work buffer sized to that mode's work area. Address-type registers are in 8-byte units, taps wrap within the work area, and the coefficients are signed Q15 (a `0x8000` coefficient inverts phase). The output volume scales the up-sampler's output, not the tank's samples, so the wet history holds the network's own values, which is what a resumed state's history carries.

Per-voice routing follows the keyed tone: `Voice::reverb_send` (libspu `SpuSetVoiceReverb` analogue) sums the voice's pre-master output into the reverb send bus, and `VabBank`'s key-on sets it from the tone's `mode & 4` ([below](#per-voice-reverb-send-is-the-tones-mode-bit-2)); the wet output is mixed back into the master in `Spu::tick`.

### The network's arithmetic decays to zero

The network is not the textbook `(a * b) >> 15` formula. Every product is taken `>> 14` and each sum of two products halved with `>> 1`; the reflection's `(in - prev) * vIIR + prev` is two products, `in * vIIR` and `prev * (0x8000 - vIIR)`, summed before the shift; the four comb taps sum into an unclamped 32-bit accumulator that the first all-pass folds in; the two all-pass coefficients enter negated, `-0x8000` saturating to `0x7FFF`. That is the decomposition mednafen's `RunReverb` runs (and, per its notes, the hardware-validated MiSTer core), and mednafen's recordings are the measurement here.

The two agree on any loud signal and part where a tail decays. A floored `(-1 * c) >> 15` is `-1` for every positive `c`, so the textbook reflection holds a tank of `-1`s forever and the wet return sits on a constant `-1`. `minigame_muscle_dome` stands with every voice silent and a tank of residues (`3010` halfwords at `-1`, `1074` at `+1`, none past `7`): mednafen's recording of it reads exactly `0` from `0.5` s on, where the textbook network held `-1` indefinitely. With the decomposition the resumed SPU matches the recording sample for sample through the decay and the silence after it, up to the hub's first key-on. Port: `Reverb::step`.

### Retail reverb routing - Studio C, always on (capture-confirmed)

A pure-Rust sweep of the save-state corpus (`mednafen-state spu <state>`, reading the SPU register shadow via [`PsxSpu::reverb_registers`](../../../crates/mednafen/src/spu.rs) / `voice_reverb_mask` / `reverb_master_enabled` / `reverb_output_volume`) pins the global half of what retail runs:

- **The reverb network is master-enabled in every captured state** (`SPUCNT` bit 7 set) - field, town, battle, summon, title, minigames. There is no scene or cue that toggles it on.
- **The mode is `Studio C` everywhere.** The 32 reverb coefficient/address registers (`0x1F801DC0..0x1F801DFF`) are byte-identical across the corpus and match the `StudioC` libspu preset exactly (`dAPF1=0x00E3`, `dAPF2=0x00A9`, work area `0x6FE0`). [`ReverbMode::identify`](../../../crates/engine-audio/src/spu/reverb.rs) resolves the captured block to `StudioC`.
- **The output depth is `0x3264` on both sides**, in battle and field states alike. `vLOUT` / `vROUT` (SPU `0x1F801D84` / `0x86`) are what libspu's `SpuSetReverbDepth` writes, and they sit *outside* the 32-register preset block, so matching the Studio C coefficients says nothing about them. `mBASE` reads `0xF204`, i.e. a work area at `0x79020` of size `0x6FE0`, which is Studio C's own size - a second, independent confirmation of the preset.

The engine installs that global half once at SPU init with [`Spu::set_retail_reverb`](../../../crates/engine-audio/src/spu.rs) (the `StreamResampler` in [`engine-audio`](../../../crates/engine-audio/src/lib.rs) does this, for the native and browser hosts alike): `ReverbMode::StudioC` at the measured depth `reverb::RETAIL_OUTPUT_VOL`.

### Per-voice reverb send is the tone's mode bit 2

Which voices feed the network is **not** global. The key-on volume chain `FUN_80067550` - run by the sequencer note-on and by the cue key-on `FUN_80065034` alike - ends by testing the keyed tone's `mode` byte (`lbu v0,-0x1ca4(v0)`; `andi v0,v0,0x4` at `0x80067944..0x8006794C`) and then either ORs the voice's bit into the staged reverb-enable mask at `0x801CDB4C/4E` or clears it (`0x80067958..0x800679B4`). That mask is what the per-frame flush writes to `EON`. So a voice is wet exactly when the tone it was last keyed from carries `mode & 4`.

The corpus bears it out. Reading each voice's libsnd note-staging record (`0x801CDB50 + voice*0x36`: `+0x12` tone page, `+0x16` tone index, `+0x18` VAB slot) against that slot's live `VagAtr`, across the battle and minigame mednafen states, `EON` agrees with `mode & 4` on 1484 of 1520 sounding voices; the misses are records whose bank was swapped after the key-on. Restricted to cue voices (record `+0x10 == 0x21`), 251 of 255 agree, and **153 of those 255 are dry**. The shipped banks split the same way - PROT 0869, the class-2 battle bank, carries 61 dry tones to 13 reverb-flagged ones.

So `EON` varies from moment to moment (`0x27DDFF` on a melee hit, `0x07FA7F` mid-cast) - it is whatever the last key-on on each voice left. Battle hit cues are mostly authored dry. Routing every voice through Studio C instead washes each strike in a reverb tail retail never gives it. Port: `VabBank::fire` sets `Voice::reverb_send` from `vab_bind::tone_reverb` at every key-on, both arms.

Boundaries:
- Mode selection via `Spu::write_reverb_mode_byte(raw)` matches the libspu byte API (1=Room, 2=StudioA, …, 9=Pipe). Out-of-range bytes fall back to `Off`. This is the engine half of `SpuSetReverbModeParam` (`FUN_8006B1B4`, the 30-attribute commit).
- The network runs behind the hardware's 39-tap half-band FIR on both sides (44.1 kHz ↔ 22.05 kHz): the send is low-passed before it is decimated into the tank, and the tank's output is zero-stuffed back up through the same kernel - the centre sample passes through on one phase, the 20 even taps interpolate the other at gain 2. The coefficients are the published hardware-reference table. Plain decimation would fold send content above 11 kHz back into the tank at full level; the FIR takes it out.
- Output volume (`vLOUT`/`vROUT`) isn't part of the mode preset on hardware (libspu sets it separately via `SpuSetReverbDepth`); the engine installs the measured depth, overridable with `Reverb::set_output_volume`.

### The CD input: enable, volume and reverb send

Every CD-XA line - battle voices, announcer lines, movie audio - reaches the
mix through the SPU's CD input, not through a voice. Three registers carry it,
and the library states pin each:

| Register | Retail | Port |
|---|---|---|
| `SPUCNT` bit 0, CD audio enable | set in every state | XA is always mixed |
| `0x1F801DB0/B2`, CD input volume | `0` between lines, `0x75EA` while a one-shot cue plays, `0x7FFE` for a movie | cues at `XA_CUE_GAIN`, movies at `XA_GAIN_UNITY` ([the CD input volume](voice-shouts.md#the-cd-input-volume)) |
| `SPUCNT` bit 2, CD audio reverb | set in the Baka Fighter duel and the Muscle Dome hub only | `Spu::cd_reverb`, from `World::cd_input_reverb` |

The volume is libsnd's `SsSetSerialVol` (`FUN_800643C4`): `vol * 0x102`,
`vol` clamped to `127` (`sll 7; addu; sll 1` at `0x80064414..0x8006441C`)
under mask `0xC0`. The clip starter `FUN_8003D53C` mutes it through
`FUN_8003EE7C(0)` at `0x8003D6DC` while it seeks; the audio-context re-apply
`FUN_8002614C` and `FUN_8002657C` raise it to `127` (`li a1,0x3fff`, clamped).
`127 * 0x102 = 0x7FFE` is one LSB under unity. `0x75EA = 117 * 0x102` is
the one-shot cue level, written by the clip player's CD-ready state machine
`FUN_8003D764`: state `6` loads `addiu a0,zero,0x75` at `0x8003D92C` once the
drive status shows a read (bit `0x20`) and jumps to the state machine's one
shared `jal 0x8003EE7C` at `0x8003D9F4`. The argument is set on a branch the
call does not sit on, which is why a scan for `117` loaded just before a
`jal` misses it ([the CD input volume](voice-shouts.md#the-cd-input-volume)).

The reverb bit is `SpuCommonAttr.cd.reverb` under mask `0x100`. libsnd's
wrapper `SsSetSerialAttr` (`FUN_80062A0C`) could write it, but every call site
on the disc passes the mix attribute. Two minigame overlays write mask `0x300` -
CD reverb and CD mix - through `SpuSetCommonAttr` directly:

| Site | Overlay | Routine | `cd.reverb` |
|---|---|---|---|
| `0x801CF364` | PROT 0976 | Baka Fighter init `FUN_801CF00C` | `1` |
| `0x801CF054` | PROT 0977 | Muscle Dome contest init / re-entry `FUN_801CEA6C` | `1` |
| `0x801D153C` | PROT 0977 | opponent installer `FUN_801D1510` | `0` |
| `0x801D0F9C` | PROT 0977 | contest settlement `FUN_801D0F60` | `0` |
| `0x801D1F10` | 0976 and 0977 (file `+0x36F8`) | the shared exit into `FUN_80026018` | `0` |

So an announcer line rings through Studio C for the whole duel and while the
dome hub owns the frame (the first visit, the ROUND card, the between-legs
INTERVAL), and a dome leg is fought dry. The same stack slot carries the live
audio level `_DAT_8007B910` in `cd.volume`, but the mask leaves the volume
alone. Capture: `SPUCNT = 0xC085` in the duel and dome-hub library states,
`0xC081` in the other 96.

Port: `Spu::tick_with_cd_input` adds the XA sample to the reverb send when
`Spu::cd_reverb` is set; the XA's dry path stays where it was, after the BGM
fade. `BootSession::step_audio_frame` (and the two minigame XA starters) hand
`World::cd_input_reverb` to `AudioDirector::set_cd_reverb`, which logs the edge
as `AudioCommand::CdReverb`; the minigames page raises it on the one XA lane it
has, which only the duel and the hub start. With the bit clear the mix is
bit-identical. Oracle: `parity/tests/cd_input_parity.rs` (all three registers,
every library state); `engine-session/tests/cd_reverb_minigame_disc.rs` (the
door warp reaches the mix core).

## Voice resampler - 4-point Gaussian interpolation (engine-audio)

Each SPU voice resamples its ADPCM stream through the hardware's fixed
512-entry Gaussian coefficient ROM: pitch-counter fraction bits 4..11 form the
8-bit interpolation index, and the output mixes the four most recent decoded
samples (`gauss[0xFF-i]`, `gauss[0x1FF-i]`, `gauss[0x100+i]`, `gauss[i]`, the four
products summed before one `>> 15`, as mednafen sums them: [the SPU core is mednafen's to the
sample](pcm-residuals.md#the-spu-core-is-mednafens-to-the-sample)). The table is the published PSX hardware spec (no$psx
"4-Point Gaussian Interpolation") - the same provenance class as the libspu
reverb presets. This matters audibly: Legaia's VAG bodies are 22.05 kHz played
through the 44.1 kHz SPU, so *every* voice runs at a non-unity pitch step -
nearest-sample resampling aliases everything. The engine model is
[`spu::gauss`](../../../crates/engine-audio/src/spu/gauss.rs), applied per tick in
[`spu::voice`](../../../crates/engine-audio/src/spu/voice.rs) with a 4-sample
history that survives ADPCM block boundaries. The pitch step clamps at
`0x4000` (4.0×, 176.4 kHz), matching hardware.

## SsApi seq-management layer (above libspu)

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
