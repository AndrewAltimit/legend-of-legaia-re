# Audio

Everything that makes sound: music, sound effects, character voice, and the
streamed CD audio under cutscenes. Retail drives all of it through Sony's PsyQ
sound libraries, statically linked into `SCUS_942.54`: **libsnd / SsAPI** (the
sequencer that plays `.SEQ` scores against VAB instrument banks) on top of
**libspu** (the driver for the SPU, the PlayStation's 24-voice sample chip).
This page covers how the game picks and swaps a track, how a note or a cue
becomes a keyed SPU voice, where voice clips come from, and how the Rust port
reproduces and measures each step.

The port plays all of it on both hosts (native window and browser page): scene
and battle music, cutscene track swaps, field and battle sound effects, arts
shouts, cast voices, victory lines and movie audio, through a from-scratch SPU
and sequencer in `crates/engine-audio`. Byte-level formats live on their own
pages - [SEQ](../formats/seq.md), [VAB](../formats/vab.md),
[XA](../formats/xa.md), [SFX descriptors](../formats/sfx-table.md),
[`bse.dat`](../formats/bse-dat.md) - and are linked, not repeated, here.

## The stack at a glance

```mermaid
flowchart TD
    S["Field script op 0x35<br/>BGM id"] --> P["Asset poller<br/>FUN_800243F0"]
    P --> I["Chunk installer FUN_8001E54C<br/>VAB bank + SEQ score"]
    I --> Q["SsAPI sequencer<br/>SsSeqCalc once per vsync"]
    Q --> A["Voice allocation<br/>FUN_80066B00"]
    C["SFX cue ring<br/>drainer FUN_80016B6C"] --> K["Cue key-on<br/>FUN_80065034"]
    A --> V["Key-on volume and pitch<br/>FUN_80067550"]
    K --> V
    V --> F["Per-frame flush<br/>FUN_80065BAC"]
    F --> U["SPU, 24 voices<br/>ADPCM, Gaussian resample, ADSR"]
    U --> R["Reverb network<br/>Studio C"]
    U --> M["Master mix"]
    R --> M
    X["CD-XA clip<br/>FUN_8003D53C"] --> M
    M --> O["Output, 44.1 kHz"]
```

| Layer | Retail | Port |
|---|---|---|
| Track selection | Field-VM op `0x35` writes `_DAT_8007BAC8`; `FUN_800243F0` resolves and swaps | `SceneHost::route_bgm_events` into `AudioDirector` (`crates/engine-session`) |
| Bank + score install | `FUN_8001FC00` stream, `FUN_8001E54C` chunk walk, `SsVabOpenHead` | `chunk_install::owned_bank_offsets`, `VabBank::upload`, `spu_layout` |
| Sequencer | libsnd `SsSeqCalc` tier, `0x80061-0x80067` | `Sequencer`, with `seq_calc` / `seq_events` as instruction-level reference kernels |
| Voice allocation | `FUN_80066B00` + flush `FUN_80065BAC` | `Sequencer::alloc_voice`, `flush_key_ons` |
| SPU | hardware under libspu, `0x80068-0x8006D` | `spu::Spu` (voices, ADSR, ADPCM, Gaussian, reverb) |
| Sound effects | four-slot cue ring, static table + runtime bank | `SfxScheduler`, `SfxBank`, `BgmTail`, `SfxBankResidency` |
| Voice clips | CD-XA one-shots through `FUN_8003D53C` | `XaClipBank`, `ArtsShoutBank`, mixed beside the SPU output |
| Sound state | `_DAT_8007B750` flag word, timed release `FUN_800267FC` | `AudioState` (`engine-core::world`), `sound_state` (`crates/engine-system`) |
| Output | SPU DAC | `AudioOut` (cpal) and [`WebAudioOut`](#the-browsers-output-path), one `StreamResampler` core |
| Parity | - | `legaia_parity::audio_trace_oracle`, `mednafen-state spu`, key-on census |

Three facts that catch people out:

- **Legaia's SEQ is not stock PsyQ SEQ.** The version field is a u32 BE, and
  meta events carry no MIDI `length` byte: `0xFF 0x51` is followed directly by
  three tempo bytes. Reading a phantom length byte drops the first-body tempo
  override and plays ~3x fast against the 240 BPM placeholder header. See
  [`formats/seq.md`](../formats/seq.md).
- **A score sits at a non-zero offset in its entry.** A music entry is a chunk
  stream, `[chunk0 hdr][VAB header][chunk1 hdr][VAG bodies][chunk hdr][SEQ]`.
  Walk the chunk list (`chunk_install::seq_chunk_offset`,
  `SceneAssets::bgm_seq_offset`); do not probe fixed offsets.
- **Every real music track is a global-pool id.** Scenes carry no score of
  their own; the scene's script picks an id `>= 2000` out of the `music_01`
  bank ([below](#which-track-a-scene-plays)).

The per-scene `.dpk` / `sound_data2` pack decodes as a
[VAB + SEQ bundle](../formats/sound-driver.md#the-dpk--sound_data2-payload-is-a-vab--seq-bundle);
the `.MAP` / `.PCH` / `.spk` / `.pac` PsyQ intermediates are not present as
separate retail chunks.

## Contents

- **Loading**: [path strings](#path-string-cluster) · [SCUS consumers](#scus-consumers) · [VAB banks](#vab-sound-banks) · [VAB slots](#vab-slots---one-installer-twelve-records) · [monster bank](#monster-sound-bank---hmpackmonstersnd) · [file-API leaves](#file-api-leaf-cluster)
- **Music**: [BGM dispatch](#bgm-dispatch) · [which track a scene plays](#which-track-a-scene-plays) · [swap handshake](#the-track-swap-handshake-fun_800243f0--op-0x35-sub-op-0xa) · [stop / pause / replay](#the-control-words-stop-pause-replay) · [movies](#movies-and-the-score) · [cold scene entry](#the-cold-scene-entry-sequence-and-what-each-missing-step-sounds-like) · [battle track](#the-battle-sound-set-picks-the-fights-track) · [`music_01` bank](#global-pool-bgm-the-music_01-bank)
- **libsnd**: [SsAPI sequencer](#ssapi-sequencer-0x80061-0x80067-cluster) · [tempo](#where-wall-clock-tempo-becomes-an-integer-tick-step) · [event decode](#the-decoder-does-not-consume-a-whole-event) · [key-on pitch law](#the-key-on-pitch-law---note-against-the-tones-center) · [voice allocator](#voice-allocator--key-onoff-flush-the-middle-tier)
- **libspu**: [SPU control](#libspu--spu-control-0x80068-0x8006d-cluster) · [DMA transfer engine](#spu-dma-transfer-engine) · [reverb](#reverb-model-engine-audio) · [Gaussian resampler](#voice-resampler---4-point-gaussian-interpolation-engine-audio) · [seq-management layer](#ssapi-seq-management-layer-above-libspu)
- **Measured**: [audio-trace oracle](#audio-trace-parity-oracle) · [audio state sweep](#the-audio-state-sweep) · [real retail PCM](#real-retail-pcm)
- **Port**: [Sequencer](#engine-audio-model---sequencer-port) · [SPU](#engine-audio-model---from-scratch-spu-port) · [SFX bank + scheduler](#sfx-bank--scheduler) · [battle command blips](#the-battle-command-surfaces-blips) · [sustained cues](#sustained-cues-loop-until-the-teardown-releases-them) · [XA-ADPCM](#xa-adpcm)
- **Voice**: [arts shout](#battle-arts-voice-shout-path-engine) · [animation cue track](#the-second-shout-trigger---the-animation-cue-track-fun_800508dc) · [XA dispatchers and census](#cd-xa-voice-clip-dispatchers-and-static-cue-census) · [a normal attack](#what-a-normal-attack-sounds-like)
- **Measurement**: [audio-trace parity oracle](#audio-trace-parity-oracle) · [open items](#open-items)

## Path-string cluster

The string cluster at `0x8007B380` holds the file extensions the sound subsystem appends to scene-asset paths. Full layout in [`formats/sound-driver.md`](../formats/sound-driver.md). Eight extensions in the cluster: `.spk`, `.LZS`, `.dpk`, `.MAP`, `.PCH`, `.pac`, `STR`, `bse.dat` (the battle SFX descriptor bank, [`bse-dat.md`](../formats/bse-dat.md)).

## SCUS consumers

| Function | Role |
|---|---|
| `FUN_8001FA88` | **Battle sound-bank / `.dpk` loader.** Loads `bse.dat` (the battle occupant of the `>= 0x200` SFX descriptor bank - called only from battle init `FUN_800513F0`, not at boot), then per-scene `.dpk` from `h:\main\bg\domepack\…`. |
| `FUN_8001FC00` | **Streaming-asset loader.** Builds paths under the `sound\` prefix; the XA / `.pac` / `STR` consumer. |

`FUN_8001EBEC` is not a third sound consumer: it is the graphics-side character-TMD equipment-conditional group-transform swap (it reads `DAT_8007C018[_DAT_8007B824 + 0..2]`, the loaded battle-character TMD pointers) - see [`formats/sound-driver.md`](../formats/sound-driver.md#consumers) and [`formats/character-mesh.md`](../formats/character-mesh.md#10-group-cap--equipment-conditional-swap).

Both `FUN_8001FA88` and `FUN_8001FC00` carry a dev/retail split via `_DAT_8007B8C2`. The **retail** branch (`!= 0`, the value retail boots with) loads via PROT indices directly. The **dev** branch (`== 0`) opens an `h:\` path through `FUN_8003E6BC`, which is a plain host-trap wrapper - `strcpy`, then `FUN_800608F0` (`break 0x103`), then fseek/fread/fclose. It performs no name resolution of any kind, and the paths it opens do not exist on the disc, so retail never takes it. Note the opening gate in both functions is the unrelated word `_DAT_8007B868`; they reach `_DAT_8007B8C2` further into the body.

## VAB sound banks

Sony's standard `VABp`-magic instrument bank format. Documented at [`formats/vab.md`](../formats/vab.md). The dominant on-disc carrier is the [scene-VAB-prefixed streaming](../formats/scene-bundles.md) shape - the VAB body is preceded by a 4-byte chunk0 header. Implementation: `crates/vab` (header parser + extractor + ADPCM decoder).

Bulk scan finds 1191 `VABp` headers across 239 PROT entries. Multi-bank archives at `0889_sound_data2`, `0890_sound_data2`, `0891_level_up`. The `vab_01` cluster (CDNAME indices 1072–1194) is the standard distributed-bank layout.

## Per-actor sound effects

`FUN_800250D4(sound_id, voice)` **releases** a cue's voices: it resolves the
descriptor (the static table `&DAT_8006F198 + id*8` below `0x200`, the scene's
runtime bank `_DAT_8007B8D0` above it) and keys off `voice..voice+count-1`
through `FUN_800653C8`, whose body is the libsnd voice key-off
`FUN_80067480(0)` - the same primitive the side-band teardown stops voices
`0x16` / `0x17` with. Its callers are the part tick `FUN_80021DF4`'s
render-mode-5 arm, below.

The static `&DAT_8006F198` table is **100 8-byte descriptors** (sound ids `0x00..=0x63`); the `< 0x200` runtime check is a bound, not the size (id `0x64` onward is the `\PSX.EXE` dev-path rodata). Besides `FUN_800250D4` above, the cue-ring drainer `FUN_80016B6C` reads it and programs each voice via `FUN_80065034` (the libsnd `SpuSetVoiceAttr` analogue). Each entry decodes as `[+0 program][+1 tone/region base][+2 note-level][+3 voice-count + sustained bit 0x20][+4 channel]`; full layout + provenance on [`docs/formats/sfx-table.md`](../formats/sfx-table.md). Parser `legaia_game_tables::sfx_table` (disc-decoded, byte-exact vs live save-state RAM); the SPU programming itself is libsnd, outside the port boundary.

<a id="positional-sound-emitters"></a>
### Positional sound emitters

A part whose `+0x5A` is `5` - seated from a `model_sel = 0x4001` stager record
(`0x80021D08`) and set up by move-VM op `0x34` - is a looping sound placed in
the world: a town's river, a waterwheel. `+0xAC` is its cue, `+0xB0` its first
voice, `+0x90` / `+0x92` its left / right level, and `+0x9C` / `+0xA0` /
`+0xA4` / `+0xA8` the box it is heard in. Every tick the arm
(`0x800220D8..0x800226D4`) ramps the levels, tests the stored camera focus
`_DAT_80089118` / `_DAT_80089120` against the box, scales each level by how
deep inside the box the focus sits on each axis, and turns it into a **raw
voice volume**, `((_DAT_80084580 >> 1) * level * falloff >> 7) * scale >> 7`
clamped `0x3F80` (`scale` the per-row pair at `0x80091658 + row * 0x10`,
`row` the part's `+0x22`; row 0 is `0x80, 0x80`, stored once at boot by
`FUN_8001DCF8`). The first tick in range keys the descriptor's voices through
`FUN_80065034` with that volume `>> 7`; every later tick writes it straight to
the voices (`FUN_800657D0`), so the register a capture reads is the law, not
the key-on chain, and the write goes out in the score's flush, ahead of its key-ons
([an emitter's level rides the score's flush](#an-emitters-level-rides-the-scores-flush)); leaving the box, or the side-band request going unsettled,
releases them (`FUN_800250D4`). The arm keys only in game mode `3` and
behind the settled side-band pair. The overworld walks in mode `3` as well (only its map display is
`0x0D`), so `map01`'s Genesis Tree revival keys its emitter, cue `0x22B` on voices `16` / `17`. Port: `engine-vm::sfx_emitter`, ticked from
`World::tick_ambient_fx` with the focus the camera stored
(`frame_step::camera_before_world_tick`), its voices driven by
`AudioDirector::drive_sfx_emitters` on both hosts.

**A halted emitter is released when its part is freed, not by the arm.**
The arm has no halt case: a part whose script halts stops ticking with its
voices still keyed. The actor-list walk `FUN_8002519C` frees a halted actor
one walk later, and for a part ticked by `FUN_80021DF4` with `+0x5A == 5`
the free calls `FUN_800250D4(+0xAC, +0xB0)` (`0x80025278..0x80025290`)
whatever the key-on latch says. That is how a scripted loop ends: `rayman`'s
collapse beats (`P2[7]`, `P2[19]`) fire stagers whose emitters - the rumble,
cue `0x3E` on voices 16..17, and a runtime cue on voice 19 - loop while the
beat's flags are up (`0x5A0` / `0x5A1` for the rumble) and halt once it
clears them. Port: `World::retire_finished_ambient_parts` queues
`sfx_emitter::emitter_free`'s release; without it the rumble outlived the
beat for good (`engine-session/tests/rayman_collapse_audio_disc.rs`).

**A field init silences the cue voices.** The per-scene initializer
`FUN_801D6704` zeroes the volume of voices `0x10..0x17` and keys them off
(`0x801D6BB0..0x801D6BDC`) unless sound-flag bit 2 (op-`0x35` sub-op `6`) or
the warp-entry word `_DAT_8007B8B8` is up (`0x801D6B84..0x801D6BA8`), and
clears bit 2 later in the same init (`0x801D7348`). So an emitter still
looping when the player takes a door does not follow them into the next
scene. Port: `World::release_field_init_voices`, called from the field scene
entry; the engine's field entry is always cold, so the warp-entry gate never
applies there.

**The cue's volume pair is a velocity and a pan.** `FUN_80065034` takes the
larger half as the key-on velocity and stages the ratio as a third pan for the
key-on chain (`0x80065100..0x80065118`): `0x40` for equal halves,
`(r << 6) / l` or `0x7F - (l << 6) / r` otherwise. The ring and the direct
keys pass the voice-volume word halved on both sides. Port:
`VabBank::play_tone_pair`, `vab_bind::cue_volume_pair`.

**Measured.** Every sounding cue voice of every library mednafen state - 61, in
town, battle and cutscene states - is one the engine programs register
for register (`parity/tests/mednafen_cue_voice_parity.rs`): the bank matched on
disc from the voice's VAB slot header, the tone keyed through the cue path, the
volume from the voice-volume word for a ring cue and from the emitter law over
the captured part for the 22 emitter voices. A live `town01` session seats the
captured river emitter - cue `0x200`, `(3968, 1024)`, levels `56 / 56`, box
`(-10000, 2500, 10000, -2000)` - and keys and drives it.

## VAB slots - one installer, twelve records

Every bank retail opens goes through one installer, and its argument is the same
category byte the SFX descriptors carry. `FUN_8001FC00(raw_toc_index, category,
buf, append, len)` streams the entry into a staging buffer; **`FUN_8001E54C(category,
buf, len)`** then walks the streamed chunk list and installs it, taking the
header buffer from the 12-byte mixer record at `0x80091508 + category*12` (`+0`)
and the VAB slot from that record's `+8`, and opening the bank through
`FUN_8002630C` → `SsVabOpenHead` (sticky, at the SPU address the per-slot table
at `0x800917B0` holds) → `SsVabTransBody`. So every call site's
`FUN_8001FC00` / `FUN_8001E54C` pair names one `(PROT entry, slot)` binding
outright.

The same walk installs the stream's **score**: a type-`2` chunk is copied into
the slot's staging buffer and opened with `SsSeqOpen` (`FUN_80026410` on the
SEQ record `0x8007051C + slot * 0x10`), after the slot's previous sequence is
detached and closed (`FUN_800266E0` / `FUN_80026520`). On the disc every
entry that carries a `pQES` score past offset 0 carries it as a type-`2`
chunk - chunk order `(0, 1, 2)`, or `(0, 2, 1)` where the score precedes the
VAG bodies. The engine's scene loader finds a stream's score the same way,
walking the list with the port (`legaia_engine_system::chunk_install::seq_chunk_offset`)
rather than searching the bytes for the magic.

| Slot | Bank | Installed by |
|---|---|---|
| `0` | PROT 0868 system bank | resident |
| `1` | the current BGM bank (`music_01`, variable) | `FUN_800243F0` |
| `2` | PROT 0869 class-2 bank (`0875` alternate); a minigame's own bank in fishing / slot machine / dance | `FUN_800520F0`, `FUN_801CF00C`, the minigame overlay inits |
| `3` | a `vab_01` side-band bank (variable) | `FUN_800243F0`, from `_DAT_8007BABC` |
| `6` | PROT 0876 field bank | field init `FUN_801D6704` |
| `7` / `8` | the two `monster.snd` banks | `FUN_8003E104` (below) |
| `11` | PROT 0889 reward bank | `FUN_8004E568` |

The record initialiser `FUN_8001D424` writes `+8 = record index` for all 16
records, then assigns their header buffers from one base with four pairs sharing
one - and `FUN_800265E8` gives those same pairs one SPU base. Slot 6 and slot 2
are therefore the same physical bank in two modes, which is why retail needs no
extra SPU room for the field cues: the field init loads PROT 0876 into slot 6
and the battle mode init closes it before the battle loader fills slot 2
([per mode](../formats/sfx-table.md#one-region-per-mode-slot-2-and-slot-6)). Slot sizes, the SPU map and the structural
checks behind each pin: [`formats/sfx-table.md`](../formats/sfx-table.md#which-prot-entry-reaches-which-slot).

The seeder and the reader are ported at opposite ends and never meet:
`legaia_engine_system::scus_leaf_kernels::seed_boot_offset_table` writes the
twelve-word image and `legaia_game_tables::sfx_table::spu_base_for_slot` answers the
query the engine's audio host actually makes, returning the same values as
literals. `crates/engine-system/tests/infra_boot_offset_table.rs` asserts the two
agree slot by slot, including the one slot the seeder skips and the four
aliased pairs, so the duplication is guarded rather than silent.

## Monster sound bank - `h:\mpack\monster.snd`

Battle-time monster sound banks live in a single packed `monster.snd` file. The loader is `FUN_8003E104(monster_idx, slot, dst_buf)` - called twice from the battle scene loader `FUN_800520F0` (slots 7 and 8, for the active battle's two monster sound banks). It reads the resident bank index at `0x801C8980` (`[u32 reserved][u32 count][u32 start_sector[count + 1]]`, start sectors relative to the archive's own start), takes sectors `[start_sector[bank], start_sector[bank + 1])`, and dispatches. Its check of `bank` against the count only prints `ERR monster over` (`jal printf` at `0x8003E14C`); the read goes ahead either way. The dispatch:

The gate is `beq v0,zero,0x8003E25C` at `0x8003E1FC`, so the **zero** arm is the one that jumps to the path-based open:

- **Dev path** (`_DAT_8007B8C2 == 0`) - `0x8003E25C` onward, using the host-trap file API: `FUN_800608F0` (`break 0x103`) → `FUN_80060920` (fseek to record × 0x800) → `FUN_80060944` (fread) → `FUN_80060910` (fclose). Path string: `h:\mpack\monster.snd`.
- **Retail path** (`_DAT_8007B8C2 != 0`, the fall-through) - runs `FUN_8003EE7C` / `FUN_8003ED04`, stages `(size, dst)` into the gp window at `+0x97c` / `+0x894`, kicks the async CD read via `FUN_8003F128`. Sets a 120-frame timeout at `+0x91c`.

### Hero victory voices - the tail clips of `monster.snd`

`monster.snd`'s TOC (count word `0xCE` at file offset `+4`, then sector offsets) indexes more than the per-monster banks: its **tail clips carry the party's victory-pose voice lines**, streamed by the same `FUN_8003E104` at results time - which is why these vocals survive any sweep of the `XA/` CD-audio files. Runtime-confirmed via recomp CD-sector capture: a forced weak victory reads exactly the selected clip's sectors at pose time.

Selection, all in the results sequencer `FUN_8004E568` (see `ghidra/scripts/funcs/8004e568.txt`):

1. **Pose tier** from the pose actor's HP: `cur >= 3/4·max` → tier 0, `>= 1/2` → 1, `>= 1/4` → 2, below → 3; any status in mask `0x107B` at `+0x16E` forces tier 4. Tiers 2-3 roll into the weak arm with probability 1/2 and 3/4.
2. **Pose action id** (`0x11..=0x18`) from the per-character 6-byte table at SCUS `0x800788A0`: columns 0-1 the healthy pair, 2-3 the alternate pair, 4-5 the weak pair. Action id − `0x11` = the entry index in the character's base "ME" win-pose archive (readef slot `3·char + 2`); the weak entries 4/5 are the near-static breathing streams the sequencer **loops**, the others play one-shot.
3. **Voice clip byte** at SCUS `0x80078867 + action + char_id·8` (clip = byte − 1), fed to `FUN_8003E104(clip, 7, dst)`. The bytes are a 4 × 8 table at `0x80078880`, directly below the pose table (`legaia_game_tables::victory_pose::victory_voice_bank`). Per-character clip bands: Vahn `0xB8..=0xBC`, Gala `0xBD..=0xC3`, Noa `0xC4..=0xCB`, fourth-slot `0xCC` (constant row).
4. **Install and key.** Phase 2 opens the streamed bank as VAB slot 7 (`FUN_8001E54C(7, dst, 0x19000)` at `0x8004ED68`), over the formation's slot-7 bank. The sequencer plays nothing itself: every win-pose record's cue track fires cue `0xA1` at its own frame, a party cue below `0xA7`, so the funnel keys `bse.dat` row `0x23D` (program `0`, note `0x3C`) in the actor's category `7` - the voice. Both hosts stage the bank for slot 7 while the sequence runs (`World::battle_monster_sound_banks`); `crates/engine-session/tests/victory_voice_disc.rs` keys the row in Vahn's bank and hears it.

The `gp+0x9F4`-keyed bark jukebox inside the same function (ids `0x19F`-`0x1AF` → `XA20`/`XA21`/`XA22`) is a **different path**: `gp+0x9F4` is the battle's first monster id (`0x8007BD0C`, written at battle load), and the jukebox is the party-wipe arm's boss bark, once on the loss's results frame ([battle-round-loop.md](battle-round-loop.md#the-wipe-frames-the-killing-monster)). No XA plays at a victory's pose time.

## BGM dispatch

The field VM's opcode `0x35` writes the BGM ID to `_DAT_8007BAC8`. `FUN_800243F0` (the per-frame asset poller) resolves it to a PROT index - `bgm_id >= 2000` is the global pool, and `bgm_id < 2000` is a scene-local id that retail answers with a fallback track ([below](#a-scene-local-id-loads-a-fallback-track-not-a-scene-bank)). There's no literal BGM table.

See [`subsystems/script-vm.md`](script-vm.md) → "BGM lookup table" for the resolver code. For the human-readable map between each track's debug sound-test ID, the scene it plays in, and its official OST title, see [`reference/music-tracks.md`](../reference/music-tracks.md).

### Resolver arithmetic

`FUN_800243F0` reads the id at `_DAT_8007BAC8` and branches on `slti … 0x7d0`:

| Branch | Resolved PROT index | Globals |
|---|---|---|
| `bgm_id < 2000` (scene-local) | stored: `*(0x80084540) + 6 + bgm_id`; loaded: `*(0x8007BC64) + 2` | `0x80084540` = scene block base |
| `bgm_id >= 2000` (global pool) | `*(0x8007BC64) + (bgm_id - 2000)` | `0x8007BC64` = `music_01` bank base |
| `bgm_id == 0x1000` | none - the load is suppressed | see below |

The result is stored to `0x8007BAB8` and compared against the currently-loaded
index at `0x8007BA9C`, so a re-select of the playing track is a no-op. Both
laws are readable at runtime: on a running retail image `0x8007BC64` holds
`990` - the **raw** in-RAM TOC pool base. Extraction-frame indices run two
below raw (the +2 filename skew, see [`../formats/cdname.md`](../formats/cdname.md)),
so the bank's low range sits at extraction `988`; the engine maps a sound-test
index to its extraction entry through the piecewise
`legaia_engine_system::music_labels::prot_entry_for_bgm_id` (a 2-entry gap at
extraction `1056`/`1057` splits it, see [`../reference/music-tracks.md`](../reference/music-tracks.md)).

#### A scene-local id loads a fallback track, not a scene bank

The scene-local row forms two different indexes. The one stored to
`_DAT_8007BAB8` (`0x80024458`) is the scene block's `*(0x80084540) + 6 + id`,
and it only drives the change test. The one handed to the loader is
overwritten: the arm at `0x800245A4..0x800245BC` (`slti v0,v1,0x7d0` /
`beq v0,zero,0x800245C0` with `move s1,a0` in the delay slot) sets
`s1 = *(0x8007BC64) + 2` for an id below 2000 and parks the id in `gp+0x728`,
whose only reader is the `WARNING BGM NO %d` debug print (`0x800164EC`, format
string at `0x8001010C`). `s1` is what the stage-1 arm loads into category 1
(`move a0,s1` / `li a1,0x1` at `0x80024668`). With `0x8007BC64 = 990`
(twelve of twelve catalogued mednafen states sampled), that is raw `992` =
extraction `990` = global slot `2` - the track id `2002` plays. The side-band
resolver's scene-local arms end the same way (`vab_01 + 2`,
[`sfx-table.md`](../formats/sfx-table.md#the-side-band-bank-a-field-script-selects)).

So retail has no scene-local bank and stages no scene bank at all: the field
initialiser's only bank loads are slot 6 (PROT 0876) and the ending arm below,
and the one BGM slot changes only when the resolved track does. Only `teien`
among the field scenes has a VAB-bearing entry in its block. Both play hosts
match: they stage no scene bank, and `SceneHost::route_bgm_events` plays a
scene-local id through the owned-VAB path on
`SCENE_LOCAL_BGM_FALLBACK_ID`'s entry, keeping the id itself for the
directors' same-track test (as retail's change test keeps its own index);
`engine-scene-host/tests/global_bgm_owned_vab_disc.rs` pins it. The disc-wide
op-`0x35` census has no scene-local start, so no shipped script takes the arm.

#### `0x1000` is a park sentinel, not a track

`4096` is outside the `2000..=2077` pool and resolves to no entry, and the
resolver never tries: at `0x8002454C` it loads `_DAT_8007BAC8`, compares it
against `li v0, 0x1000`, and on equality falls into `0x80024560`, which copies
the pending index `_DAT_8007BAB8` straight onto the loaded-index barrier
`_DAT_8007BA9C`. The equality test four instructions later then reads them as
equal and skips the whole load. So the id means **leave this slot parked**,
and it is the shared sentinel of *both* streaming slots: the block at
`0x800244C0` applies the same `0x1000` test to the second slot's id
`_DAT_8007BABC`, copying it onto its own barrier `_DAT_8007BAA0`.

Across the catalogued mednafen corpus the sentinel appears only in the ending
states - three carry it on the BGM slot and three on the second slot - which
is where a save would be parked with no field track owed. Every other state
carries a `2000..=2068` id. A state's *scene* still does not decide this; the
globals do.

The port routes a sentinel start to no director - there is nothing to play -
so a director's last start cannot stand in for the word. The host keeps the
word itself: `SceneHost::bgm_track_word` takes every sub-op `1` / `9` id as
the start arm stores it, the sentinel included, and is what the retail
comparison corpus compares against a state's `0x8007BAC8`
(`engine-scene-host/tests/bgm_track_word_disc.rs`).

#### A park behind a start in the install slice sounds nothing

The field init calls the swap poller in a loop only after the MAN loader has run
the entry's install slice (`FUN_801D6704`, `0x801D72D4..0x801D7320`), so the poller
reads the track word once, as the slice left it. A slice that starts a track and
then parks therefore loads nothing: the park copies the pending index onto the loaded
one (`0x8002454C..0x80024560`) and the start is never heard; behind a plain door the
init has closed the slot, and the scene is silent. `juui1`'s entry starts `2011`
(`+0x0C`) and, arriving through `conc2`'s vortex with `0x445` up, parks (`+0x21`)
before its first `0x21`; every `juui1_vortex_*` state holds the word `4096`, the
barrier pair on the park's index (`3086`) and the slot silent. The engine's install
slice routes both words in one drain, and a park there takes back the start
attached in that drain (`SceneHost::route_bgm_events`), so the vortex is silent as
on retail. A picker entry is the exception: a picked scene whose own start dropped
the inherited track keeps that start sounding, as below
(`FieldVmState::picker_start_kept`). Pinned by
`engine-scene-host/tests/door_keep_bgm_disc.rs`.

#### A picked scene that parks inherits its door's track

Several field entry scripts open with a park start and select their own
track only under a story or position test: `bylon` parks, then starts `2019`
only inside its monastery box; `retockin` and `station` park on the
free-roam story state. A park keeps whatever the slot holds: behind a door
that raised sub-op 6 that is the music the door brought (`retock`'s rec-18
door into `retockin` raises it), behind a plain door the field init has
closed the slot and the park is silence
([below](#a-door-keeps-its-music-only-behind-sub-op-6)). A scene-picker
entry has no previous scene, so a bare park would leave it silent on a first pick and keep the previously picked scene's track on a
later one.

The port's picker seat is a door of another scene
([`PickerSeat::Arrival`](../../crates/engine-scene-host/src/scene_host/scene_entry/entry_seat.rs)),
and that scene's entry script names the track the door brings
(`ArrivalCatalog::home_bgm`: the first pool start of MAN partition-1 record
`0`, past any leading park). The seat arms
`FieldVmState::picker_bgm_inherit`; the first park start inside the
free-roam entry window plays it instead, and any real start before it drops
it, so a scene that starts its own track and then parks over it (`son`)
keeps its own. Door entries, resumes and the opening chain run the park as
retail does. Both play hosts get it through the shared scene host; pinned by
`engine-scene-host/tests/picker_park_bgm_disc.rs` and, over the whole picker
list in sequence, `web-play/tests/play_scene_select_bgm.rs`. A seat out of
the scene's own scripts (an `OwnSeat` arrival,
[engine.md](engine.md#picker-door-arrivals)) arms nothing: it is no door.

An entry script can start two tracks in one pass, and the second is the
scene's. `town0e`'s `P1[0]` starts `2016`, raises a side-band bank request
(`36 01 80 ..`, op `0x36` sub `1`), raises a second one, which halts until
the poller acknowledges the first ([script-vm.md](script-vm.md#the-stream-gates-on-op-0x36)),
and then starts `2070`. `2070` is the scene's home track: its cutscene
records `P2[7]` and `P2[8]` each switch to their own track and back to
`2070`. The engine requests both starts on the first frame and sounds
`2070`, on a picker visit and on the FMV 8 hand-off alike. `2070` is
sound-test track 70, `M122` "Blessed Rim Elm" (the resolver loads extraction
`1058`, `988 + id - 2000`), the ending's arrangement, not the town theme
`M14B` (`2016`) that `town01` plays, so the picked epilogue village does not
sound like the one the story starts in ([music tracks](../reference/music-tracks.md)).

### Which track a scene plays

The track is **script-selected, not table-driven**: nothing maps a scene to a
track. The scene's own event script picks it with an op-`0x35` operand, so the
resolution is recovered by running the scene's prescript and observing the
emitted id - `crates/engine-session/tests/bgm_scene_resolution.rs` does this
across the CDNAME corpus.

The law that sweep establishes: **every scene that starts BGM selects a
global-pool id.** The scene-local branch of the resolver is never taken by a
field scene, and a scene's own `scene_vab_stream`-wrapped SEQ
(`SceneAssets::seq_in_stream_entries`) is *not* its music source. Attempts to
identify a playing track by fingerprinting it against the bank fail for this
reason - the scene-local corpus they search is the wrong one.

A linear disassembly walk over a scene's event records is **not** a substitute
for running the prescript: it decodes data bytes as instructions and yields
implausible ids (values far outside the `2000..=2077` band) mixed in with the
real ones.

**The sweep sees a scene's entry track and nothing else.** A prescript emits
op `0x35` sub-op 1; a scene's *cutscenes* change music with sub-op 9, from
partition-2 timeline records the sweep never reaches. So "which track does
scene X play" has more than one answer per scene, and a defect confined to
the sub-op 9 path is invisible here - see
[`script-vm.md`](script-vm.md#sub-op-9-selects-its-commit-starts-the-track).

### The track-swap handshake (`FUN_800243F0` + op-`0x35` sub-op `0xA`)

The resolver above is one stage of a staged swap protocol. `FUN_800243F0`
runs a stage counter at `gp+0x744` through a 7-entry jump table
(`0x800108C8`), entered only while `_DAT_8007BAB8 != _DAT_8007BA9C` (a track
change is in flight). The stages: wait for CD idle and arm a 30-frame settle
delay (`gp+0x768 = 0x1E`); tear down + close the BGM slot `0x8007052C`
(`FUN_800266E0` + `FUN_80026520`) **unless** `_DAT_8007B750` bit 0 is set,
then kick the async payload load (`FUN_8001FC00`); count the settle delay
down; install the SEQ (`FUN_8001E54C`); re-attach the slot
(`FUN_80026478`) **unless** bit 1 (pause) is set; latch
`_DAT_8007BA9C = _DAT_8007BAB8`.

A script-owned swap (sub-op 9, committed by sub-op `0xA`), using the flag bits
tabulated below:

```mermaid
sequenceDiagram
    participant S as Script, op 0x35
    participant F as Flag word 0x8007B750
    participant P as Poller FUN_800243F0
    S->>F: sub-op 9 stores the new id, sets bit 0
    P->>P: wait for CD idle, arm 30-frame settle
    Note over P: bit 0 set, so the old track keeps the slot
    P->>P: kick payload load, count the settle down
    P->>F: set bit 3, load settled
    Note over P: stalls while bit 0 is set and bit 4 is clear
    S->>F: sub-op 0xA sees bit 3
    S->>S: detach and close the old track
    S->>F: set bit 4, clear bit 1
    P->>F: clear bits 0, 3, 4
    P->>P: install SEQ, re-attach slot, latch the loaded index
```

The sound flag word `_DAT_8007B750` coordinates it with the script. The full
writer census (SCUS + every based overlay image; store-offset scan, see
[`../tooling/address-reference-scan.md`](../tooling/address-reference-scan.md)):

| Bit | Meaning | Set by | Cleared by |
|---|---|---|---|
| 0 | script-owned start pending (defer the slot teardown to the script) | sub-op 9 (`0x801E0260`) | poller commit (`0x8002472C` clears 0/3/4), scene entry `FUN_8003AEB0` |
| 1 | BGM slot paused / detached | sub-op 2 (`0x801E0150`), sub-op 3 (`0x801E0174`), dance overlay `0x801CF328` | sub-op 1, sub-op 4, sub-op `0xA`, scene entry, game-over `FUN_8003C7EC` |
| 2 | "music not change": keep the audio across the next field init. The initializer skips its BGM ramp and close (`0x801D6A84`) and its key-off of voices `0x10..0x17` (`0x801D6B88`), and the poller latches any start without loading it ([below](#a-door-keeps-its-music-only-behind-sub-op-6)) | sub-op 6 (`0x801E01D8`) | field overlay `0x801D7348` |
| 3 | **load settled** - payload staged and the settle delay elapsed | the poller, one site only: `0x800246D0` (`\| 8`) | poller commit `0x8002472C` |
| 4 | **release-ack** - script has released the old slot occupant | sub-op `0xA` (`0x801E02B8`) | poller commit `0x8002472C` |

Bits 3 / 4 / 0 are the handshake: after setting bit 3 the poller **stalls**
(`0x800246E0..E8`) while bit 0 is set and bit 4 is not - i.e. when the swap
was started by sub-op 9, the old track keeps its slot until the *script*
commits. Sub-op `0xA` (arm `0x801E0264`) is that commit: it waits for bit 3,
releases the paused occupant (`FUN_800266E0` detach + `FUN_80026520` close -
the close is what the poller's own teardown also does; `FUN_80026520`
additionally clears the source's active flag and `SsSeqClose`s the handle
where `FUN_800266E0` only rewinds and detaches), then sets bit 4 and clears
bit 1. So a cutscene picks the exact beat the outgoing score dies on, and a
port that honours the sub-op 2 stop (which raises bit 1) but drops the `0xA`
commit leaves the music detached after the cutscene. The arm's early-return when
`_DAT_8007B868 != 0` mirrors the whole actor-sound family (`FUN_800266E0` /
`FUN_80026520` / `FUN_80026478` all no-op behind the same gate): that word
has **no setter in SCUS or any based overlay** - its only store is a bit-1
clear in the boot mode-init `FUN_8001DCF8` - so it reads as the dev/dual-mode
flag it is everywhere else, zero in retail play.

Engine side: the host resolves BGM bytes synchronously, so bit 3's wait is
satisfied on arrival (the same reasoning as sub-op 9's barrier).
`SceneHost::route_bgm_events` holds a sub-op 9 select (`pending_bgm_swap`,
the bytes resolved at the select) while `AudioState::start_pending_commit` -
the port's bit 0 - is up, and the commit releases the occupant
(`BgmDirector::stop`) and starts the held track. A commit with nothing held
routes to `BgmDirector::unhalt_pause` - release the source only if the pause
latch is still set, then clear the latch unconditionally. A select whose
window a scene load ends (the MAN loader clears bit 0) is attached at the
next drain, unless a start in that drain replaces it, as the poller reads the
latest word. `see
ghidra/scripts/funcs/800243f0.txt`, `800266e0.txt`, `80026520.txt`.

### The swap takes a settle and a read

The poller walks one stage per call, one call per game frame, through the
table at `0x800108C8`:

| Stage | Arm | Does |
|---|---|---|
| 0 | `0x800245F0` | wait for CD idle (`FUN_8003DE7C(1)`), arm the settle `gp+0x768 = 0x1E` (`0x8002460C`) |
| 1 | `0x80024818` | wait for CD idle |
| 2 | `0x8002461C` | unless bit 0: detach and close the field-BGM slot (`0x80024648..0x8002465C`); kick the payload read `FUN_8001FC00`; under `cdmode == 2` the settle becomes 60 (`0x800246A4`) |
| 3 | `0x80024818` | wait for the read |
| 4 | `0x800246B4` | wait for the settle to reach zero, set bit 3, stall while bit 0 is up and bit 4 is not, then clear bits 0 / 3 / 4 |
| 5 | `0x80024778` | install the SEQ (`FUN_8001E54C`) |
| 6 | `0x80024790` | unless bit 1: re-attach the slot (`FUN_80026478`); latch loaded = requested |

The settle counts down by the frame step on every call from stage 0 on
(`0x80024880..0x80024894`; under `cdmode == 2` by one, with a `VSync`), so a
mid-scene start sounds at stage 6, the settle or the read, whichever is
longer, plus two frames after the start. The two script arms that wait on
the walk re-run their own PC (`0x801DEE4C`): sub-op 9 while a swap is in
flight (`0x801E0238`, requested against loaded) and sub-op `0xA` until bit
3 (`0x801E0288`). Sub-op 1 waits on nothing: it stores the word
(`0x801E012C`) and the next poller call starts the walk.

Stage 6 latches the requested index of that call (`0x800247B4..0x800247C4`), not the one
stage 2 read. A new word arriving past stage 2 therefore plays the old track with the
walk reporting the new one loaded; the port's `route_bgm_events` starts the newer word
instead. No script record reaches that window: a walk of every scene MAN finds no second
sub-op `1` a frame or more behind a first inside the read
([settled](../reference/re-settled-threads/audio.md#no-script-changes-the-bgm-word-inside-a-swaps-read)).

Stage 4's commit also closes battle source 5 (`0x80024750..0x80024760`) and rests every
source's volume at `0` until stage 6: the only thing that stops a battle theme is the next
walk.

A script-owned swap holds its commit one frame past the stage word's `4`. The stage-3
pass that finds the read done writes the word; bit 3 rises on the stage-4 pass, a game
frame on (`0x800246D0`), and a sub-op `0xA` waiting on it commits in that frame, after
the poller's call. The pass that reads the commit's bit 4 is then the next frame's, so
the attach is three passes behind the commit where a plain start's is two behind bit 3.
`ropeway` `P2[31]`'s walk film reads its select at vsync `31` (bit 0), the word at `4` on
`93`, bit 3 on `95` and the commit's bit 4 on `96`, its `VSync(0)` close holding that
frame a vblank (the `sflags` and `stage` columns, PCSX-Redux). The port's walk runs the
read plus a frame step to bit 3 (`BgmSwapPoller`, `World::tick_bgm_swap`); timed to the
word, its commit ran a frame early and the beat's ops after it `3` vsyncs early.

A scene's entry start does not take this time on screen. The field init
calls the poller in a loop with no `VSync` until requested and loaded agree
(`0x801D72D4..0x801D7320`), so the settle runs down in microseconds and the
read is part of the load; the first field frame comes after the install.

Measured on retail with
[`autorun_bgm_swap_latency.lua`](../../scripts/pcsx-redux/autorun_bgm_swap_latency.lua),
which makes sub-op 1's store into the track word from a field state and logs
the poller every vsync (frame step 2 throughout):

| State, word | Entry | Stages 0..2 | Stage 3 (read) | Stage 4 | Stage 6 (attach) | Playing |
|---|---|---|---|---|---|---|
| `retock_field_card_boot`, `2001` | 989, 78 sectors | +1..+5 | +6..+61 | +62 | +66 | +69 |
| `town01_field_card_boot`, `2045` | 1033, 74 sectors | +2..+6 | +7..+62 | +63 | +67 | +69 |
| `retock_field_card_boot`, `2022` | 1010, 27 sectors | +1..+5 | +6..+61 | +62 | +66 | +68 |
| `retock_field_card_boot`, `2044` | 1032, 101 sectors | +1..+5 | +6..+61 | +62 | +66 | +69 |

The stage columns are the stage word as a vsync reads it, which names the stage the next call runs. The install runs on the frame the word turns `6`: the source opens there with its sequence stopped. The re-attach runs on the frame the word returns to `0`, and the play flag and the loaded index rise with it. So the track plays three passes after the word first reads `4`, and behind a commit three passes after the commit's frame: `kor5` `P2[5]` closes the old track on vsync `41`, opens the source on `47` and plays on `50` at frame step `3` ([walk film](../tooling/walk-film.md#the-musics-columns)).

The old track's slot closes at stage 2, about six vsyncs in. The read, not
the settle, holds the walk: stage 3 waits 56 vsyncs on every entry, from 27
sectors to 101, so the read's length is not the entry's and the settle has
long run out when stage 4 is reached. A new track is first heard a little
over a second after the op.

Engine side: `legaia_engine_system::sound_state::BgmSwapPoller` is the walk
on the vsync clock, seated at `AudioState::bgm_swap`, with the measured
stage-4 time as `World::BGM_SWAP_READ_VSYNCS` (62) and three game frames to
the attach (the settled pass, the install, the re-attach). An op-`0x35` sub-op 1
or 9 that changes the word outside the field init's install slice starts it
(the park sentinel and the same word do not), `World::tick_bgm_swap` runs it
once a tick, and `FieldAudioHost::bgm_ready` holds sub-ops 9 and `0xA` as
retail does. Every port runner that steps a record holds the re-run as a
timed park, the cutscene timeline's slice included: stepped past by width,
a commit is lost, bit 0 outlives its select, the walk stays at stage 4 for
the rest of the scene and every later sub-op 9 re-runs forever (`geremi`'s
P2[1] closing commit, then its warp tiles' P0[14..16] selects).
`SceneHost::route_bgm_events` tears the old track down at the
start and holds the new one (`pending_bgm_install`) until
`World::take_bgm_install_due` reports stage 6; a committed sub-op 9 select
moves there at the commit. A field init ends the walk and attaches what it
held, unless the entry starts another track.

Stage 6 skips the re-attach while pause bit 1 is up (`andi v0,v0,0x2` /
`bne` at `0x8002479C..0x800247A0`), so a start the script pauses before the
install lands stays silent until the script's own sub-op `4` replays it.
`vozz` `P1[7]`, the Genesis Tree's revival, is the shape: `1 (2035)` and `2`
in one slice, the burst, then `4`; retail's capture holds bit 1 from the start
to the replay, and the theme is first heard at the replay. The port attaches
the install and pauses it before a sample is mixed
(`bgm_paused_install_disc.rs`); attached unpaused, the theme started at the
install and restarted at the replay.

### The side-band slot's walk

The poller's second slot loads the side-band bank a script requests with op
`0x36` sub `1` (`_DAT_8007BABC` against the acknowledge `_DAT_8007BAA0`). It
runs only on a pass that finds the BGM slot level (`0x8002458C`) and its own
pair apart (`0x800248B4`), through its own stage table (`0x800108E8`, stage
word `gp+0x748`), one stage a game frame:

| Stage | What the pass does |
|---|---|
| `0`, `1` | wait for CD idle (`FUN_8003DE7C(1)`) |
| `2` | kick the payload read `FUN_8001FC00` into slot `3` or `6` |
| `3` | wait for the read |
| `4` | install the bank (`FUN_8001E54C`); a slot-3 bank leaves for stage `10`, a slot-6 one reads its second half through stages `5` and `6` |
| `10` | copy the request onto the acknowledge, zero the stage, and for slot `6` raise the forced-channel latch (`0x80024AE0..0x80024B04`) |

Ahead of the table, a request under the slot-6 latch and the park word are
levelled with no load (`0x800244C0..0x800244F0`). The same probe as the BGM
slot's, with `LEGAIA_SIDE_ID` storing the request:

| State, request | Step | Stages 0..2 | Stage 3 (read) | Stage 4 | Stage 10 | Acknowledged |
|---|---|---|---|---|---|---|
| `s3_rimelm_freeroam`, `2018` | 2 | +1..+5 | +5..+60 | +61 | +63 | +65 |
| `s3_rimelm_freeroam`, `2040` | 2 | +1..+5 | +5..+60 | +61 | +63 | +65 |
| `s3_rimelm_freeroam`, `2018` beside BGM `2001` | 2 | +70..+74 (the BGM attaches at +68) | +74..+129 | +130 | +132 | +134 |
| `kor5_post_436_organic`, its own `2078` | 3 | +12..+18 (the BGM attaches at +9) | +18..+74 | +75 | +78 | +81 |

The read is the BGM slot's 56 vsyncs whatever the bank, so a request is
acknowledged four game frames and the read after its first pass, a little
over a second. The frames are whatever the game takes them at, and the
poller runs ahead of the field VM, so a script's request meets its first
pass on the next frame: `nilboa`'s Delilas intro stores `2093` on a frame
of `4` vsyncs, runs its next two passes on frames of `3`, and is
acknowledged `70` vsyncs after the store, where a steady frame of `2`
takes `66`. For that second the pair is apart: the requesting script's own
sub `2` barrier holds it, any other record's sub `0` cue holds too, and the
cue drainer walks no ring slot, so a cue another producer makes due in the
window is dropped
([`sfx-table.md`](../formats/sfx-table.md#the-ring-is-two-arrays-aged-by-one-function-and-drained-by-another)).
The field init is the exception, as for the BGM slot: its loop calls the
poller until both pairs are level (`0x801D72D4..0x801D7320`), so an entry
script's request is part of the load.

Engine side: `legaia_engine_system::sound_state::SideBandLoad` is the walk,
counted in game frames around its read (three passes to the kick, 56 vsyncs,
the pass that finds the read done and two more; standing while
`BgmSwapPoller` is in flight and opening a frame after it), seated at
`AudioState::side_band_load`.
Stages `0` and `1` wait on `FUN_8003DE7C(1)`, which on the retail path is the
stream queue's read in flight (`gp+0x988`): a battle pre-stage read issued on
the frame of the store holds the walk short of its kick (`uru` `P2[32]`: a
`16`-sector `PLAYER` head from vsync `364` to `382`, the pair levelled `84`
vsyncs after the store). The engine passes `World::battle_prestage_reading` to
the walk for it.
`World::request_side_band` stores the request. `World::tick_side_band_load` runs
once a game frame ahead of the frame's scripts, as the poller does, so a record
waiting on the pair runs on in the frame that levels it; it lands the acknowledge, the bank the hosts stage for it
(`World::side_band_bank`) and the slot-6 latch together. A request inside the
field init's window is level on the store.

### A door keeps its music only behind sub-op 6

Every field init decides the field BGM on bit 2 (`FUN_801D6704`, PROT 0897;
the initializer's debug print names the bit `meswork music_not_change`):

- **Bit 2 clear.** With the field-BGM source open (`_DAT_80070534`), the
  init ramps it down (`FUN_80062004(.., 0x78)`, `0x801D6AC0`) while the map
  reads, then detaches and closes it (`FUN_800266E0` + `FUN_80026520` on
  `0x8007052C`, `0x801D7154..0x801D7170`). It forces the loaded-index
  barrier `_DAT_8007BA9C` to `-100` and drives the poller to completion
  (`0x801D72D4..0x801D7320`), so the scene's track loads afresh - the same
  id included: a door with no sub-op 6 restarts the score.
- **Bit 2 set.** The source is left sounding. The poller tests bit 2 before
  its park test (`0x80024518`: `andi 0x4` / `bne` to `0x80024560`) and copies
  the requested index onto the loaded one, so the start never loads. The
  track word takes the new scene's id while the slot plays the track the
  door brought; a later start of that id is no change, and any other id
  tears the slot down and loads it.
  Two more arms take the same copy (`0x80024530..0x8002455C`): the park
  word `0x1000`, and a warp entry (`_DAT_8007B8B8 != 0`) under a battle sound
  set below zero, the set that keeps the field track through its fights.

The entry script's head start falls inside that window: the MAN installer
`FUN_8003AEB0` runs the scene script's first frame slice (`FUN_8003AB2C`,
`0x8003BAD8`) before the init's poller loop, and bit 2 is cleared only after
the loop (`0x801D7348`). The capture `s2_rimelm_town01` shows the result: in
`map01`, entered from `opurud` behind its `P2[9]` sub-op 6, the word is
`2000` (`map01`'s head start), the requested and loaded index are both `990`,
and the field source plays `2064`, the opening's track. Sol's floors are the
other measured case: `kor4` starts `2045`, its rooms `koin6` / `koin4` start
`2041`, every `kor4` door into them carries sub-op 6, and the route-walk
states hold `2045` under the word `2041`.

The disc uses it as the "same area" mark: the door records of a town's
interiors, the kingdom maps' door records and the Sol floors raise sub-op 6 right
before their scene change. The ending theme is outside the rule: it sounds
from sound source 10 (`0x800705BC`), which the close never touches, and its
one-shot latch `_DAT_8007B9B8` skips the init's whole BGM block once it is
installed.

Engine side: `World::release_field_init_voices` consumes the bit at the
field entry. Clear, it queues `BGM_SUB_OP_ENGINE_FIELD_CLOSE`, which
`SceneHost::route_bgm_events` turns into a director stop unless the
occupant is the ending theme. Set, it opens `AudioState::bgm_entry_latch`
for the first system-script slice (the install's), and the field host turns
every start issued while bit 2 or that latch is up into
`BGM_SUB_OP_ENGINE_LATCH`: the host stores the word and remembers the id
(`SceneHost::bgm_latched`) without calling the director. Pinned by
`engine-scene-host/tests/door_keep_bgm_disc.rs`. `see
ghidra/scripts/funcs/overlay_0897_801d6704.txt`, `800243f0.txt`,
`8003aeb0.txt`.

An overworld entrance is one of those door records. `map03`'s `P2[13]`
runs `35 00 00 06` and then its `0x3F` into `son`, whose entry starts
`2058` and parks on `0x1000` under a story test (`P1[0]` `+0x0C`, `+0x23`):
the retail state `son_field_door_hop`, crossed on that record, holds `2000`
sounding under the park word. The engine's overworld entity SM keeps only an
entrance's `0x3F`, so the crossing walks the record's path
(`man_field_scripts::record_path_trace`, the same flag-test walk that
replays the record's flag writes) and raises bit 2 when a sub-op 6 lies on
it ahead of the scene change (`World::raise_keep_audio_across_field_init`).
Without it the init closed the overworld theme and `son` played `2058`.
Pinned by `door_keep_bgm_disc.rs`'s `map03s_son_entrance_keeps_the_overworld_theme`.

### A scene change closes the old scene before the new bank loads

Retail never uploads a scene's bank under a sounding note of the scene before
it. With bit 2 clear (and no warp entry) the field init `FUN_801D6704` does,
in this order:

| Address | Call | Effect |
|---|---|---|
| `0x801D6AC0` | `FUN_80062004(source, level, 0x78)` | a decrescendo: `FUN_80061EDC` clamps the amount to the sequence's current level and raises its flag `0x20`, so the field score ramps to silence over `0x78` ticks while the map reads (`FUN_8001F7C0` at `0x801D6AE8`) |
| `0x801D6BB0..0x801D6BDC` | `FUN_800657D0(v, 0, 0)` then `FUN_800653C8(v)`, `v = 0x10..0x17` | each cue voice's shadow volume is written `0` (flags `\| 3`) before its key-off, so its release is unheard |
| `0x801D7164..0x801D716C` | `FUN_800266E0` + `FUN_80026520` on `0x8007052C` | the source is detached and closed, its notes killed at the level the ramp left |
| later | the poller, op-`0x36` sub `1` | the next track's bank and the side-band bank arrive a CD read on |

`see ghidra/scripts/funcs/overlay_dialog_mc4_801d6704.txt` (the complete dump), `80062004.txt`,
`80061edc.txt`, `800657d0.txt`. The block runs only with the field-entry word
`_DAT_8007B8B8` at `0` (`0x801D6A5C`, `0x801D6BA0`): a battle return has its own
ramp, of the battle source ([below](#the-battle-music-timeline)).

The engine's load is instant. Closed by a bare key-off of the score and of voices
`0x10..0x17` at full level, with the next scene's head start uploading its bank on
the next frame under the release tails, a door `retock -> town01` would leave eight
of `retock`'s voices reading `town01`'s freshly uploaded bank from the frame after
the change, the last for 22 frames; a pick `retock -> town01` all fifteen, and
`town01 -> rikuroa` `town01`'s ambient loop reading the side-band bank `rikuroa`
stages in its place.

A door in the retail-faithful mode holds the frame for the init's load
([engine](engine.md#fidelity-and-enhancements)), and there the close keeps
retail's clock: the host issues the decrescendo at the door
(`FUN_80062004(.., 0x78)`'s slide on the sounding sequence) and closes the
source only when the hold has the poll's reads left
(`SceneHost::bgm_door_close`), so the old score fades under the black as
retail's does. A film of `korout` into `kor` reads retail's volume stepping
`107 -> 1` over vsyncs `108..214` and the engine's on the same steps, the
close `127` vsyncs after the ramp begins on both. Retail's new track plays
from the end of its own read, one side-band read (`55` vsyncs) ahead of the picture: the MAN
installer runs the entry script's first slice (`FUN_8003AB2C` at
`0x8003BAD8`) ahead of the init's poll loop, the loop reads the track and
then the side-band bank the slice asked for (`0x801D72D4..0x801D7320`), and
stage 6 plays the track as its own read ends. `korout` into `kor` reads the
slice's word store on vsync `186`, the source closed on `235`, the track
playing on `291`, the side-band acknowledge on `345` and mode `3` on `346`.
The port runs the slice inside the hold once the track has settled
(`World::run_install_slice_in_load`), so its attach stands that read ahead too.

<a id="the-first-door-after-a-menu-reads-the-player-pack"></a>
**The first door after a menu reads the player pack.** The init opens on `FUN_8001E890`, which
reads PROT 0874 (raw `0x36C`, `51` sectors) only while the residency word `0x8007B9C4` is `0`
(`0x8001E900..0x8001E944`) and leaves it at `1`. A menu-overlay screen (game modes `0x16` / `0x17`: the
pause menu, a shop) zeroes it, so the next door pays `45` vsyncs more: `korout` into `kor` holds mode `2`
for `241` vsyncs, and for `286` with the pause menu opened and closed on the way. The old score stays at full
for the read and fades behind it: a Door of Light used from `kor` starts its ramp `48` vsyncs into
mode `2`, where a walked door starts it on the third. Port: `World::player_pack_dropped`,
`DOOR_FIELD_INIT_PLAYER_PACK_VSYNCS`. Grade `disassembly` + `capture`.
Pinned by `engine-session/tests/door_close_ramp_disc.rs`.

Both kinds of scene change take retail's order. The field init's voice
teardown mutes before it keys off (`World::take_sfx_voice_mutes`,
`AudioDirector::mute_sfx_voices`), and its close
(`BgmDirector::close_field_source`) runs the ramp as a 30 ms fade of the SPU
and the CD input (`AudioSink::fade_to_silence`), the score's clock frozen, then
cuts what was sounding when it began - score, voices, reverb tail, CD-XA
stream, which the map read would have taken the drive from - and brings the
master back to full. Until the cut the director holds the BGM commands the new
scene issues, leaves its emitters and directly keyed voices queued on the
world, keeps the cue scheduler still and defers the side-band and
shared-region refills; the frame after the cut replays them in order, so the
new track starts about two frames later than it did. A **direct** entry (the
scene picker on both hosts, a card load, a New Game, the prologue skip:
`AudioDirector::begin_scene_switch`) takes the same fade and drops the cue
queue too. A voice the new scene keys during the fade sounds on; nothing
sounding, nothing is held; the cap is six audio frames, for a host whose output
pulls no samples. A door behind sub-op 6 has no close and is untouched. Pinned
by `engine-session/tests/picker_switch_audio_disc.rs` and the page's
`a_picked_scene_cuts_the_last_ones_sound_before_its_bank_loads`.

What the player hears across a door, measured on retail with
[`autorun_audio_timeline.lua`](../../scripts/pcsx-redux/autorun_audio_timeline.lua)
(`LEGAIA_POKE=15:3:30:50` stands the player on `kor`'s door into the overworld
`korout` from `kor_field_route_walk`; frame step 2, vsyncs from the poke):

| Vsync | Retail |
|---|---|
| `+2` | the scene word names `korout`; the door's walk-out runs in mode `3`, `kor`'s `2005` at full |
| `+82` | mode `2`, the field init |
| `+85..+191` | the field source's flag `0x20` up, its volume `107 -> 1`, one step a vsync: the `0x78`-tick ramp |
| `+123` | the entry script's head start stores `2000` (requested `2000`, loaded `-100`) |
| `+211..+213` | the source closes, its last voices off; nothing sounds |
| `+268` | the poller attaches the new track; `+269` is `korout`'s first frame |
| `+283` | the score's first key-on |

So the old track plays at full through the walk-out and fades over the load, and
the new one attaches a vsync before the first frame and keys its first note `14`
vsyncs after it. The engine
plays the walk-out the same way (`72` ticks at full on the same door), cuts the
`0x78`-tick ramp to its `30` ms fade at the change, and keys the new score's first
note `17` frames after the first frame: the two frames the cut holds the start,
plus the score's own lead-in.

### The overworld's story cutscenes are door records too

`map01`'s entry script `P1[0]` tests a run of story flags and spawns one
partition-2 record per flag: `0x2C1` spawns flat `0x31` (`P2[28]`, into
`town0b`), `0x2C2` `P2[29]` (`dolk`), `0x2C4` `P2[30]` (`vell`), `0x2C3`
`P2[31]` (`vozz`) and `0x2C5` `P2[32]` (`garmel`) (`72 C3 F3 00` at `+0x107`,
`44 34` at `+0x201`). Each runs camera moves and waits, then sub-op 6 and its
`0x3F` (`P2[31]`: `35 00 00 06` at `+0x1E8`, the `0x3F` at `+0x1F6`); the
debug labels of `P2[29]` and `P2[31]` name a tree's revival. No walk-on
trigger tile names them, so the overworld crossing never reads them; the field
VM runs them like any spawned record, and its sub-op 6 arm raises bit 2.
`map02`'s `P2[11]` (into `dohaty`) and `map03`'s `P2[16]` (into `station3`)
are spawned by their scenes' entry scripts too (flat `0x34` at `map02` `P1[0]`
`+0x72`, flat `0x3D` at `map03` `P1[0]` `+0xEA`).

`vozz`'s Genesis Tree beat (`P1[7]`) raises `0x2C3` and sub-op 6 together
before its own change into `map01` (`+0x468`..`+0x478`), and `P2[17]` in `vozz`
clears `0x2C3` (`62 C3` at `+0x12`). So the story crosses two kept doors in a
row, and the track that sounds is the one the first door brought. Played on
from `vozz_genesis_tree_songi` with the pad (`autorun_story_forward.lua`), the
retail chain logs bit 2 at the `vozz` -> `map01` change and again at
`P2[31]`'s, and holds `2035`, `vozz`'s theme, under `map01`'s word `2000`
(`map01_tree_revival_cutscene`) and under `vozz`'s own `2035` afterwards
(`vozz_tree_revival_return`). The state `vozz_ozma_hatching_hover` sounds `2000`
instead because it reached `map01` through `garmel`'s plain door with `0x2C3`
poked: that door started `2000` afresh and `P2[31]` kept it.

The engine runs the same chain: `door_keep_bgm_disc.rs` keeps the music across
`P2[31]` taken as a door, across the entry script's own spawn of it, and across
a kept door into the overworld. A door replay that seeds a captured bank has to
raise `0x2C3` again (`arrival.flags` in `scripts/scenarios.toml`), since
`P2[17]` cleared it before the capture and `vozz`'s entry script reads it to
issue its start inside the latch window (`72 C3` at `+0x8C`).

### The control words: stop, pause, replay

The op's arm table is `0x801CEE00` in the field overlay, indexed `sub - 1`
behind `sltiu 0xB`. The three control arms each set or clear pause bit 1 and
hand the BGM slot `0x8007052C` to one sound-source primitive, and what each
does to the sequence is read off the libsnd call under it:

| Sub-op | Arm | Primitive -> libsnd | What the sequence does |
|---|---|---|---|
| `2` | `0x801E0138`, sets bit 1 | `FUN_800266E0` -> `FUN_80064370` -> `FUN_800641EC` | **stop**: the channel's notes are killed now (`FUN_800684CC`), the read cursor goes back to the sequence start (`+0x4`), flag `0x4` is raised |
| `3` | `0x801E015C`, sets bit 1 | `FUN_80026740` -> `FUN_8006282C` -> `FUN_8006275C` | **pause**: `FUN_8002657C(0, slot)` first sets the playing sequence's volume to `0`, the sounding notes with it (`FUN_80067E9C`), so they cut at once; then flags `0x1` / `0x8` clear and `0x2` raised; the next calc (`FUN_80062F98`) keys the notes off through `FUN_800638D8`, and the cursor is left alone |
| `4` | `0x801E0180`, clears bit 1 | `FUN_80026478` -> `FUN_80062880(id, 1, 1)` -> `FUN_800628F0` | **replay**: `FUN_800628F0` resets the read cursor to the sequence start for every mode, then mode `1` raises the play flag |

So no script word resumes a track mid-phrase: the re-attach plays it again
from its first event, at the header's tempo. A stopped sequence is rewound
whole, so the lead-in ahead of the score's first tempo event runs at the
header's placeholder tempo as it does on a first start: an inn stay's
closing sub-op replays `retock`'s `2015` on vsync `356` and its first chord
keys on `372`, the sixteen vsyncs a fresh start takes
([walk film](../tooling/walk-film.md#the-musics-columns), `inn_stay`). The
engine's `Sequencer::restart` puts the tempo back with the cursor; left on
the body's tempo the chord came `51` vsyncs in, on both hosts. The engine's `BgmDirector::pause` (sub-ops `2` and `3`)
closes the sequencer gate, which keys off the attached sequencer's notes and
holds the playhead, and `BgmDirector::resume` (sub-op `4`) rewinds before it
reopens (`AudioOut::rewind_sequencer`, and the browser twin). The held
playhead is never heard through a script word - every way out of the pause
either replays from the top or replaces the track. A gate that only stopped
the clock held whatever was sounding for as long as it stayed shut - the
title theme's last note sustaining under the whole attract movie. `see
ghidra/scripts/funcs/800266e0.txt`, `80064370.txt`, `800641ec.txt`,
`8006282c.txt`, `8006275c.txt`, `80062880.txt`, `800628f0.txt`,
`80062f98.txt`.

The replay also re-applies the audio level. `FUN_80026478` sets the slot's
volume to `0` before it plays and to `_DAT_8007B910 >> 1` after
(`FUN_8002657C` at `0x800264D4` and `0x80026504`, an `SsSeqSetVol` behind a
cached-value test), so a score a [timed release](#the-timed-release-is-a-scheduled-bgm-pause)
faded and stopped comes back at full volume; the replay leaves a running slide's
flag alone (`FUN_800628F0` clears `0x200` and `0x4` only). `BgmDirector::resume`
sets the sequencer's volume to the ducked level after the rewind. `bylon`
`P2[13]`, Master Zopu's dinner talk, is the case that needs it: it fades the score
(`5 (200)`) under "I will tell everyone", replays it with `2 · 4` when the hall
cheers, and fades it for good after the meal (`5 (200)` at `+0x1377`). A replay
that kept the faded volume ran silent from the cheer to the scene change
(disc-gated `engine-session/tests/bylon_dinner_disc.rs`).

Sub-op `3` is the pause and `4` the replay; the legacy labels have them the
other way round, and routing by those labels silences the score where retail
brings it back. The battle and minigame restores that stop the score when no
field track was playing raise the engine's own word,
`BGM_SUB_OP_ENGINE_STOP`, which retail's bounds test would dispatch nowhere.

### Movies and the score

Retail's movie path never touches the sequencer. Master mode `0x1A`'s entry
`FUN_80025FB4`, the dispatch `FUN_801CEA3C`, the play loop `FUN_801CF098` and
the main loop's mode-change arm (`FUN_80015E90` at `0x800161B8..0x80016200`,
with the pass `FUN_80016230` it calls) issue no BGM-slot call and no `SsSeq*`
call; the play loop's only sound calls open and close the SPU CD input
(`FUN_800643C4`, `FUN_80062A0C`). The sequencer is clocked from the
root-counter callback (the word at `0x8007A910` names `FUN_80062F98`), not
from the main loop. So **a movie inherits whatever state the script left**:
each of the nine `0x4C 0xE2` movie triggers is preceded by its own op-`0x35`
words - a pause, a commit, a flag set, or nothing.

**A running score plays on under the movie** (`capture`). The probe
`scripts/pcsx-redux/autorun_movie_bgm_audibility.lua` makes the trigger op's
two stores (`sh fmv_id -> 0x8007BA78`, `sh 0x1A -> 0x8007B83C`, handler
`0x801E30E4..0x801E3104` in PROT 0897) from a field state whose score is
sounding and samples the SPU every ten vsyncs while the movie is on screen. A
sounding voice is one with a non-zero envelope level and a non-zero channel
volume.

| Scene (state) | Samples with a sounding voice | Samples with a fresh key-on (envelope `>= 0x7000`) | Master volume | SPUCNT |
|---|---|---|---|---|
| `town01`, `fmv_id 1` (`town01_field_card_boot`) | 81 of 84 | 79 of 84 | `0x3FFF` throughout | `0xC081` |
| `chitei2`, `fmv_id 3` (`chitei2_field_card_boot`) | 83 of 84 | 79 of 84 | `0x3FFF` throughout | `0xC081` |

The BGM id at `0x8007BAC8` stays the scene's own track throughout and the
screenshots beside the samples show movie frames: the sequencer keeps keying
notes and the SPU mixes them next to the CD input. The words these records run
first leave the score sounding - `town01` starts and commits a new track
(sub-ops 9, `0xA`) and sets flag bit 2 (sub-op 6); `deroa` and `chitei2` only
set bit 2, the flag the field initialiser reads to skip its BGM ramp and its
key-off of voices `0x10..0x17`.

**A stopped score stays silent under the movie** (`capture`):

| Run | Samples with a sounding voice, movie on | Before the movie |
|---|---|---|
| `town01`, sub-op 2 emulated, then `fmv_id 1` | 0 of 85 | voices `0..8` sounding until the call, none 10 vsyncs after |
| `town01`, `fmv_id 1`, same core, no call (control) | 74 of 85 | score voices sounding |
| `garmel`, organic, `fmv_id 2` | 0 of 90 | no score voice; only voices `0x13` / `0x14` (and briefly `0x16` / `0x17`) |

- **Sub-op 2** (`taiku`'s one word before its trigger) is the arm at
  `0x801E0138`: it raises `_DAT_8007B750` bit 1 and calls `FUN_800266E0` on
  the slot `0x8007052C`, whose `FUN_80064370` stops the sequence. The probe
  issues the same flag store and call from the field tick (`LEGAIA_CALL`,
  `LEGAIA_FLAGS_OR`), then the trigger's two stores. It runs on the
  interpreter core, where neither run nor control draws a movie frame within
  840 vsyncs, so the pair differs only in the call.
- **`garmel`** plays its own trigger record from `chapter2_garmel_post_zeto`
  (`LEGAIA_MASH_EVERY=30`; mode `0x1A` at vsync 2619, `fmv_id 2`). The score is
  already stopped in that state (`_DAT_8007B750` bit 1 set, track id `2043`);
  what sounds in the field are voices in the `0x10..0x17` band, which end
  before the switch. Its sub-op 7 (arm `0x801E01DC`) makes no sequencer call:
  it stores the operand, or `-1` for `0xFF`, to `_DAT_8007B880`. The field
  initialiser `FUN_801D6704` reads that word at `0x801D6B48` and, when it is
  not negative and a track is attached, calls `FUN_80062004` with `0xB4` - a
  level ramp on the next scene's entry.

`town0d` and `jouine` are not captured (`inference` from their script words).
`town0d`'s Songi record `P2[31]` runs `9` (`2034`), `5` (`120`), `0xA`, then a
long scene before `fmv_id 6`; `jouine`'s post-Cort record `P2[16]` runs `9`
(`2040`), `0xA`, `5` (`60`), then `9` (`2069`), a 60-frame wait, `0xA`, a
20-frame wait and `fmv_id 8`. In both the last word before the trigger is a
commit that attaches a fresh track (the commit releases the one before it, or
[the timed release](#the-timed-release-is-a-scheduled-bgm-pause) does first),
the `town01` shape measured sounding above, so both movies play over the score.

**The title attract is the exception.** The attract underflow arm of the title
tick releases the slot - `FUN_800266E0` + `FUN_80026520` at `0x801DDD7C` /
`0x801DDD84`, behind the entry word `_DAT_8007BB00 != 0`, which the boot image
always raises - and the return runs `CARD INIT` (`FUN_8002574C`), which streams
the title theme again (raw TOC `0x41F` into category 1,
`0x800258CC..0x80025934`) and re-attaches the slot (`0x80025948`). The theme
restarts from its first beat. The load route's `LaunchFade` arm releases the
slot the same way (`0x801DFB74`) before master mode 2 brings the field up.

**Port.** Both hosts decode a movie's XA onto the mixer the BGM plays through,
so the layering is one engine-side policy
(`legaia_engine_system::movie::movie_audio::MovieScore`) the native window and the
browser page both consult:

- The attract stops the score when it is armed and restarts the title theme
  when it ends, played or not - the retail release and `CARD INIT` pair.
- A cutscene movie leaves the score alone, as retail does
  (`MovieScore::new`). The ducking policy (`MovieScore::ducking`) is the
  enhancement: a movie that stages an XA track ducks the score by closing the
  sequencer gate, but only if the gate is open. A track the script already
  paused is not claimed, so the movie's end does not reopen it.
- A movie with no audio track (an extracted-root boot, a cut slot, a page
  that never installed it) touches nothing.
- Every way a movie ends - played out, skipped, never installed, dropped -
  runs the same end, which reopens the gate only if this movie closed it.

The gate is the directors' only pause latch on both hosts, so the duck and
the op-`0x35` pause arms read and write one bit.

### Entry-script pauses and free-roam picker staging

A scene's entry script can start its track and immediately pause it for a
story moment: town01's `P1[0]` starts global id 2016 then, while system flag
`0x225` is clear, issues a sub-op 2 stop (`+0x5D..+0x91` of the record) -
the opening's silent dawn, repaired by the opening cutscene records' own
sub-op 9 restarts (`35 E7 07 09`, `35 E0 07 09` + sub-`0xA` commits in the
same MAN). The retail s3 free-roam capture confirms both halves: flag `0x225`
still clear, pause bit `_DAT_8007B750` bit 1 clear.

A scene-picker / `--scene` entry runs the entry script with none of that
choreography behind it, so the authored pause would park the BGM forever
("the music dies a second into the scene"). The engine's free-roam staging
(`World::seed_free_roam_story_baseline`) drops a sub-op 2 issued inside the
scene-entry window on picker entries only; the new-game chain keeps the
authored pause. The same staging seeds story-twin scenery flags (e.g.
`town0c`'s blown gate). Disc pins: `engine-scene-host/tests/free_roam_staging_disc.rs`.

A twin's flags pick its **track** too. `town0b` (Rim Elm under attack) is
reached only through `MV2.STR`'s hand-off, after `town01`'s attack timeline
(`P2[25]`) raised `0x147` and left `0x141` clear. Its entry script opens on
the Rim Elm theme (`35 E0 07 01`, 2016) and then, on exactly that pair,
takes the attack arm (`P1[0]` `+0xF3`): the attack theme `35 DA 07 01`
(2010) over the subtractive night grade `34 01 30 30 00 14`. Every retail
`town0b` state holds `0x8007BAC8 = 2010`; a picker entry with neither flag
staged takes the other arm and plays 2016, so the staging seeds `0x147`.

#### The cold scene-entry sequence, and what each missing step sounds like

Anything that drops the engine into a scene from cold - both playable hosts
and every headless driver - owes the same three steps in order, because each
one is separately load-bearing for whether music sounds:

| Step | Kernel | Skipping it |
|---|---|---|
| 1. Free-roam story staging | `World::seed_free_roam_story_baseline` | The entry script's authored pause parks the track: a sequencer attaches on the first frame and its playhead never leaves tick 0. |
| 2. Live field entry | `BootSession::enter_field_live` (browser: the same pair in `runtime.rs`) | `load_scene` alone installs no field record, so the field VM steps nothing and op `0x35` never executes. |
| 3. Global-pool start hook | `BgmDirector::start_owned_vab` | Every real music cue is a global id, so a director that leaves this on the trait's no-op default plays nothing while looking fully wired. |

```mermaid
sequenceDiagram
    participant H as Host or headless driver
    participant W as World + field VM
    participant R as SceneHost router
    participant D as BGM director
    participant M as Mixer, SPU + Sequencer
    H->>W: 1. seed_free_roam_story_baseline
    H->>W: 2. enter_field_live, installs the field record
    W->>W: entry script runs op 0x35 sub-op 1, global id
    W->>R: FieldEvent Bgm
    R->>D: 3. start_owned_vab with the music_01 entry bytes
    D->>M: upload the entry's VAB, attach its Sequencer
```

All three failures read identically from outside - silence - which is why a
driver missing any one of them reports as "the engine starts no BGM on scene
entry".

**Battle↔Field swap.** The port reuses the same dispatch: `World::set_battle_bgm`
configures a battle track id, the live gameplay loop queues an ordinary
`FieldEvent::Bgm{sub_op: 1}` start for it at the intro's end (`swap_to_battle_bgm`)
and resumes the stashed field track on battle end (`restore_field_bgm`). Both
transitions run through the host's `AudioDirector` `start_inner` path - no
separate battle-audio code path. The battle id resolves like any op-`0x35` id
(`music_bank_entry_bytes` → `start_owned_vab`). The shipped default is the
global id `2026` (`music_labels::BATTLE_THEME_1_BGM_ID`, retail's
`battle_id == 0` bundle `0x36F` = extraction 877 = sound-test #26), installed
by `LiveLoopOpts::playable()` so both hosts swap without per-scene
configuration.

#### The battle sound set picks the fight's track

Which track a fight plays is the field script's choice, not the formation's.
Op `0x35` sub-op `7` stores `_DAT_8007B880` - its operand as a signed
halfword, or `-1` when the operand's high byte is `0xFF` (`lbu v1,0x1(s6)`
over the little-endian halfword, `0x801E01DC..0x801E0208`; the shipped
operands are `0..=8` and `0xFFFF`) - and the scene map-init
`FUN_8003AEB0` zeroes it on every entry (`0x8003B4F8`). The battle intro
`FUN_801CF5BC` reads it: phase 2 loads battle bundle `0x36F + N` for `N >= 0`
(`0x370` for `N = 0` when `DAT_8007B64B` is set) and nothing for `-1`, and the
completion arm stops the field voice and starts the battle sequence only for
`N >= 0`. So a `-1` fight - Gaza on `korb3`, the first Nivora duel - plays
through on the boss theme the event started with sub-op `9` just before, and
the track word `0x8007BAC8` names that theme for the whole fight. The arm also
zeroes the set after the fight whose first monster is `0xA6`.

Each bundle of the battle bank (extraction `877 + N`) carries a byte-identical
copy of one `music_01` score: `0..9` = `2026`, `2027`, `2028`, `2030`, `2032`,
`2031`, `2051`, `2067`, `2061`, `2075` (`music_labels::BATTLE_BANK_BGM_IDS`,
pinned by `engine-scene-host/tests/battle_bank_bgm_disc.rs`); the evolved-Cort fight
selects `8`. `World::swap_to_battle_bgm` follows the set: no swap and no stash
for `-1`, the bank's track for `N > 0`, the configured theme for `0`.

A direct entry into a scripted row (`play-window --battle <row>`, the retail
comparison corpus's battle seed) runs the fight without the record that
picks its music, so it replays the record's op-`0x35` words through the
field VM's own handler (`World::replay_scripted_battle_score`): the last
track start before the record's `3E FF <row>` with the control words after
it, then the last sound-set selection
(`man_field_scripts::walk_battle_entry_scores`). The Gaza, first-Nivora and
evolved-Cort fights then play their event's theme instead of the scene
entry's track and the default battle theme.

<a id="the-battle-music-timeline"></a>
#### The battle music timeline

`autorun_battle_harvest.lua` with `LEGAIA_AUDIO_LOG=1` logs both sound sources per
vsync through a walked fight. `teien_field_run` into a set-`0` fight, from the
mode-`8` store (`T`) and from the fight's end (`E`, mode `2`):

| Vsync | Retail | Cause |
|---|---|---|
| `T` | mode `8`, the field sequence plays | `FUN_801DA51C`'s hand-off |
| `T + 3` | field sequence stopped (flag `0x2`, then `0x20`), volume `0`: its notes cut, their release unheard | the intro init `FUN_801CE8CC`: `FUN_80026740(0x8007052C)` under `_DAT_8007B880 == 0` (`0x801CEB58..0x801CEB70`) |
| `T + 7` | three cue voices: the battle-start sound | phase 0's ring store |
| `T + 80` | the field's last envelopes reach `0` | |
| `T + 139` | mode `0x14`, source 5 attached and playing | the completion arm: `FUN_8001E54C(5, ..)` + `FUN_80026478(0x8007056C)` (`0x801CF91C..0x801CF930`) |
| `E` | mode `2`, the battle sequence plays on | |
| `E + 121` | it ramps down one step a vsync, over `129` vsyncs | the field init's `FUN_80062004(.., 0xB4)` on the battle source, while the map reads |
| `E + 251` | the field source plays from its head | the init's poller |
| `E + 306` | mode `3`, the first field frame | |

The spin is therefore the cue alone, for over two seconds, and the theme arrives with
the fight. Phase 2 only reads the bundle: its `FUN_800567A8` is the debug print of
`battle bgm %d`. Port: `World::silence_field_audio_for_intro` keys off the track
(sub-op `3`, set `0` only) and voices `0x10..0x17` on the third tick of the held mode-`8`
window, `T + 3` (the init's key-offs precede its display capture, which fills the rest of
the window; a walked roll stores mode `8` a game frame after it rolls, as a scripted fight's op `3E` does, so the window opens a frame step
after the roll, [cutscene](cutscene.md#the-mode-8-window)), and queues the sustained teardown of the init's own mode init `FUN_8001DCF8(0xA)`
(`jal` at `0x801CE974`, ahead of the voice loop), and
`World::enter_battle_from_formation` attaches, both hosts through
`route_bgm_events`. A set above `0` leaves the field track alone until the attach, and
`-1` plays it through.

The session test `parity/tests/battle_music_timeline_disc.rs` reads the same order on a
forced fight: the key-off on the window's third tick, the start on the battle's, `138`
ticks after the encounter, where retail attaches at `T + 139`.

#### The return closes the battle score before the field's track loads

The field init reads the battle-return word `_DAT_8007B8B8 == 2`
([`battle-round-loop.md`](battle-round-loop.md#a-battle-left-before-its-exit)) and takes
a branch of its own (`0x801D6B30..0x801D6B80`): with the battle sound set at or above
`0` and the battle source `0x8007056C` open, it ramps that source's sequence to silence,
`FUN_80062004(seq, .., 0xB4)`. The field-source ramp and close
(`0x801D6A5C`) and the cue-voice mutes (`0x801D6BA0`) are skipped on that word. The
init then forces the loaded index to `-100` (`0x801D70D4`) and drives the poller to
completion with no `VSync` (`0x801D72D4..0x801D7320`); its stage 4 closes the battle
source and the field's track loads from its head. The MAN installer `FUN_8003AEB0`
runs the entry script's first slice inside that window, so a start the entry script
issues on the return loads with the field too. Nothing of the battle score sounds
under the field track's head, and the first field frame comes `55` vsyncs into it.

The engine's load is instant, so the `250` vsyncs of battle theme over the loading
screen collapse. The return takes the field close a door takes, in the same order:
`World::restore_field_bgm` queues `BGM_SUB_OP_ENGINE_FIELD_CLOSE` ahead of the
field track's start, so the battle score fades over `30` ms and is cut before the
start replays, and the post-battle re-run of the entry script opens the init's
window (`World::open_battle_return_field_init`), so its starts load at once. Before,
the score was keyed off under the field track's first notes, and the re-run's starts
took the mid-scene walk ([above](#the-swap-takes-a-settle-and-a-read)): after every
fight the field played without its music for `66` frames. Pinned by
`engine-session/tests/battle_return_audio_disc.rs` (a `teien` fight: battle voices gone
by the second frame, the field track on the second).

With an instant load the port does not play the `0xB4` ramp at its retail length. Retail runs it, and the
field track's first `55` vsyncs, over a loading screen: the player never hears the
fade with the field in view, and hears the field's music from the field's first frame.
Played over the engine's instant return, the ramp would either sound the battle score
over the field for two seconds and start the field's music that late, or lay the two
scores over each other, which retail never does. The compressed close keeps both
things the player hears: the battle score ends in a fade, and the field's track is
at its head when the field appears.

<a id="a-held-return-keeps-the-inits-clock"></a>
**A held return keeps the init's clock.** In the retail-faithful mode the return holds the frame for
the init's reads, and there the score has retail's three stretches. It plays on at full while the overlay
and the scene's main entry read; the ramp starts behind that entry's descriptor walk (`0x801D6B7C`, past
`FUN_80020224` at `0x801D6B0C` and ahead of the pack at `0x801D6C18`), so the pack, the sound restore and
the poller's two reads are what is left of the load when it does (`mode_entry_init::battle_return_ramp_left_vsyncs`);
and the source closes as the field's track attaches, a side-band read ahead of the first field frame. The
host keeps the return's close and start back from the director until then (`SceneHost::step_battle_return_bgm`,
`World::take_battle_return_bgm`). Handed over on the load's first tick instead, the battle score is cut there
and the field's track plays through five seconds of black. Counted back from the first field frame, `teien` ramps at `185`
and attaches at `55`, and the port reads the same within two
(`battle_return_audio_disc.rs`, `a_held_return_fades_the_battle_score_under_the_load`).

The recordings of [real retail PCM](#real-retail-pcm) hold the same return, and the
[`mix` channel](#the-mix-channel) scores it: `noa_levelup_fight_pre` plays on with no input through its
last blow, the results and the load, and mednafen's score ramps down from `16.7` s to silence at `19.3` s with
the field's track opening at `19.35` s. The engine's own mix of the seeded fight stands within `0.1` s of it
throughout, and `rim_elm_gimard_seru_capture_after`'s field opens within `0.1` s as well, because the load is priced on the
drive that recorded it ([a return on a seeking drive](cutscene.md#a-return-on-a-seeking-drive)). On PCSX-Redux's drive
the same return runs `0.9` s short: the ramp opens half a second early and the track `0.85` s.

The load's length is the scene's, so the offsets move and the order does not. From
`rim_elm_gimard_victory` (`town0b`, a scripted fight on the scene-local `1000`), with `E` the
mode-`2` store: the battle score plays at `107` through the results hold, its ramp starts at
`E + 151` and reaches `1` at `E + 258`, the poller forces `-100` at `E + 297`, the battle sequence
closes and the field track plays from its head at `E + 368`, and the first field frame is `E + 424`.
No cue keys between the results frame and the field.

<a id="the-game-over-keeps-the-battle-score-through-the-load"></a>
**The game over keeps the battle score through the load.** From
`battle_jou_party_wipe_results_retail` (`autorun_audio_timeline.lua`, no input), with `E` the
mode-`2` store: the battle score plays at `107` through the loss's hold and on into the field init,
whose `0xB4` ramp starts at `E + 167` and steps one unit a vsync; mode `0x16` is stored at `E + 169`,
the CARD init closes both sources at `E + 244` with the score at `31`, nothing sounds for `128`
vsyncs, and the title theme starts from its head at mode `0x17`, `E + 373`, at `0` and then `107`.
The port holds the black for the reads' length in the retail-faithful mode
(`mode_entry_init::party_wipe_hold_vsyncs`) and runs the same sound inside it
(`mode_entry_init::party_wipe_audio_step`, from `BootSession::step_party_wipe_hold` on both hosts): the ramp
two vsyncs ahead of mode `0x16`, the close `75` vsyncs into it with the score at `30`, the silence, and the
title theme `45` vsyncs ahead of the title's wash. The wipe arm's own stop (`FUN_800266E0(0x8007052C)` at
`0x8003B5EC`) is the field source's, so it silences a fight that kept the field's score and leaves a battle
source playing. With instant loads the hold is one frame, and the battle score stops as it resolves.

**A fight on the park word ends the music.** The return loads what the track word
names, and the word `0x1000` names nothing. `retockin`'s word is the park, the door
from `retock` having kept `2014` behind sub-op 6, and a capture from
`battle_retockin_skull_knight_strike` reads the field source stopped by the intro, the
battle sequence ramped to volume `1` by the init, and no load: both are silent from the
fight's end until a scene starts a track. That fight was rolled by the harvester's
region write, so the capture pins the law and not a route a player walks. Port: `World::restore_field_bgm` restores the
word and stops the director rather than leaving the battle theme attached.

A row is not owned by its record. `teien`'s row `0` is the Berserker fight its
`P2[1]` stages, and it is also a row a random roll can land on: the
`teien_berserker_*` states rolled it, so nothing ran the record, the track word
holds the field's `2054` and the fight plays the default bundle's `2027`. The
record opens by raising `0x1C8`, which those states hold lowered. The comparison
seed therefore replays the words only when every flag the record raises on the
way to its entry op is up (`World::scripted_battle_record_ran`).

A record that starts no track before its entry op fights under the word of
the arm that spawned it. `nilboa`'s second and third Delilas duels are entered
by the records the entry script spawns on the return from the duel before
(`P2[22]` behind marker `0x477`, `P2[23]` behind `0x478`), and the entry's
install slice parks the track on `4096` under the same marker. The replay
therefore opens those rows' words with the start the spawner runs under the
flag that guards the spawn (`man_field_scripts::spawn_flag_arm_words`), then
the record's own sound set: `-1` for the Lu duel, `4` for the Gi duel.

**Track changes are hard cuts.** Retail BGM changes cut (or run a short
`SsSeqSetVol` ramp), so `start_inner` calls `AudioOut::swap_bgm` when a track
is already playing: it closes the outgoing sequencer and installs the new one
to tick from its first event that same instant. The close is retail's source
close `FUN_80026520`: the stop `FUN_80064370` keys the notes off, then
`SsSeqClose` `FUN_80061D18` opens with the sequence-volume walk at level `0`
(`FUN_80067E9C(slot, 0, 0)`, `0x80061D38`), so every voice the sequence owns,
a release tail included, is at `(0, 0)` by the next flush. The outgoing score's
tails do not ring under the next track (`Sequencer::close`; a detach and every
other track replacement close the same way, where a bare stop, `FUN_800266E0`,
only keys off).

**A tail still releasing at the next attach sounds again.** The close leaves
each voice record's owner halfword (`+0x10`) as it stands, and `SsSeqOpen`
(`FUN_80062340`) gives the incoming score the first free slot, the one just
closed, so the old notes' records carry the new sequence's owner key. The
re-attach `FUN_80026478` sets the sequence volume (`FUN_8002657C`), and that
walk (`FUN_80067E9C`) matches records by owner alone: it rebuilds each one from
its velocity, its keyed pan and its program and tone, read through the bank now
open on the record's VAB id, the new song's. A CC7 or CC10 of the new score on
the same program moves it too (`FUN_8006861C`). The swap poller's CD read and
settle put about `60` vsyncs between the close and the attach, which most
releases do not outlast; a slow one does. A retail run from
`retock_field_card_boot` that pokes track `2020` and then `2001` into the track
word ([`autorun_bgm_swap_voices.lua`](../../scripts/pcsx-redux/autorun_bgm_swap_voices.lua), the latency probe's store with the voice records logged)
shows two of `2020`'s notes (program `0`, keys `60` / `61`) cut to `(0, 0)` by
the close, their envelopes near `27000` at the attach `61` vsyncs later, at
`2150` a side three vsyncs on and audible for about `80` more vsyncs; the same
poke from `2015` leaves no envelope above zero by the attach. Grade `capture`.
The port hands a closed sequence's records to the next one installed
(`Sequencer::tail_records`, `Sequencer::adopt_tail_records`), whose first flush
runs the walk; a switch fade's cut leaves none.
Only a click-guard fade-in on the SPU master (a couple of frames) softens the
onset. `AudioOut::crossfade_to`, a symmetric fade-out-then-swap, remains for
callers that want one; BGM transitions do not use it, because it holds the
incoming intro near-silent for its first half-second.

### The timed release is a scheduled BGM pause

Op `0x35` sub-op `5` arms a deadline in vsyncs (`FUN_800267A8(0, operand)` at
`0x801E01B4`); the frame-begin driver's tick `FUN_800267FC` counts it down.
What the expiry does is read off its own arm: the record it releases is the
field-BGM slot `0x8007052C` (`addiu s0,v0,0x52c` at `0x80026828`), and the
arm is `FUN_800266E0`'s body inline - behind the same `_DAT_8007B868` gate,
`FUN_8002657C(0, slot)`, `FUN_80064370(slot[+0xA])`, then
`DAT_8007B708 = 0` (`0x80026834..0x8002686C`; see
`ghidra/scripts/funcs/800267fc.txt`). `FUN_800266E0` is sub-op `2`'s primitive,
so the expiry is the stop sub-op `2` issues, scheduled in advance. The port surfaces it
as exactly that: `World::tick` pushes a sub-op `2` BGM event on the expiry
frame, and `SceneHost::route_bgm_events` hands it to either host's director.
The raw expiry flag (`World::take_pending_sound_release`) stays for the mode
seat's own reader.

The deadline is in vsyncs. `FUN_800267FC` runs once a game frame, from the
frame-begin driver `FUN_8001698C` (`0x800169FC`), and adds that frame's step
`DAT_1F800393` to the elapsed count (`0x80026878..0x80026888`); it expires on
the first frame whose count is past the deadline. A field init runs no frame,
so a release armed before a door holds its count across the load.
[`autorun_audio_timeline.lua`](../../scripts/pcsx-redux/autorun_audio_timeline.lua)
off `s1_newgame_field` reads it on the opening: `opstati`'s closing record arms
`5 (90)` as it changes scene, the count climbs `2` a frame to `72` before the
init, holds there through `opurud`'s load, and expires in `opurud` at `91`,
after the fade has left `2063` at volume `16` and before `opurud`'s `2064`
commit. From `nilboa_delilas_family_pose`, inside `P2[7]`'s `9 (2028) · 5 (60) · 0xA`,
the count reads `24` and climbs one a vsync to `62`, where the release stops
`2032` (`39` vsyncs on); the commit follows `165` vsyncs later. The expiry
test is made on a frame begin only, so a release fires on a frame boundary:
at frames of 4 a deadline of `60` fires 68 vsyncs past the arm frame's begin
(`kor5` `P2[5]`'s closing fade opens on vsync `2307` and its source stops on
`2375`), and the inn's `90` stops its score on the frame the step-4 hold reaches
it. In the field and on the world map the world services the release on the
ticks that open a game frame, crediting that frame's step; elsewhere (the
in-field menu's CARD mode, outside the master driver) it counts one a tick. A
count that took the step on every tick would expire a field release at half
its deadline and an overworld one at a third; one that counted a vsync at a
time ran every release on a step above 1 up to two frames early.
Pinned by `engine-scene-host/tests/opening_audio_timeline_disc.rs`.

The arm half also starts the fade the stop finishes: `FUN_800267A8` hands the
slot's sequence handle (`lh 0x536` = slot `+0xA`), the audio level
`_DAT_8007B910` halved (`sll 15` / `sra 16`) and `deadline | 1` to
`FUN_80062004` (`0x800267E4`), the `SsSeqSetVol`-ramp shim. So sub-op `5`
fades the slot's occupant over the deadline and then stops it.

The ramp is a libsnd decrescendo. `FUN_80061EDC` clamps the amount to the
sequence's live volume (`0x80061F3C..0x80061F5C`), arms the slide through
`FUN_8006206C` and raises flag `0x20`; the installer stores the amount as the
slide's span and level counter and the tick count as its total and remaining
count, and picks the rate by which is larger: one unit every
`ticks / amount` calcs, or `amount / ticks` units a calc. Every vsync's
`SsSeqCalc` then runs the descending slide `FUN_8006352C`, whose each move is a
sequence-volume set that re-volumes the held notes. At the cold level the
amount is `107`, the whole volume, so a release of `60` (`61` ticks) takes the
score down one unit a vsync and the expiry cuts it under `50`; a release of `106`
or more steps one unit every one or more vsyncs and reaches `1`, the slide's
last unit being the level counter's zero, which moves nothing. The retail
state `nilboa_delilas_family_pose`, inside `nilboa` `P2[7]`'s `9 (2028) · 5
(60) · 0xA`, holds `2032` at `83` with flag `0x20` up: twenty-four calcs in.

The port runs the same slide on the sequencer's own record
(`legaia_engine_audio::seq_calc::set_decrescendo`, ticked by
`Sequencer::tick_vol_slide` at each flush behind the pump): the field VM's
sub-op `5` reaches the director as `BgmDirector::timed_release_fade`, with the
live level halved and the deadline's low bit raised
(`scene_host::timed_release_fade_args`), on the field-BGM source only (the
ending theme on source `10` is not the slot the arm names). The installer and
the setter are checked against retail in `retail-exec/tests/seq_calc.rs`.

Which track that is depends on the swap window. A cutscene's commonest
music change is `9 · 5 · 0xA`: sub-op `9` raises sound-flag bit 0, the poller
keeps the **outgoing** track in the slot until the `0xA` commit
([above](#the-track-swap-handshake-fun_800243f0--op-0x35-sub-op-0xa)), and
the release fades that outgoing score out while the new one loads. 204 of the
disc's 205 sub-op `9` starts are committed later in their own record, and 91
of those run a sub-op `5` before the commit
(`engine-scene-host/tests/bgm_swap_commit_disc.rs`; the one exception is
`bubu1`'s `2057`). The port holds the selected track until the commit the same
way, so an expiry inside the window releases the outgoing track and the commit
then starts the new one.

Three calls disarm a release before it expires, each with `sw zero,0x808(gp)`:
the slot's stop `FUN_800266E0` (`0x800266F4`, ahead of its active test) and
re-attach `FUN_80026478` (`0x800264A0`). So the commit, the stop (sub-op `2`),
the replay (sub-op `4`), a mid-scene start's stage-2 teardown and stage-6
attach, the field init's close and a fight's attach of the battle source
(`0x801CF930`, sound set `0` and up) each end it; a set of `-1` attaches
nothing, and the release counts on through the fight. A `9 · 5 · 0xA` committed
before its deadline never stops the track the commit brings in, and a release
armed right after a commit (`jouine`'s `P2[16]`, `9 (2040) · 0xA · 5 (60)`) is
disarmed by `2040`'s attach two frames on (`inference` from the script words:
not captured). Behind sub-op 6 there is no close, and a release armed before
the door counts on in the next scene, as `opstati`'s does. The port's
`World::disarm_sound_release` sits at each of those calls.

### Sub-op 8 replays an empty record

Op `0x35` sub-op `8` is `FUN_80019898`, and it does not touch the field-BGM
slot. It hands the sound-source record at `0x8007057C` to `FUN_80026478`, which
- behind `_DAT_8007B438 == 0`, the dual-mode word and the record's `+8` active
halfword - replays the record's sequence once (`FUN_80062880(id, 1, 1)`, the
`SsSeqPlay` shape), raises `DAT_8007B708` and applies `_DAT_8007B910 >> 1` as
its level; `FUN_80019898` then sets that sequence's volume to
`(DAT_8007B6EC << 15) >> 16` through `FUN_80064890`
(see `ghidra/scripts/funcs/80019898.txt`, `80026478.txt`).

The record is a sibling of the field-BGM record `0x8007052C`: across the
mednafen state library (98 states) its `+0xA` sequence id is always the other
of the two ids `{1, 2}` the field-BGM record is not holding, and in 97 of the
98 the libsnd channel record that id names (`*(0x801CD2C0 + id * 4)`) carries
no stream - its start pointer is below RAM. The 98th has the record's `+8`
clear, where `FUN_80026478` returns before replaying anything. A five-form and
`gp`-relative scan finds no static reference to the record beyond
`FUN_80019898` itself. So in every captured state the op replays nothing
audible, and `BgmDirector::reattach_volume`'s default no-op is the faithful
director behaviour. `DAT_8007B6EC` reads `215` (`0xD7`, the cold audio level)
in 90 of those states, not the `-1` a boot-table reading gives it. The op is
issued eleven times on the disc, each right before a `49 08` state resume and
mostly next to a sub-op `2` pause or a sub-op `0xA` commit.

### Global-pool BGM: the `music_01` bank

Every real music track on the disc lives in the **`music_01` bank**, not in scene-local
slots - scenes carry no SEQ of their own (see
[`reference/music-tracks.md`](../reference/music-tracks.md) for the sound-test join). A
global-pool id (`>= 2000`) is `2000 + slot`, and a bank entry is normally one
self-contained `[VAB][SEQ]` pair - a DATA_FIELD chunk stream whose type-`0` chunk is the
`pBAV` header part, whose type-`1` chunk carries the VAG bodies and whose type-`2` chunk
is the `pQES` score, in `(0, 1, 2)` or `(0, 2, 1)` order. Not every slot is one: of the
81, slot `72` carries a score and no bank, slots `76..=79` are one-sector placeholder
fills, and slot `80` is a bank with no score, so those six have no pair to play
(`engine-scene-host/tests/seq_chunk_walk_disc.rs`). The bank is **piecewise** in extraction
space (`988 + i` for index `i <= 67`, `990 + i` for `i >= 68`, a 2-entry gap at
`1056`/`1057`); `music_labels::prot_entry_for_bgm_id` owns that map. Playing one means
uploading **that entry's own VAB** into SPU RAM and driving the sequencer against it,
rather than the scene VAB the field path stages. Every owned-VAB staging
(`AudioDirector`, which both play hosts run, and the audio-trace director) splits the entry with `engine-system::chunk_install::owned_bank_offsets` - the
installer walk's type-0 bank and type-2 score - rather than hunting it for the two magics;
the disc-gated test pins that the two readings agree on every slot, including which six
have no pair.

The site's minigame pages take exactly this path per game (`crates/web-minigames/src/bgm.rs`): `render_music01_bgm` / `render_music01_loop` split the pair, `VabBank::upload` the VAB, and render through the from-scratch `Spu` + `Sequencer` - the same components the live `AudioDirector` uses. Minigame BGM sources are disc-pinned extraction constants (base-independent): the Baka Fighter init loads extraction 1043 (#55 `M112` "Sol disco fever"); the dance overlay loads extraction 1048/1054 (#60/#66, the Sol disco finals, mode-selected, see [`minigame-dance.md`](minigame-dance.md)); the slot machine and fishing/Muscle Dome start **no** track and inherit their host scene's op-`0x35` BGM. The `music01_bgm_render` WASM surface renders any bank slot for the dance's Sol-disco jukebox.

#### The ending theme: two entries on sound slot 10

One id does not play from a bank entry at all. The field initialiser `FUN_801D6704` (PROT 0897) special-cases `0x814` (`2068`, sound-test `#68` "Ending"), which `edteien` and `edbalden` start: while `_DAT_8007BAC8 == 0x814` and the one-shot latch `_DAT_8007B9B8` is clear (`0x801D71A0..0x801D7274`), it sets the latch, detaches and closes the BGM record `0x8007052C`, and stages the track on **sound slot 10** - the `0x80091508 + 10*12` table row and the `0x800705BC` sequence record:

1. `FUN_8001FC00(0x428, ..)` reads raw TOC `0x428` - extraction `1062`, one type-2 SEQ chunk (the "slot `72`" above that carries a score and no bank) - into the streaming buffer `*0x8007B85C`, and `FUN_8001E54C(10, ..)` installs it as slot 10's sequence.
2. `FUN_8001FC00(0x422, ..)` reads raw `0x422` - extraction `1056`, the gap's VAB-only bank (53 programs) - and the same walker opens its head as VAB `10` and sends the first part of the body. The body is larger than the `0x39800`-byte buffer and is a type-3 chunk, which ends the walk, so a second read in append mode and `FUN_8002630C(.., vab 10, 1, size)` send the rest. That split is the "two part".
3. `FUN_80026478(0x800705BC)` starts the sequence, and `_DAT_8007BA9C` takes `_DAT_8007BAB8`, so the ordinary resolver `FUN_800243F0` treats the track as loaded and never fetches it.

So the slot-10 load is not a sound-effect bank: it is the credits music. Raw `0x422` is also what the resolver's own law gives `2068` (`990 + 68`) - the instruments with no score - which is why the id needs the arm; `music_labels::prot_entry_for_bgm_id` sends `2068` there too, and the arm (`SceneHost::music_bank_entry_bytes` checks it first) is the only field path that id takes.

The mednafen ending states confirm the staging (`ending_banner_mask_closed`, `ending_vignette_fullscreen`, `ending_panel_corner` in `edteien`; `ending_vignette_biron` in `edbylon`): slot 10's sequence record is open (`+8 = 1`, VAB id `+0xC = 10`) while the BGM record is closed, its sequence buffer holds extraction `1062`'s SEQ chunk byte for byte, VAB 10's SPU base is slot 0's (`0x800917B0[10] == 0x1010`), and the sounding voices start inside the region that bank was sent to. Every program change in the score names a program only `1056` defines. The credits then run on the park sentinel `0x1000`, so the track keeps playing across the vignette scenes.

The engine composes the pair into one owned-VAB stream (`mode_entry_init::two_part_bgm_stream`, score first) whenever `SceneHost::music_bank_entry_bytes` is asked for `0x814`, so both play hosts stage it through the path above; `engine-scene-host/tests/credits_two_part_bgm_disc.rs` pins it. Where the bank lands is the next section.

#### Where the credits bank lands in SPU RAM

`FUN_8002630C` with `a3 = 0` opens a bank at its VAB id's fixed base (`jal
0x80068D34` with `a2 = 0x800917B0[vabid]`, `0x80026344..0x80026358`); with a
non-zero size it only sends more of the body (`0x80069230`). `FUN_800265E8`
seeds `0x800917B0[10]` with `0x1010`, slot 0's base (`sw v1,0x28(v0)` at
`0x80026668`). The ending arm opens the credits bank through the ordinary
walker as VAB 10 and sends the rest of its body with `FUN_8002630C(.., 10, 1,
size)` (`0x801D72A8`). So the bank is laid over the resident banks from
`0x1010` up; by its size (`0x631B0` bytes of bodies) it reaches `0x641C0`,
over the bases of slots 0, 1, 2 / 6 and 3 but short of slot 4 / 7's `0x65010`.
Nothing re-stages them inside the session: the latch `0x8007B9B8` keeps
`FUN_800243F0` off, and the only other store to it in a code image is a clear
in the debug menu overlay (PROT 0971, `0x801CE9B4`; `find-gp-relative-refs.py`
over SCUS and every PROT entry), so no BGM bank loads again in that session.

The play hosts split SPU RAM differently - a BGM region `0x1000..0x43000`
under a resident SFX region at the top - and the credits bank does not fit the
BGM region. Both hosts stage every track bank through one kernel,
`legaia_engine_audio::spu_layout::upload_owned_bank`, which places a bank that
does not fit the BGM region the way retail places VAB 10: from the BGM base
straight across the SFX region, reporting the eviction. While such a bank is
resident the hosts drop every resident SFX bank, so a cue is silent rather
than keyed against the credits samples, and the shared region does not refill.
The next track that fits hands the region back and the hosts re-stage slot 0
and the shared region through `spu_layout::upload_resident_sfx`, the same
kernel their boot staging uses - the port's version of the boot reload, for a
host that can leave the credits (a save load, a scene jump).
`engine-audio/tests/credits_bank_spu_layout_disc.rs` is the evidence: all 45
bodies upload (`0x1000..0x641B0`), the resident banks' bytes are overwritten,
and the re-staged banks land at the same addresses with the same bytes, the
menu cursor cue rendering as it did at boot. That test is the
evidence; the path has no listening check.

## SsAPI sequencer (`0x80061-0x80067` cluster)

Legaia statically links Sony's PsyQ **libsnd / SsAPI** sequencer for `.SEQ`-driven music. The cluster lives in SCUS at `0x80061B18..0x800681D8` and uses the standard SsAPI globals.

### Globals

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
| `_DAT_801CE208` | **16-word silent-history ring**: one word per recent flush frame, bit `v` set when voice `v`'s envelope read zero that frame. The release test ANDs words `0..=14` (`slti s1,0xf` at `0x80065CB0`, so word 15 is written and never read), and a voice set through all of them loses its held mark. Not a free/busy bitmap. |
| `_DAT_801CDB50` | Per-voice driver records (24 × stride `0x36`): `+0x02` allocation age, `+0x06` live envelope level, `+0x1A` note priority, `+0x1D` in-use marker. The state the allocation scan (`FUN_80066B00`) reads. |
| `_DAT_801CE362` | Chosen-voice halfword: the allocation scan's winner, consumed by `_SsVoKeyOnDirect` (`FUN_80065978`). |
| `_DAT_801CDB48 / _DAT_801CDB4A` | **Key-ON mask accumulator** (lo/hi 16 of the 24-voice key-on word). OR'd by the voice-alloc path, flushed to the SPU by `FUN_8006C048`, cleared at flush. Register-for-register the retail twin of `engine-audio`'s `Spu::key_on_mask`. |
| `_DAT_801CDB4C / _DAT_801CDB4E` | **Key-OFF mask accumulator** (lo/hi 16), set by the release sweep. Twin of `Spu::key_off_mask`. |
| `_DAT_801CE248 / _DAT_801CE24A` | Currently-sounding voice mask (lo/hi 16). |
| `_DAT_801CE2E8` | Pitch transpose base. |
| `_DAT_801CE334` | Program region table (stride `0x10`). |
| `_DAT_801CE344` | Sequence-active voice scan target. |
| `_DAT_8007A940` | 12-entry MIDI-key pitch table (used by `FUN_80066E50`). |
| `s_Can_t_Open_Sequence_data_any_mor_80015D34` | Error string emitted by `FUN_80062340` when the slot bitmap is full. |
| `s_This_is_not_SEQ_Data_*` / `s_This_is_an_old_SEQ_Data_Format_*` | Header-validation strings emitted by `FUN_80062410`. |

### Public SEQ API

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

### SEQ internals

| Function | Role |
|---|---|
| `FUN_80062410(seq_data)` | `_SsSeqInit` - validates `'S'`/`'p'` magic + version byte `0x01`, reads PPQN base (`0x393_8700` = 60 000 000), BPM, ticks-per-quarter from the SEQ header. |
| `FUN_80061C68(slot)` | `_SsSeqGetVar` - MIDI-style 7-bit-with-continuation varint decode for delta-time bytes; accumulates into `+0x88` running tick. |
| `FUN_80061EDC(slot, channel, vol, ...)` | `SsSeqSetVol` - calls `FUN_800683D8` to fetch `(vol_l, vol_r)`, clamps target ≥ requested, calls `FUN_8006206C` (slewer), sets bit `0x20`, clears bit `0x10` in `+0x98`. |
| `FUN_8006206C(...)` | `_SsSetSlideVolume` - ramp from→to over N ticks. Touches `+0x48/0x4A/0x9C/0xA0/0x4C`, signed-divide per-tick delta. Gated by flags `4 & 0x100` in `+0x98`. |
| `FUN_8006171C(vab, prog, ev)` | Per-program SEQ controller/meta dispatch - post-increments the program's stream cursor (`_DAT_801CD2C0[vab] + prog*0xB0`, deref `+0`), switches on the event byte `ev`, routes through the installed handler vector `_DAT_801CD238..248`, and falls to the varint decoder `FUN_80061C68` for value events, storing the result at `+0x90`. |

**The calc's lock.** `FUN_80062F98` opens on the word `0x801CD2B4`: set, the call returns at
its first branch (`0x80062FCC`), and that vsync's flush and score events are not run, nor made up
later. The one-shot cue key-on `FUN_80065034` holds the word while it allocates and stages
(`0x800650A4` to `0x80065288` / `0x80065388`), so a vblank that lands inside the ring drainer's
key-on costs the score a vsync ([settled](../reference/re-settled-threads/audio.md#does-the-scores-calc-run-once-a-vsync-across-a-summon)).
Which drains do is the frame's CPU time, to a few hblanks: mednafen loses two calcs over a Theeder
cast, PCSX-Redux none over the same cast from its pre-cast state. The port's calc never skips, as
PCSX-Redux's scale, the one the frame-cost model takes, measures.

**Per-frame tick call graph.** The concrete chain behind the prose "hand the
payload to `FUN_80062340` for playback": `FUN_80062F98` (per-slot fan-out) →
`FUN_8006320C` / `FUN_8006352C` (the **volume-slide ticks** over
`_DAT_801CD2C0[slot]` - see below) → `FUN_80067E9C` (the sequence-volume set, [below](#a-sequence-volume-change-re-volumes-the-held-notes)) →
`FUN_80066308` (note-trigger dispatch; `×0x81` velocity scale, per-slot status
`_DAT_801CE34x`) → `FUN_80066B00` (voice-allocation scan) → `FUN_80065978`
(`_SsVoKeyOnDirect`), with `FUN_80065BAC` / `FUN_800675C8` (the voice flush /
release sweep below) carrying the result to the SPU. The SEQ-stream cursor
advances through `FUN_80063CEC` (calls the varint decoder `FUN_80061C68`, steps
`_DAT_801CD220..230`). The per-`+0x98`-flag-bit map of everything `FUN_80062F98`
fans out to is tabulated once, in
[`reference/functions/audio.md`](../reference/functions/audio.md); this page
carries the handlers that need more than a table row.

**The volume-slide pair.** `FUN_8006320C` and `FUN_8006352C` are the
**ascending** and **descending** halves of one slide, not note or expression
handlers. Three things identify them together. They read exactly the field set
their installer `FUN_8006206C` (`_SsSetSlideVolume`) writes - `+0x48` / `+0x4A` /
`+0x4C` / `+0x9C` / `+0xA0`. They fetch `(vol_l, vol_r)` through `FUN_800683D8`,
the same helper `SsSeqSetVol` uses. And their arithmetic mirrors: `FUN_8006320C`
adds the step and bumps both sides (`addu` at `0x8006331C`, `addiu …,1` at
`0x8006332C` / `0x80063340`), `FUN_8006352C` subtracts it and lowers both
(`subu` at `0x8006363C`, `addiu …,-1` at `0x8006368C` / `0x80063698`).

### The calc tier's two shared conventions

Everything `SsSeqCalc` fans out to is ported across two modules: the envelope
kernels as `legaia_engine_audio::seq_calc`, and everything that reads a stream
byte - the start / stop arms, the delta-time pump and the event decoder - as
`legaia_engine_audio::seq_events`. [`Sequencer`](#engine-audio-model---sequencer-port)
remains the engine's playback replacement for the tier; these kernels are the
reference it has to agree with, and `note-trace --seq-calc` is the host that
runs them over a real `music_01` SEQ body. Two conventions recur across the
whole family and are worth stating once.

**The flag word is re-read from memory before every test.** `FUN_80062F98` does
not snapshot `+0x98`; it reloads it ahead of each `andi`. So a handler that
clears its own bit is observed immediately by the next test, and the dispatch is
a sequence of decisions rather than one decoded mask. Two consequences fall out
of that directly. The bit-`0x4` arm runs `SsSeqRewind` and then **zeroes the
whole word**, so the `0x200` "finished" flag `FUN_80063AA8` sets on a track's
last repeat - alongside `0x4` - never survives into the next frame. And because
`0x40` and `0x80` both dispatch to the tempo slide, a tempo tick that does *not*
settle leaves both bits standing and is therefore called **twice** in one frame,
while one that settles clears both and is called once.

**Nothing in retail arms the tempo slide.** In `SCUS_942.54` the bits `0x40` /
`0x80` are only ever cleared (`0x80064A18`, `0x80064BA8`, `0x80064BC4`, the
slide's own settle), and the slide's step `+0x4E`, target `+0xAC` and count
`+0xA8` are only zeroed by the two open inits (`0x80061E1C..0x80061E4C`,
`0x800645F0..0x80064620`) and decremented by the tick (`0x800649FC`). libsnd's
accelerando / ritardando setters are not linked. The disc's ritardandos are
written as tempo metas ([`seq.md`](../formats/seq.md)). The ported tick
(`seq_calc::tempo_slide_tick`) is therefore exercised by `note-trace` and the
tests alone, and no host owes it an arming call.

**The sign of a step field selects the rate mode, not the direction.** Both the
volume slide (`+0x4C`) and the tempo slide (`+0x4E`) read a signed step and
branch on `blez`. A **positive** step means "move one unit every `step` ticks" -
the tick is gated on `remaining % step == 0` and skips entirely otherwise. A
**non-positive** step means "move `|step|` units every tick", clamped at the
target. Direction is carried by the function (`FUN_8006320C` up toward
`(0x7F, 0x7F)`, `FUN_8006352C` down toward `(0, 0)`) or by the target
(`+0xAC` for tempo), never by the step's sign. A `step` of exactly `0` lands in
the second arm and moves nothing.

### Where wall-clock tempo becomes an integer tick step

`FUN_800649B0`'s tail is the single place the sequence's tempo turns into the
per-frame budget the delta-time pump spends:

```text
+0x54 = (+0x50 * +0x94 * 10) / (*0x801CD2BC * 60)      ; unsigned divide
if ((s16) +0x54 <= 0) +0x54 = 1
```

`+0x50` is the sequence resolution (ticks per quarter), `+0x94` the current
tempo, and `0x801CD2BC` a runtime divisor. The floor at `1` is what keeps a very
slow tempo from stalling the pump outright. The multiply is signed on `+0x50` but
the divide is `divu`, so a negative tempo yields a huge quotient rather than a
negative one, and the `i16` truncation is what the floor then catches.

The recompute is skipped entirely on the sub-step early-out (a positive `+0x4E`
off its boundary returns before reaching the tail), so the budget only moves on
frames the tempo itself moved.

The shape `(ticks/quarter × beats/minute × 10) / (divisor × 60)` is tenths of a
tick per vsync, a fixed-point ×10 quantity. Two independent facts pin it:
`0x801CD2BC` reads `60` in every catalogued save state (`capture`;
`seq_calc::RETAIL_TICK_DIVISOR`), and the varint delta-time reader
`FUN_80061C68` multiplies every decoded delta by `10` before returning it and
before accumulating it into `+0x88`, so the pump's `+0x90 >= +0x54` comparison
is tenths against tenths on both sides. The divisor matters because the engine
`Sequencer` spaces events at the rate this budget implies, not at the written
tempo - see
[the tempo a track actually plays at](#the-tempo-a-track-actually-plays-at).

### The decoder does not consume a whole event

`FUN_80063CEC` reads a status byte, latches running status at `+0x16` and the
channel nibble at `+0x17`, and reads only *some* of the operands: two plus the
delta-time for `0x9n`, one for `0xBn` / `0xCn`, one skipped unread for `0xEn`,
and the kind byte for a meta. The rest of each event belongs to the **installed
handler** it tail-calls through the 17-entry vector `FUN_80026234` writes at
`0x801CD220`:

| class | vector slot | handler | further operands | reads the delta |
|---|---|---|---|---|
| `0x9n` note | `+0x00` | `FUN_80061B24` | 0 | no - the decoder did |
| `0xCn` program | `+0x04` | `FUN_80061BF8` | 0 | yes |
| `0xEn` bend | `+0x08` | `FUN_8006166C` | 1 | yes |
| `0xFF` meta | `+0x0C` | `FUN_80061954` | 3 | yes |
| `0xBn` control | `+0x10` | `FUN_8006171C` | 1 | yes |

So the stream is the conventional `[status][operands][delta]`, and a walker
needs both halves. Reading the decoder alone as a complete event consumer is
wrong and fails visibly: every program change comes back paired with a phantom
running-status program change whose operand is `0`, because the trailing delta
byte is re-decoded as the next status. `FUN_80062410` (the SEQ open) reads the
body's **leading** delta before the first frame, so a host seeding a channel by
hand has to do the same.

`FUN_80061954` reads its three bytes as a big-endian value and computes
`60000000 / v` into `+0x94`, which independently confirms the tempo meta's
three-operand, no-length-byte layout recorded in
[`seq.md`](../formats/seq.md).

**The slide pair is not a pitch kernel.** `FUN_8006352C` / `FUN_8006320C` each
carry exactly one `div`, and it is a **modulo of the slide tick counter**:
`FUN_8006320C` at `0x8006329C..0x800632C4` and `FUN_8006352C` at
`0x800635BC..0x800635E4` divide the just-decremented remaining-tick counter
`+0xA0` by the signed per-tick step `+0x4C` and read the **remainder** back
with `mfhi`. A non-zero remainder skips the update, so the pair is a sub-tick
divider - one volume unit every `N` ticks rather than `N` units every tick.
The divisor is positive on that path: a `blez` diverts a non-positive step to
its own arm first. The fixed-point note→pitch math is confined to
`FUN_80066E50` (`_SsPitchFromKey`) and `FUN_8006C6E4` (`_SsKey2Pitch`).

**Track end is a loop-repeat chain, not a vab release.** `FUN_80063AA8` handles
the last repeat of a track by **chaining to another `(slot, channel)`** named by
its own `+0x22` / `+0x23` bytes: `beq +0x22, 0xFF` at `0x80063C84` skips the
chain, otherwise `FUN_80064090(+0x22, +0x23)` starts the successor and `+0x14` is
zeroed. Both arms then kill the finished track's notes through `FUN_800684CC`.
Nothing in the body releases a VAB.

### Voice / mixer (audible-output critical path)

| Function | Role |
|---|---|
| `FUN_80067550(voice, key, vel, ...)` | `_SsVoNoteOn` - the key-on volume chain: `vel × bank_mvol(hdr+0x18) × 0x3FFF / 0x3F01`, then `× prog_mvol(801CE352) × tone_vol(801CE355) / 0x3F01`; seq path folds channel vol L/R (`+0x58/+0x5A`, `/0x7F` per side), then three one-sided pan attenuations (tone pan, prog `mpan`, staged channel pan), a mono fold on `_DAT_801CE330`, and - seq path only, not SFX slot `0x21` - a closing square taper `v²/0x3FFF` per side. Writes `&DAT_801CE080[voice]`, flags `0x7`, active-voice masks `_DAT_801CDB48/4A/4C/4E` + `_DAT_801CE248/24A`. Engine port: `VabBank::fire` (head + pans) and `Sequencer::note_volume` + `sequencer::channel_tail` (channel fold + taper). |
| `FUN_80067E9C(owner, vol_l, vol_r, ...)` | **Sequence-volume set** (the `SsSeqSetVol` core): stores `vol_l` / `vol_r` into the record's `+0x58` / `+0x5A` (clamped `0x7F`), then walks every voice record (`DAT_801CE344` of them) whose owner key `+0x10` equals the sequence's, re-selects its bank (`FUN_80068B98`) and recomputes its left / right volume through the same chain as `FUN_80067550` (with the new sequence volume), staging it at `0x801CE080/82 + voice*16` with flush flags `0x3`. Reached from `SsSeqSetVol` `FUN_80064890` when the slot is playing (flag word `== 1`), from each step of the slide pair `FUN_8006320C` / `FUN_8006352C`, and from the play core. Engine port: `Sequencer::set_master_vol` (re-volume at the next flush). |
| `FUN_80065978(...)` | `_SsVoKeyOnDirect` - consumes the **already-chosen** voice at `_DAT_801CE362` (the `FUN_80066B00` scan's winner): clears that voice's bit from all 16 silent-history ring words at `_DAT_801CE208`, sets its envelope word to `0x7FFF`, looks up region in `_DAT_801CE334` (stride `0x10`), writes pitch + base note to `&DAT_801CE088 + voice*2`, ORs flags `0x8/0x30` into `&DAT_801CE060`. |
| `FUN_80066E50(key, fine)` | `_SsPitchFromKey` - indexes 12-entry pitch table `&DAT_8007A940`, octave-shift by `(oct-5)`. Returns 16-bit SPU PITCH register value. |
| `FUN_80065B88` | `SsResetTranspose` - single-store stub: zeros `_DAT_801CE2E8` (a base-note offset shifted in by `FUN_80065978`). |

### VAB attribute accessors + utility note triggers

Between the sequencer event loop and the raw voice registers sits a band of SsAPI utility accessors (the `SsUt*` family shape) that copy VAB metadata in and out of the open-bank tables, gated on the per-vab open-state byte `_DAT_801CE368[vab] == 1` (they return `-1` when the bank is closed). These are the retail source of the tone/program attributes `crates/engine-audio`'s `VabBank` reads at upload and play time.

| Function | Role |
|---|---|
| `FUN_80064CF0(vab, prog, out[8])` | Program-attribute getter - copies the 8-byte ProgAtr record at `_DAT_801CE334 + prog*0x10` (mvol / mpan / prior / mode) into the caller buffer. |
| `FUN_80064DF8(vab, prog, note, out[0x18])` | Tone-region **getter** - selects the tone page via `FUN_80068B98`, then copies the 0x18-byte tone descriptor at `_DAT_801CE340 + (note + tone_page*0x10)*0x20` (ADSR words, pitch, SPU addr, pan) into the buffer. |
| `FUN_800655CC(vab, prog, note, in[0x18])` | Tone-region **setter** - the exact mirror of `FUN_80064DF8`, writing the 0x18-byte block back into the tone table. |
| `FUN_8006861C(packed, seq, prog, vel, dur)` | Utility velocity key-on - runs the full `FUN_80067550` vol/pan chain (bank/prog/tone vol, channel vol `+0x58/+0x5A` each `/0x7F`, three one-sided pan attenuations) after matching the voice-driver record (stride `0x36` at `_DAT_801CDB50`) on `(seq, prog, note)`. |
| `FUN_80067A1C(voice, seq, note, prog, wheel)` | **Pitch-bend apply** - offsets the key by the sounding tone's own bend range (`tone+0xD` = pbmax for `wheel > 0x40`, `tone+0xC` = pbmin for `wheel < 0x40`), calls `FUN_80066E50` (`_SsPitchFromKey`), writes the SPU PITCH to `&DAT_801CE084[voice]` and ORs flag `0x4` into `&DAT_801CE060`. |
| `FUN_80066F4C(voice)` | **Per-voice vol/pan/reverb recompute** - re-derives one sounding voice's L/R from the current channel vol (`prog_attr +0x58/+0x5A`), prog/tone vol, three pan attenuations and the `_DAT_801CE330` mono fold, commits reverb depth via `FUN_8006AA90(_DAT_801CE34A - _DAT_801CE358)`, and stages the result into `&DAT_801CE080/082[voice]` with flags `0x3`. |

`FUN_80067A1C` is the retail source for the per-tone pitch-bend range the engine ports as `VabBank::bent_pitch`: the wheel scales by the *sounding tone's* own `pbmin`/`pbmax` bytes, so a `(0,0)`-range tone does not bend above centre - exactly the law [`engine-audio`'s sequencer](#engine-audio-model---sequencer-port) applies. `FUN_80066F4C` is the retail twin of `sequencer.rs`'s `remix_channel` (re-derive every sounding voice on a mid-note CC7/CC10 change) - the same vol/pan chain as `FUN_80067550`, run standalone rather than at note-on. Provenance: `see ghidra/scripts/funcs/80064cf0.txt`, `80064df8.txt`, `800655cc.txt`, `8006861c.txt`, `80067a1c.txt`, `80066f4c.txt`.

### The key-on pitch law - `note` against the tone's `center`

Both key-on paths converge on one arithmetic, and it is the value written
straight into the SPU voice's pitch register - nothing rescales it afterwards.

```text
  fine, carry = per-path from the tone's shift byte
  n           = note + 60 - center + carry
  pitch       = PITCH[(n % 12) * 16 + fine]  shifted by  (n / 12 - 5)
```

`PITCH` is the 192-entry `u16` table at `DAT_8007A940` (`SCUS_942.54` file
offset `0x6B140`), which is exactly `floor(0x1000 * 2^(k/192))` for every
entry - one octave at 1/16-semitone resolution. `n / 12` and `n % 12` truncate
toward zero (MIPS `div`). So `note == center` selects `PITCH[0] = 0x1000`:

- **Unity is 44.1 kHz, and it is what a tone plays at on its own centre note.**
  There is no separate source-sample-rate factor. A 22.05 kHz VAG body is
  authored with `center` twelve semitones above the key it is meant to sound
  at, so the same law lands on `0x800`. Folding a `22050/44100` ratio in as
  well - the shape a "libspu key-to-pitch formula" write-up invites - puts
  every voice, BGM note and sound effect alike, an octave low.
- **`shift` raises the pitch** by `shift/128` of a semitone, quantised to 1/16.
  It is the tone's fine-tune, positive, in 1/128-semitone units - not
  centi-semitones and not a downward correction.

The two paths differ only in how the fine index is formed:

| Path | Entry | Fine index |
|---|---|---|
| Sequencer note-on | `FUN_80066308` → `FUN_80066d8c` | `min(shift >> 3, 15)`; saturates, never carries a semitone |
| SFX / direct key-on | `FUN_80065034` → `FUN_80066e50` | `(0x40 + shift) >> 3`; `>= 16` carries one whole semitone and keeps the remainder |

`FUN_80065034`'s sixth argument is that `fine`, and it is the literal `0x40` at
every traced call site - the cue-ring drainer `FUN_80016B6C` (both arms), the
per-actor trigger under `FUN_80021DF4`, and the slot-machine / dance / debug
overlays' direct key-ons. So a **cue keys half a semitone above** where the
sequencer would put the same `(tone, note)` pair. Both paths hand the result to
`FUN_80067550`, which stores it into the shadow register file at
`0x801CE084 + voice*16` (SPU voice `+4` = pitch) and ORs the flush flags.

Measured, not just read: across catalogued mednafen states, 126 of the 128
voices whose libsnd note-staging record (`0x801CDB50 + voice*54`) holds a
non-zero pitch have exactly the value this law computes from that record's
`(note, program, tone)` against the live bank's `center` / `shift` - sequencer
voices and SFX voices (record `+0x10 == 0x21`) alike. The two misses are
records whose bank was swapped after the key-on, so the reconstruction reads a
`center` that is no longer the one used.

Port: `compute_pitch` + `PitchPath` in
[`crates/engine-audio/src/vab_bind.rs`](../../crates/engine-audio/src/vab_bind.rs);
`play_note` takes the sequencer arm and `play_tone` the cue arm. The table is
computed from its closed form rather than carried as data.
`see ghidra/scripts/funcs/80065034.txt`, `80066e50.txt`, `80066d8c.txt`,
`80067550.txt`, `80066308.txt`.

### Voice allocator + key-on/off flush (the middle tier)

Between the SEQ event dispatch above and the documented 24-voice SPU broadcaster `FUN_8006C048` sits the voice allocator + key-on/off mask accumulator - the tier `engine-audio`'s `spu::voice` + `Spu::key_on_mask` / `key_off_mask` reimplement, so parity is decided here (not in the already-documented SPU-register or pitch layers).

| Function | Role |
|---|---|
| `FUN_80066B00()` | **The voice-allocation scan** (winner lands at `_DAT_801CE362`). Ascending scan over the `_DAT_801CDB50` records: the **first** unreserved + envelope-silent voice wins, scan stops. Else steal the minimum-priority voice with priority `<=` the request (threshold starts at the tone `prior`, tightens per lower priority seen); ties: lowest envelope, then largest age. No candidate → returns the voice count as an out-of-range sentinel; the note is **dropped** ([with a stray store](#a-dropped-layer-zeroes-voice-0s-staged-adsr2)). On success every age increments, the winner's resets and adopts the request priority. `0x63` is the sentinel 99 "no voice", not a loop count. |
| `FUN_80065BAC()` | **Per-frame voice flush** (SsSeqCalc tier). Advances ring index `_DAT_801CE204`, clears the new ring word, services each voice via `FUN_8006C9A8`, records envelope-silent voices into `_DAT_801CE208[ring]`; voices silent across all 16 ring words get the in-use marker cleared (marker-2 → reverb release `FUN_8006A7A4`). Stages per-voice vol/pitch/addr/ADSR attrs per the `_DAT_801CE060` flag bits through `FUN_8006C048`, flushes sounding/key-on/key-off masks to the SPU, zeroes the sounding + key-on accumulators. It does not choose voices. |
| `FUN_800675C8()` | **Key-OFF / release sweep** (no callees, pure state). Scans sounding voices, clears the per-voice flag `_DAT_801CE060`, sets the key-off accumulator `_DAT_801CDB4C/4E`, updates the sounding mask `_DAT_801CE248/24A`. |
| `FUN_80065FE8()` | **All-voice reset / calc-top.** Zeroes every mask (`DB48/4A/4C/4E`, `E248/24A`) + voice flags, drives `FUN_80065BAC` over the active set, installs the SPU transfer-callback block (`FUN_8006BC70`). A `Spu` reset + one `Sequencer` tick pass. |

**Port.** `alloc_voice` is the scan (`// PORT: FUN_80066B00`), reading what retail
reads: the held mark `+0x1D` and the envelope `+0x06` as the flush last read them
(`Sequencer::read_envelopes`), not the voice's live state. Those two lag on purpose:
retail reads `ENVX` ahead of the KON and KOFF it is about to write, one vsync after the
note-on that staged them. A key-on raises the mark and stores `0x7FFF`; a note-off
lowers the mark at once (`FUN_80067480`), so a released voice is free the moment its
envelope reads zero; a held note whose sample has ended is let go by the silent
history. A cue's key-on marks the voice held with age zero and leaves the priority the
last note wrote there (`FUN_80065034` writes neither `+0x1A` nor the ring beyond
clearing it), which the port picks up off the voice's key-on count at the next flush.

**A note-off goes by program and key, not by channel.** `FUN_8006688C` releases every
record whose owner, VAB, `+0x14` program and `+0x0E` key match, with the program being
the channel's as it stands now (`rec[+0x37 + ch]`). So a channel that changed program
since it keyed does not find its note, which holds until something steals the voice,
and a note on another channel sharing the program and key is released with it.

**A volume or pan move walks the records too.** `0xB7` and `0xBA`
(`FUN_80060EBC`, `FUN_80060F8C`) call `FUN_8006861C`, which rebuilds every voice whose
record names the sequence and the channel's program, released ones included, from the
record's velocity and the event's volume and pan, each floored at `1`. A pan move
therefore swings a tail still ringing (the Baka Fighter theme does this constantly), and
a pan event of `0` leaves the far side at a whisper rather than silence. The sequence
volume walk `FUN_80067E9C` takes every record the sequence owns, from the record's own
channel volume and **the pan the note keyed with** (`+0x0A`, which no CC writes), so a
duck or a fade puts a moved note back where it keyed. The pause's zero level goes
through that walk, which is why it cuts release tails as well. Port:
`Sequencer::remix_program`, `remix_all`, `note_off`, over `voice_note`.

**The walks run against the port one by one.** `crates/retail-exec/tests/libsnd_voices.rs`
seats one random record file on both sides (notes of the sequence sounding or released, voices a cue
took, records another sequence or bank owns; `Sequencer::seat_voice_record`) over a synthetic bank,
runs the note-off `FUN_8006688C`, the bend `FUN_80067C1C`, the re-volume `FUN_8006861C`, the
sequence-volume walk `FUN_80067E9C`, the flush's envelope read and silent history `FUN_80065BAC`,
the explicit cue key-on `FUN_80065034`, the BGM pause `FUN_80026740` and the source close
`FUN_80026520` off the disc, and compares
the shadow registers and dirty bits each writes with the port's voices. They agree. Two differences
are folded and inaudible: retail's note-off keys off again a released voice whose record still
matches (a KOFF on a voice already in release), and the pause keys the notes off at once where retail's
next calc does, under a level already zero.

Provenance: per-instruction read of the dumps' disassembly sections, and
[the keying differential](#the-keying-differential). `see ghidra/scripts/funcs/80066b00.txt`,
`80065bac.txt`, `80065978.txt`, `80066308.txt`, `8006688c.txt`, `8006861c.txt`,
`80067e9c.txt`.

<a id="the-silent-historys-phase"></a>
**The silent history's phase.** The flush steps its ring index `_DAT_801CE204` once a calc, from
boot, whatever plays (`0x80065BAC..0x80065BE4`), and the release test ANDs the fixed words `0..14`
(`0x80065CA4..0x80065CB4`): word `15` is written and never read. So a voice that falls silent
with the index at `14` or below is let go after fifteen flushes if its run stays clear of word
`15` and after sixteen if it crosses it. A run from a fresh index frees such voices a vsync
apart from retail's, and the next note-on takes another voice: on `2013` from
`theeder_summon_mid_cast` retail keys `6, 8, 9` where a run from index `0` keys `6, 9, 10`
(voice `8` silent since index `0` on retail's side, since `9` on the port's). The voice numbers
are all that moves; [the keying differential](#the-keying-differential) seats the state's index
on both sides, and run from index `0` it reads about twice the `voice` rows across the library's
tracks. The [track render](#real-retail-pcm) runs its score again from the phase that lands on
the state's index. The phase changes no PCM row: no state's score contends for a voice there.

<a id="a-dropped-layer-zeroes-voice-0s-staged-adsr2"></a>
**A dropped layer zeroes voice 0's staged ADSR2.** When the scan finds no voice it returns
the voice count, and its tail still stores to the winner's record: `sh zero,-0x2486(at)` at
`0x80066D74` is `rec + 0x2A` of record `24`, one past the table at `0x801CDB50` (stride
`0x36`), which is `0x801CE08A`: the ADSR2 word of voice `0`'s shadow registers at `0x801CE080`.
A voice-0 note-on staged earlier in the same calc (`FUN_80065978` writes the shadow and raises
the voice's flag `0x30`) then goes out at the next flush with ADSR2 `0`, a sustain rising at the
fastest rate and an instant release, where the tone holds `5FC8`; a voice-0 note-on staged after
the drop writes the shadow afresh. The retail interpreter shows the store on
`s2_rimelm_town01`'s `2064`: at calc `12651` the note-on's `0x80065B50` writes `5FC8` and the
scan's `0x80066D74` writes `0` over it. Port: `Sequencer::note_dropped`, which zeroes the ADSR2 of
the voice-0 key-on it finds staged; `2064` reads alike in every channel but `level`.

**A note-on keys one voice per covering tone.** `FUN_80068568` walks the
program's tones on its page (count `0x801CE348`, page `0x801CE34F`) and records
every tone whose `min (+6) <= key <= max (+7)`; `FUN_80066308` then runs the
allocation scan and the key-on once per recorded tone
(`0x800664F0..0x8006684C`), staging each tone's own `prior` as the request and
skipping only the layer whose scan fails. A program that stacks two tones over
a key - a two-sample instrument - therefore sounds on two voices. The port does
the same (`VabBank::layer_tones`, `Sequencer::key_layer`); the [key-on
census](#count-the-key-ons-not-the-edges) reads `173` against `173` on `vozz`
(`2004`), where keying only the first covering tone reads `165`.

**A key-on waits for the flush, and a key-off before it cancels it.** A note-on
only ORs its voice into the key-on accumulator `_DAT_801CDB48/4A`;
`FUN_80065BAC` writes it to the SPU once per `SsSeqCalc`, after the key-off
mask. The key-off `FUN_80067480` sets the voice's key-off bit and clears every
accumulated key-off bit out of the key-on accumulator
(`0x80067500..0x80067544`), so a note whose note-off is processed in the same
vsync as its note-on never keys at all - it allocates a voice and then appears
only in the KOFF mask. The port stages each layer the same way
(`Sequencer::flush_key_ons`, every `FLUSH_SAMPLES` = one 60 Hz vsync of SPU
samples): the voice is chosen and reserved at the note-on, the key-on is
written at the period's end unless a note-off cancelled it. That puts every BGM
key-on on the vsync grid retail keys on, and the census agrees exactly on
`tunnelb` (`2007`, `291`) and `korb2` / `uru` (`2008`).

### SPU command shims (`*0x81` scaling = 0..127 → 0..16383)

| Function | Role |
|---|---|
| `FUN_80062AA0(x, y)` | `SsSetMVol` - packs `[cmd=3, x*0x81, y*0x81]`, calls `FUN_8006BCB4` (SPU-cmd dispatcher). |
| `FUN_80065440(p1, p2)` | Single-shot SPU command (likely `SsUtKeyOn` or `SsUtPitchBend`) - `[cmd=6, p1*0x81, p2*0x81]`, calls `FUN_8006ACBC` (sister of `FUN_8006BCB4`). |

### Per-channel event handlers over `_DAT_801CD2C0` (the `0x80060A1C..0x80061BF8` family)

Sixteen SCUS routines share one prologue shape, and reading that shape is what
identifies the family: each takes `(seq_no, channel_no, value)` as sign-extended
halfwords, resolves `seq_tab = *(u32 *)(_DAT_801CD2C0 + seq_no*4)`, adds
`channel_no * 0xB0`, and operates on the resulting per-channel record. All but
`FUN_80061B24` close by calling the varint decoder `FUN_80061C68` and storing
its result at `+0x90`, the record's stream cursor - i.e. they are the handler
leaves of the same dispatch `FUN_8006171C` drives, one per MIDI-style event
class, and `+0x90` is where each leaf republishes the advanced cursor.

The `0xB0` stride and the `+0x90` cursor are what identify an unfamiliar
`0x80060xxx` / `0x80061xxx` routine as a member of this family.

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
| `FUN_80061954` | `+0x00`, `+0x52`, `+0x54`, `+0x94` | The tempo meta: `+0x94` = the integer BPM, `+0x54` = the per-vsync tick budget and `+0x52` = the sub-frame divider ([below](#the-tempo-a-track-actually-plays-at)) - not a volume pair or a cursor. |
| `FUN_80061B24` | - | The one member that does **not** end in `FUN_80061C68`: it calls `FUN_80066308` (note-trigger dispatch) and `FUN_8006688C` directly. |
| `FUN_80061BF8` | - | Minimal leaf - decode the varint, store the cursor, return. |

Provenance: `see ghidra/scripts/funcs/80060a1c.txt`, `80060a94.txt`,
`80060ebc.txt`, `80060f8c.txt`, `80061054.txt`, `8006113c.txt`, `800611e4.txt`,
`8006126c.txt`, `8006139c.txt`, `800614d0.txt`, `80061540.txt`, `800615b0.txt`,
`8006166c.txt`, `80061954.txt`, `80061b24.txt`, `80061bf8.txt`.

### Further libsnd / libspu leaves

| Function | Role |
|---|---|
| `FUN_80064BD0` | VAB-slot teardown: builds a default voice-attr block on the stack (pitch `0x1000`, `0x80FF`, `0x4000`) and loops `_DAT_801CDB44` times over the `0x36`-stride voice-driver records from `_DAT_801CDB52`, clearing each and calling `FUN_8006C048` then `FUN_80067480(1)`. |
| `FUN_80065B98` | Transpose-mode setter - stores `2` to `_DAT_801CE2E8`, the same global `FUN_80065B88` zeroes. The `< 0x40` / `>= 0x40` branch in `FUN_8006113C` picks between the two. |
| `FUN_80066D8C` | Octave/semitone → SPU pitch-step converter: divides the key by 12 for the octave, indexes the 16-entry halfword semitone table at `DAT_8007A940`, then shifts by `octave - 5` (left when positive, right when negative). Sibling of `FUN_80066E50`. |
| `FUN_80068C70` | `SsSetStereo` - zeroes the mono-fold flag `_DAT_801CE330`. (Its `SsSetMono` twin `FUN_80068C5C` sets it to `1`.) |
| `FUN_800693B8` | One-argument shim - tail-calls `FUN_800693D8(0)`, the SPU key/reset routine. |
| `FUN_8006B684` | Two-constant shim - calls `FUN_8006A7C8(a0, a1, 0xCC, 0xCD)`; the constants select the SPU register pair the callee programs. |
| `FUN_8006C9E4` / `FUN_8006CA04` / `FUN_8006D2F0` / `FUN_8006E600` | **Not libspu** - argument-free shims and helpers of the libpad driver; see [the `0x801CE628` cluster](#not-ssapi-the-0x801ce628-cluster-is-libpad). |
| `FUN_8005EBFC` | Single-hop shim onto `FUN_8005F024`. |

Provenance: `see ghidra/scripts/funcs/80064bd0.txt`, `80065b98.txt`,
`80066d8c.txt`, `80068c70.txt`, `800693b8.txt`, `8006b684.txt`, `8006c9e4.txt`,
`8006ca04.txt`, `8006d2f0.txt`, `8006e600.txt`, `8005ebfc.txt`.

### Renderer-citation correction

None of the functions in this cluster is libgpu / libgs. They appear in xrefs
from per-frame draw loops near `FUN_80026410+` only because battle / field code
triggers SFX cues during render passes; `FUN_80061EDC` / `FUN_80067E9C` /
`FUN_80066E50` / `FUN_80067550` are libsnd.

End to end: field-VM `0x35` writes `_DAT_8007BAC8 = bgm_id`, `FUN_800243F0`
loads the track's stream via the [streaming-asset
path](../formats/scene-bundles.md), and the score chunk is handed to
`FUN_80062340` for sequencer playback. The port replaces the whole cluster with
`legaia-engine-audio`'s `Sequencer`.

## libspu / SPU control (`0x80068-0x8006D` cluster)

Sits underneath the SsAPI sequencer and drives the SPU hardware directly. PsyQ `libspu` is statically linked here - the function names below correspond to the public PsyQ API.

### SPU globals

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
| `_DAT_801CE564 / _DAT_801CE574` | **Not SPU globals** - the libpad driver's socket → port-context resolver and its port-busy check, installed by `PadInitDirect` / `FUN_8006E8D4`. See [the `0x801CE628` cluster](#not-ssapi-the-0x801ce628-cluster-is-libpad). |

### libspu primitives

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

### SPU init / reset / key registers

The bottom of the libspu stack: cold init, the SPU-RAM transfer reset, and the raw KON/KOFF register writer. All are direct SPU MMIO or global-state resets, and all five leave the port worklist through scope rows in the `libspu` section of `scripts/ci/port-catalog-ignore.toml` rather than through Rust. The mechanism that covers them is `engine-audio`'s from-scratch `Spu`, which models the KON/KOFF masks and the reset at the **register-value** level - it has no MMIO window to poke and no DMA channel to settle, so a port of these would be a write into nothing.

| Function | PsyQ shape | Notes |
|---|---|---|
| `FUN_800693D8(mode)` | `SpuInit` / `SsInit` core | `FUN_8006954C` transfer reset, then (mode 0) fills the 0x18 reverb registers with `0xC000`, zeroes the whole SsApi transfer-state block (`_DAT_8007AAxx` / `_DAT_8007AFxx` masks + flags), and `FUN_80069E98(0xD1, reverb_base, 0)`. |
| `FUN_8006954C(mode)` | SPU transfer/DMA reset | ORs `0xB0000` into `SPUCNT`, warm-transfers 0x10 bytes via `FUN_800697E0`, and spins `FUN_8006A078` settle delays while polling for the reset to settle; on timeout logs `"SPU_T/O:%s"` (`wait` / `reset`). |
| `FUN_80062228()` | voice-block hardware clear | Zeroes the 24-voice register block from `0x1F801C00` and the reverb work area at `0x1F801D80`, then `FUN_80065FE8` (all-voice reset). The SPU half of a full audio-subsystem reset. |
| `FUN_800699AC()` | SPU DMA settle+kick | `FUN_8006A078` settle then `FUN_8005BD30(0xF0000009, 0x20)` - kicks the SPU DMA channel for a zero-fill sweep. |
| `FUN_8006B854(mode, mask24)` | `SpuSetKey` (KON/KOFF) | Writes a 24-bit voice mask to the SPU **KOFF** register (`_DAT_8007AF40 +0x18C/+0x18E`, `mode==0`) or **KON** (`+0x188/+0x18A`, `mode==1`). Under `_DAT_8007AF38 & 1` it would stage the mask into shadow accumulators (`_DAT_801CE518..51E`, `_DAT_8007AB00/AB04`) for a later flush; that is libspu's event-queueing mode, and Legaia never enters it ([below](#a-key-on-is-never-deferred)). |

Provenance: `see ghidra/scripts/funcs/800693d8.txt`, `8006954c.txt`, `80062228.txt`, `800699ac.txt`, `8006b854.txt`.

### SPU DMA transfer engine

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

### Reverb model (engine-audio)

The retail SPU implements reverb as a same-side / different-side IIR reflection pair feeding a 4-tap comb early-echo and two all-pass stages, run at 22050 Hz over a work buffer at the top of SPU RAM (`mBASE = 0x80000 - work_size`). The 9 standard libspu modes (`Room` / `StudioA-C` / `Hall` / `Space` / `Echo` / `Delay` / `Pipe`) plus `Off` each select a 32-register set (work-area size + IIR/comb/all-pass coefficients + tap addresses).

The `engine-audio` from-scratch port reproduces that network register-for-register in [`spu::reverb`](../../crates/engine-audio/src/spu/reverb.rs): each [`ReverbMode`](../../crates/engine-audio/src/spu/reverb.rs) loads the standard libspu preset (public PSX hardware-reference constants - the same tables every open SPU emulator ships, not Sony game data) into a recirculating `i16` work buffer sized to that mode's work area. Address-type registers are in 8-byte units, taps wrap within the work area, and the coefficients are signed Q15 (a `0x8000` coefficient inverts phase). The output volume scales the up-sampler's output, not the tank's samples, so the wet history holds the network's own values, which is what a resumed state's history carries.

Per-voice routing follows the keyed tone: `Voice::reverb_send` (libspu `SpuSetVoiceReverb` analogue) sums the voice's pre-master output into the reverb send bus, and `VabBank`'s key-on sets it from the tone's `mode & 4` ([below](#per-voice-reverb-send-is-the-tones-mode-bit-2)); the wet output is mixed back into the master in `Spu::tick`.

#### The network's arithmetic decays to zero

The network is not the textbook `(a * b) >> 15` formula. Every product is taken `>> 14` and each sum of two products halved with `>> 1`; the reflection's `(in - prev) * vIIR + prev` is two products, `in * vIIR` and `prev * (0x8000 - vIIR)`, summed before the shift; the four comb taps sum into an unclamped 32-bit accumulator that the first all-pass folds in; the two all-pass coefficients enter negated, `-0x8000` saturating to `0x7FFF`. That is the decomposition mednafen's `RunReverb` runs (and, per its notes, the hardware-validated MiSTer core), and mednafen's recordings are the measurement here.

The two agree on any loud signal and part where a tail decays. A floored `(-1 * c) >> 15` is `-1` for every positive `c`, so the textbook reflection holds a tank of `-1`s forever and the wet return sits on a constant `-1`. `minigame_muscle_dome` stands with every voice silent and a tank of residues (`3010` halfwords at `-1`, `1074` at `+1`, none past `7`): mednafen's recording of it reads exactly `0` from `0.5` s on, where the textbook network held `-1` indefinitely. With the decomposition the resumed SPU matches the recording sample for sample through the decay and the silence after it, up to the hub's first key-on. Port: `Reverb::step`.

#### Retail reverb routing - Studio C, always on (capture-confirmed)

A pure-Rust sweep of the save-state corpus (`mednafen-state spu <state>`, reading the SPU register shadow via [`PsxSpu::reverb_registers`](../../crates/mednafen/src/spu.rs) / `voice_reverb_mask` / `reverb_master_enabled` / `reverb_output_volume`) pins the global half of what retail runs:

- **The reverb network is master-enabled in every captured state** (`SPUCNT` bit 7 set) - field, town, battle, summon, title, minigames. There is no scene or cue that toggles it on.
- **The mode is `Studio C` everywhere.** The 32 reverb coefficient/address registers (`0x1F801DC0..0x1F801DFF`) are byte-identical across the corpus and match the `StudioC` libspu preset exactly (`dAPF1=0x00E3`, `dAPF2=0x00A9`, work area `0x6FE0`). [`ReverbMode::identify`](../../crates/engine-audio/src/spu/reverb.rs) resolves the captured block to `StudioC`.
- **The output depth is `0x3264` on both sides**, in battle and field states alike. `vLOUT` / `vROUT` (SPU `0x1F801D84` / `0x86`) are what libspu's `SpuSetReverbDepth` writes, and they sit *outside* the 32-register preset block, so matching the Studio C coefficients says nothing about them. `mBASE` reads `0xF204`, i.e. a work area at `0x79020` of size `0x6FE0`, which is Studio C's own size - a second, independent confirmation of the preset.

The engine installs that global half once at SPU init with [`Spu::set_retail_reverb`](../../crates/engine-audio/src/spu.rs) (the `StreamResampler` in [`engine-audio`](../../crates/engine-audio/src/lib.rs) does this, for the native and browser hosts alike): `ReverbMode::StudioC` at the measured depth `reverb::RETAIL_OUTPUT_VOL`.

#### Per-voice reverb send is the tone's mode bit 2

Which voices feed the network is **not** global. The key-on volume chain `FUN_80067550` - run by the sequencer note-on and by the cue key-on `FUN_80065034` alike - ends by testing the keyed tone's `mode` byte (`lbu v0,-0x1ca4(v0)`; `andi v0,v0,0x4` at `0x80067944..0x8006794C`) and then either ORs the voice's bit into the staged reverb-enable mask at `0x801CDB4C/4E` or clears it (`0x80067958..0x800679B4`). That mask is what the per-frame flush writes to `EON`. So a voice is wet exactly when the tone it was last keyed from carries `mode & 4`.

The corpus bears it out. Reading each voice's libsnd note-staging record (`0x801CDB50 + voice*0x36`: `+0x12` tone page, `+0x16` tone index, `+0x18` VAB slot) against that slot's live `VagAtr`, across the battle and minigame mednafen states, `EON` agrees with `mode & 4` on 1484 of 1520 sounding voices; the misses are records whose bank was swapped after the key-on. Restricted to cue voices (record `+0x10 == 0x21`), 251 of 255 agree, and **153 of those 255 are dry**. The shipped banks split the same way - PROT 0869, the class-2 battle bank, carries 61 dry tones to 13 reverb-flagged ones.

So `EON` varies from moment to moment (`0x27DDFF` on a melee hit, `0x07FA7F` mid-cast) - it is whatever the last key-on on each voice left. Battle hit cues are mostly authored dry. Routing every voice through Studio C instead washes each strike in a reverb tail retail never gives it. Port: `VabBank::fire` sets `Voice::reverb_send` from `vab_bind::tone_reverb` at every key-on, both arms.

Boundaries:
- Mode selection via `Spu::write_reverb_mode_byte(raw)` matches the libspu byte API (1=Room, 2=StudioA, …, 9=Pipe). Out-of-range bytes fall back to `Off`. This is the engine half of `SpuSetReverbModeParam` (`FUN_8006B1B4`, the 30-attribute commit).
- The network runs behind the hardware's 39-tap half-band FIR on both sides (44.1 kHz ↔ 22.05 kHz): the send is low-passed before it is decimated into the tank, and the tank's output is zero-stuffed back up through the same kernel - the centre sample passes through on one phase, the 20 even taps interpolate the other at gain 2. The coefficients are the published hardware-reference table. Plain decimation would fold send content above 11 kHz back into the tank at full level; the FIR takes it out.
- Output volume (`vLOUT`/`vROUT`) isn't part of the mode preset on hardware (libspu sets it separately via `SpuSetReverbDepth`); the engine installs the measured depth, overridable with `Reverb::set_output_volume`.

#### The CD input: enable, volume and reverb send

Every CD-XA line - battle voices, announcer lines, movie audio - reaches the
mix through the SPU's CD input, not through a voice. Three registers carry it,
and the library states pin each:

| Register | Retail | Port |
|---|---|---|
| `SPUCNT` bit 0, CD audio enable | set in every state | XA is always mixed |
| `0x1F801DB0/B2`, CD input volume | `0` between lines, `0x75EA` while a one-shot cue plays, `0x7FFE` for a movie | cues at `XA_CUE_GAIN`, movies at `XA_GAIN_UNITY` ([the CD input volume](#the-cd-input-volume)) |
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
`jal` misses it ([the CD input volume](#the-cd-input-volume)).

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

### Voice resampler - 4-point Gaussian interpolation (engine-audio)

Each SPU voice resamples its ADPCM stream through the hardware's fixed
512-entry Gaussian coefficient ROM: pitch-counter fraction bits 4..11 form the
8-bit interpolation index, and the output mixes the four most recent decoded
samples (`gauss[0xFF-i]`, `gauss[0x1FF-i]`, `gauss[0x100+i]`, `gauss[i]`, the four
products summed before one `>> 15`, as mednafen sums them: [the SPU core is mednafen's to the
sample](#the-spu-core-is-mednafens-to-the-sample)). The table is the published PSX hardware spec (no$psx
"4-Point Gaussian Interpolation") - the same provenance class as the libspu
reverb presets. This matters audibly: Legaia's VAG bodies are 22.05 kHz played
through the 44.1 kHz SPU, so *every* voice runs at a non-unity pitch step -
nearest-sample resampling aliases everything. The engine model is
[`spu::gauss`](../../crates/engine-audio/src/spu/gauss.rs), applied per tick in
[`spu::voice`](../../crates/engine-audio/src/spu/voice.rs) with a 4-sample
history that survives ADPCM block boundaries. The pitch step clamps at
`0x4000` (4.0×, 176.4 kHz), matching hardware.

### SsApi seq-management layer (above libspu)

| Function | Role |
|---|---|
| `FUN_800683D8(vab, prog)` | `SsVabTransfer`-shaped - VAB program-attr lookup at `DAT_801CD2C0[vab&0xFF] + (prog>>8)*0xB0 + 0x58/0x5A`. |
| `FUN_800684CC(owner_key)` | Key-off by owner - iterates the `0x36`-stride voice records at `0x801CDB60`, publishes the index at `0x801CE362` and calls `FUN_80067480(0)` for every voice whose `+0x0` halfword equals the argument. The key is `seq \| track << 8` - what `FUN_800638D8` and `FUN_80061D18` pass, and what the key-on `FUN_80066308` stamps at `+0x0` from its first argument (`0x8006661C`); `0xFF` / `-1` mark a free voice. Not a VAB id, and not `SsVabClose`. |
| `FUN_80068B98(vab_id, program)` | **VAB program-change.** Bounds-checks `vab_id < 0x10` + open-state, `program < _DAT_801CE332` (the bank's program-slot count), then installs the current-bank globals (`_DAT_801CE334` prog base / `_DAT_801CE33C` header / `_DAT_801CE340` tone base) and `DAT_801CE34F` = the `ProgAtr[program]+8` **packed tone-page index** the open wrote (below). Not `SsSeqOpen`. |
| `FUN_80068C5C` / `FUN_80068C70` | `SsSetMono` / `SsSetStereo` - `_DAT_801CE330 = 1 / 0`, the mono-fold flag `FUN_80067550` reads. |
| `FUN_80068C80(vab_id)` | VAB close (per-vab tables) - if the open-state byte at `0x801CE368+vab` is set, `SpuFree`s the bank's allocation from the addr table `0x801CE3C8+vab*4`, clears the state, decrements the open-bank count `_DAT_801CE3C0`. |
| `FUN_80068D34(hdr, vab_id, addr)` | `SsVabOpenHeadSticky`-shape wrapper - tail-calls `FUN_80068D94` with the caller-supplied SPU address (skips the `SsSpuMalloc`). |
| `FUN_80068D94(hdr, vab_id, sticky, addr)` | **`SsVabOpenHead` core.** Validates `pBAV` magic, sets `_DAT_801CE332` to 0x40 (0x80 for version >= 5), checks `ps` (`+0x12`) against it, registers header / ProgAtr / tone-region base pointers in the per-vab tables, and builds the **program-number → packed-tone-page rank map** into the ProgAtr `+8` reserved words ([`vab.md`](../formats/vab.md#program-slots-vs-packed-tone-pages)). Sums VAG sizes, `SsSpuMalloc`s (`FUN_8006A158`) unless sticky, stashes per-VAG SPU addresses `>>3` in ProgAtr `+0xC/+0xE`. Engine port of the rank map: `VabBank::upload`. (Not an `SsSepOpen` / `VAP` SEP loader - [`re-do-not-re-walk.md`](../reference/re-do-not-re-walk.md#audio--sound-driver).) |
| `FUN_80069170(slot)` | `SsSeqPlayResolved` - final play-start stage; calls `8006BB08(0)` (xfer-mode), `8006BAB0` (commit), `8006BA50` (data feed). |
| `FUN_80069230(...)` | Streaming SEP feeder - partial-buffer continuation via `_DAT_8007AAC4/AAC8`. |
| `FUN_80069390(...)` | `SsIsEos` - tail-call to `FUN_8006BBC8`. |

The runtime sequencer chain: slot bitmap @ `_DAT_801CD2B8` → ptr table @ `0x801CD2C0` → per-slot record (stride `0x36`) at `0x801CDB60` → VAB program-attr (stride `0xB0`) at `0x801CD2C0[i] + prog*0xB0`.

### Not SsAPI: the `0x801CE628` cluster is libpad

`0x801CE628` is **not** a sequencer worker table. It is libpad's two-port
driver-context array - stride `0xF0`, `0x1E0` bytes total, one context per
controller socket - and every entry that resolves a context through the
`_DAT_801CE564` hook is a libpad API call. Nothing in the cluster touches an
SPU register, a VAB, or a voice key. It is recorded here because the
`0x8006C000..0x8006F000` band also holds genuine libspu / libsnd code and the
two are easy to conflate.

The chain anchors on the game's controller + memory-card init `FUN_8001D230`,
which `bzero`s `0x44` = 2 x `0x22` bytes at `0x800840F8` and hands the two
halves to `FUN_8006E2B4` (`addiu a1,a0,0x22`). Those two 34-byte buffers are
what the pad pump `FUN_8001822C` decodes as `[status][type nibble][buttons:
inverted u16]`, port 1 at `+0x22`/`+0x23`.

| Function | PsyQ entry | What the instructions show |
|---|---|---|
| `FUN_8006E2B4(buf0, buf1)` | `PadInitDirect` | Clears `0x1E0` = 2 x `0xF0` at `0x801CE628`, stores `buf0`/`buf1` at each context `+0x30`, seeds each report buffer `[0] = 0xFF` / `[1] = 0`, and fills the six bytes at context `+0x5D` with `0xFF` - the actuator-alignment table's unassigned default. |
| `FUN_8006CE30(socket, table, len)` | `PadSetAct` | **Three** arguments: `a0` passes through untouched into the context resolver, `a1`/`a2` are forwarded to `FUN_8006D7B4`. Ghidra's C drops `param_1`. |
| `FUN_8006D7B4(ctx, table, len)` | `PadSetAct` inner | `ctx[+0x28] = table`, `ctx[+0x34] = (u8)len` - the per-port actuator buffer pointer and its length. |
| `FUN_8006CDB0(socket, align)` | `PadSetActAlign` | Two arguments, tail-calling `FUN_8006DDC8`: stores `align` at `ctx+0x20`, installs trampolines at `ctx+0x14`/`+0x18`, sets the port state byte `ctx+0x46 = 1`. |
| `FUN_8006CA7C(socket)` | `PadGetState` | Tests the report buffer's status byte through `ctx+0x30`, then normalises the port state byte `ctx+0x49` (`3 → 1`, `2 → 1`, `6 → 4`). |
| `FUN_8006CB3C(socket, term, offs)` | `PadInfoMode` | `term = 4` returns the id-table length `ctx+0xE3` when `offs < 0`, else `((u16 *)ctx[0])[offs]` bounds-checked against it - `InfoModeIdTable`'s contract verbatim. `1` → byte `+0xE8`, `2` → u16 `+0xE6`, `3` → byte `+0xE4`, `0x64` → u32 `+0x4C`. |
| `FUN_8006D1E0` / `FUN_8006D2AC` | `PadStartCom` / `PadStopCom` | Mirrored pair inside a BIOS critical section: `ChangeClearRCnt(3, 0)` against `(3, 1)`, hooking / unhooking the `_DAT_801CE540` vector. `FUN_8006C9E4` / `FUN_8006CA04` are their argument-free shims. |
| `FUN_8006E600(ctx)` | actuator payload build | Clears the 6-byte staging area `ctx+0x57`, bails when the extended-mode offset `ctx+0xE6` or the act-table pointer `ctx+0x28` is zero, clamps the act length `ctx+0x34` to `6`, and maps the caller's actuator values through the align table at `ctx+0x5D` into the outgoing poll packet. |
| `FUN_8006E46C(ack)` | per-port service step | Advances the port cursor `_DAT_8007B2B4` by one `0xF0` context from the base `_DAT_8007B2A8` and services it via `FUN_8006E9C0` / `FUN_8006EC24`. |
| `FUN_8006DAAC(ctx)` | per-port state dispatch | Branches on the port state byte `ctx+0x46` into `FUN_8006E0A0` / `_E0C0` / `_E0E0` / `_E100`, passing `ctx+0x47`. |
| `FUN_8006D2F0` | per-port transfer kick | Latches `_DAT_8007B2C4` into the cursor, calls `FUN_8006D358` on `base + idx*0xF0`, and on failure invokes the installed callback `_DAT_801CE560` with `0xFFFF`. |
| `FUN_8006CF9C` | hook installer | `_DAT_801CE544 = FUN_8006D030`, `_DAT_801CE548 = FUN_8006CFC8`; called at the tail of `PadInitDirect`. |

The BIOS thunks around it agree. `FUN_8005FD68` = `ChangeClearPAD` (B0 `0x5B`)
is called by `FUN_8006EE8C` / `FUN_8006EEE0` to hand the pad off from the BIOS
handler to the direct driver; `FUN_8005FD78` = `ChangeClearRCnt` (C0 `0x0A`);
`FUN_8006EF48` / `FUN_8006EF58` / `FUN_8006EF68` = `InitCARD` / `StartCARD` /
`StopCARD` (B0 `0x4A` / `0x4B` / `0x4C`); `FUN_80056618` = `_bu_init` (A0
`0x70`). `FUN_8001D230`'s eight `OpenEvent` / `EnableEvent` pairs on classes
`0xF4000001` / `0xF0000011` (specs `0x0004` / `0x8000` / `0x0100` / `0x2000`,
mode `0x2000`, no handler) are the **memory-card** event set, not SPU or DMA
interrupts.

**Why it is not a sequence-worker table**, despite a vtable of installed hooks
over a stride-`0xF0` record array with an `0xFF` idle fill and a per-record
state byte: `ctx+0x30` is provably the button report `FUN_8001822C` decodes;
`FUN_8006CB3C`'s `term = 4` branch is an id-table query with no sequencer
analogue; and the record count is 2 - the number of controller sockets, not a
sequencer's slot count.

**Consequence.** `DAT_800915DA` / `DAT_800915DB` are port 0's two actuator
bytes, so the per-frame kernel `FUN_80018DB0` that writes them is a **rumble**
cadence, not an audio one - see the
[`80018DB0` row](../reference/functions/audio.md) and
[`re-settled-threads.md`](../reference/re-settled-threads/audio.md#fun_80018db0-is-a-rumble-cadence-not-an-audio-one).

Its two inputs `gp+0x614` / `gp+0x618` (`gp = 0x8007B318`) are the absolute
words `_DAT_8007B92C` / `_DAT_8007B930`, the game's **rumble state**:

| Writer | What it does |
|---|---|
| field-VM op `0x4C` nibble-4 subs `6` / `7` | write or ramp either word; gated by the Events vibration word `_DAT_800845A8`, which clears both instead (215 sites in 40 scenes) |
| the options screen | committing Events Off zeroes both |
| the field entity SM `FUN_801DA51C` | the encounter jolt: both words `0xFF` on the battle handoff, gated by the Encounters word `0x800845CC` |
| the field-to-battle intro (PROT 0979) | zeroes both at its init and on every tick |
| the battle overlay (PROT 0898), the SCUS anim decoder, the summon and cast modules | store both words with a decay rate each on hits, blocks, quakes and casts, gated by the Battles word `0x800845C8` ([below](#battle-side-rumble)) |
| `FUN_80046A20` (battle frame driver) | runs both words down a battle pass ([below](#battle-side-rumble)) |

The kernel paces the small motor's one-frame pulse by `gp+0x614` (period
`15 - (clamp(word + 0x20, 0, 0xFA) >> 4)`, pulsing below `11`) and hands the
large motor the low byte of `gp+0x618`.

Port: `legaia_engine_system::rumble` (the kernel), `World::rumble` (the two
words, the field writes and their ramps, the Events commit), and
`BootSession::rumble_frame`, which both play hosts give their controller -
gilrs force feedback natively, the Gamepad API's `vibrationActuator` on the
page. The small motor's pulse reaches a host as its duty over the last eight
ticks, the level a DualShock motor's inertia averages it to.

Provenance: `see ghidra/scripts/funcs/8006e2b4.txt`, `8006ce30.txt`,
`8006d7b4.txt`, `8006cdb0.txt`, `8006ca7c.txt`, `8006cb3c.txt`, `8006d1e0.txt`,
`8006d2ac.txt`, `8006e600.txt`, `8006e46c.txt`, `8006daac.txt`, `8001d230.txt`,
`8001822c.txt`.

### Battle-side rumble

Every battle-side writer stores five words in one block: the two motor words,
a decay rate for each (`gp+0xA30` / `gp+0xA34`, `0x8007BD48` / `0x8007BD4C`)
and a hold timer (`gp+0xA1C`, `0x8007BD34`), which no shipped writer sets to
anything but `0`. Each block sits behind `lw ..,0x45c8(..)` / `bnez`: the
options screen's Battles row Off skips it. The battle controller's spawn
`FUN_80055B6C` seeds both rates at `8` and the hold at `0`
(`0x80055B7C..0x80055BB8`).

The frame driver `FUN_80046A20` runs the words down once a battle pass
(`0x80047164..0x8004725C`, after the `ctx[+0x328]` accumulator), on the frame
step `DAT_1F800393`:

```text
if hold > 0: hold -= step; if hold > 0: skip the decay
hold = 0
for word, rate in (pulse, gp+0xA30), (level, gp+0xA34):
    if word > 0: word -= step * rate; if word >= 0x100: word = 0xFF
    if word < 0: word = 0
```

A negative rate therefore grows a word up to `0xFF`, and a zero rate holds it
flat. The battle-exit pass skips the block (`0x80046E80` / `0x80046EE4` jump
past it), so a word still up when the fight ends stays up.

The battle overlay's writers (PROT 0898) and the SCUS one:

| Writer | When | Pulse / level / rates |
|---|---|---|
| `FUN_801EC3E4` block roll and juggle-window block (`0x801EC890..0x801ECA00`) | a block the roll grants or the window forces, before the block-break cancel | party defender `FF / FF / 40 / 40`, then party attacker `C0 / B0 / 30 / 2C` |
| `FUN_801EC3E4` landed hit (`0x801EDCD0..0x801EDD58`) | every unblocked swing, after the Spirit accrual | party defender `FF / FF / 20 / 20`, then party attacker `C0 / B0 / 18 / 16` |
| `FUN_801EC3E4` impact kind `5` (`0x801EE514..0x801EE568`) | a party defender, ahead of the Rot immunity test | `FF / 80 / 4 / 2` |
| `FUN_801DDB30` shared finisher (`0x801DE2E4..0x801DE364`) | every spell, special and module hit, unless the defender is Stoned | party defender `FF / FF / 4 / 4`, monster `C0 / C0 / 3 / 3` |
| `FUN_801DEA50` floor part (`0x801DEF24..0x801DEF54`) | effect-script codes `0x81..=0x83` | `80 / 80 / C / C` |
| `FUN_8004998C` burning body (`0x8004A838..0x8004A8BC`) | each selector-`2` puff | `A0 - rand % 64` / `80 - rand % 64` / `8 / 8`, two `rand()` draws only while the row is on |

`FUN_801EC3E4` has one more store, ungated, in the arm that forces a block
while `_DAT_8007BD84` is up (`0x801ECAC4..0x801ECAF8`); the port does not take
that arm.

The encounter jolt is the field's: `FUN_801DA51C`'s battle handoff
(`0x801DA6F0..0x801DA718`, beside its game-mode-`8` store) sets both words to
`0xFF` with no rate, and the intro overlay zeroes them at its init
(`FUN_801CE8CC`, `0x801CF134..0x801CF144`) and at the head of every tick
(`FUN_801CF5BC`, `0x801CF5D8..0x801CF5E4`). The jolt therefore lasts the
mode-`8` window the intro overlay takes to load: six vsyncs in a PCSX-Redux
capture of the Queen Bee ambush.

The slot-B modules' stores sit inside their tick bodies' phase arms, each on
one edge of its arm: the arm's pass, every pass the phase holds it, held
passes only (Ozma's arm 9), or a countdown window (Gilium's arm 11). The
table is `legaia_engine_cast::cast_module_rumble::MODULE_RUMBLE`, one row per
store with its gate address. Two stores move only the rates (Chaos Flare's
arm 7 to `-1`, Genocidal Cannon's arm `0x10` to `4`), Guilty Cross's arm 0
clears all five words, Ozma's spray arms draw two `rand()` inside the gate,
and Puera's arms 14 / 15 alternate their strength on the word `0x801FA0BC`.
Puera's arm 20 stores once per falling part as each lands. PROT 0924's
`0x801F7F68` block is a byte copy of PROT 0923's arm-14 block in its
inherited tail, reached by no 0924 dispatch.

The capture (`scripts/pcsx-redux/autorun_rumble_words.lua` over
`rim_elm_queen_bee_battle`) reads the words every vsync and logs each writer
site's hit: the encounter store, a monster swing on the party
(`FF / FF / 20 / 20`, then `0xFF -> 0x9F -> 0x3F -> 0` on three-vsync passes)
and a floor part (`80 / 80 / C / C`, `0x80 -> 0x5C -> 0x38 -> 0x14 -> 0`). The
emulator's pad reports no extended mode, so its actuator pair is the other
layout and the words are what the capture compares.

Port: `legaia_engine_system::rumble::BattleRumbleDecay` (the driver's block),
`BattleRumbleWrite` and the `battle_writes` table; `World::battle_rumble` (the
Battles gate) at each writer's call site, `World::tick_battle_rumble_decay`
on every battle pass, `World::apply_module_rumble` in the module runner, and
`World::encounter_rumble` on the transition's first frame. The port loads the
intro at once, so the transition holds the retail load window
(`ENCOUNTER_JOLT_VSYNCS`) before the intro's zeroing starts. Puera's arm 20
is not carried: the port runs no per-part landing.

Provenance: `see ghidra/scripts/funcs/80046a20.txt`, `overlay_battle_action_801ec3e4.txt`,
`8004998c.txt`, `801da51c.txt`, `overlay_field_battle_intro_0979_801ce8cc.txt`,
and the slot-B module dumps the table cites.

## File-API leaf cluster

The dev/retail split for sound + monster-bank loading routes the dev branch through libapi-style file primitives at `FUN_800608E0..FUN_80060A04`: `fopen` / `fseek` / `fread` / `fclose` plus a `vsync_wait` (`FUN_8005FCCC`) and a `BREAK 0x105` trap at `FUN_80060A04`. These are PsyQ kernel-call wrappers around the BIOS `A()` table - `FUN_80056738` / `FUN_80056748` / `FUN_80056768` / `FUN_80057014` / `FUN_8005ACE8` are all `jr 0xA0` BIOS dispatchers. Engine reimpl can map the entire cluster to `std::fs` + a frame-paced sleep.

## Engine-audio model - Sequencer port

The `legaia-engine-audio::Sequencer` is the runtime side of the SsAPI
sequencer cluster above. Surface mirrors `SsSeqOpen` / `SsSeqPlay` /
`SsSeqClose` / `SsSeqSetVol` without copying any Sony bytes:

| Method | Maps to |
|---|---|
| `Sequencer::new(seq, bank)` | `SsSeqOpen` - bind one SEQ + one VAB bank, allocate channel state |
| `Sequencer::tick_sample(spu)` | production playback clock - advance exactly one SPU sample (44.1 kHz) |
| `Sequencer::tick_us(spu, dt_us)` | wall-clock / per-frame poller (parity oracles, tests) - converts µs to whole samples with a carry |
| `Sequencer::set_master_vol(vol)` | `SsSeqSetVol` master |
| `Sequencer::set_loop_to(idx)` | external loop-point fallback (`_DAT_801CD2C0[i] + 0x98` repeat bit equivalent) for tracks with no in-stream markers |
| `Sequencer::stop(spu)` | `_SsSeqCtrl(mode=1)` - silences and freezes |
| `Sequencer::rewind_to(idx, spu)` | `SsSeqRewind` |

Voice allocation is the retail scan
([voice allocator](#voice-allocator--key-onoff-flush-the-middle-tier)). The
sequencer tracks `(channel, key) → voice` so the matching key-off can
shut down the right slot. Tempo events from the SEQ override the running
tempo at the event's absolute tick (matching libsnd's mid-stream
`0xFF 0x51`).

### The tempo a track actually plays at

Retail does not clock a track in samples. A tempo set - the SEQ open
`FUN_80062410` (`0x8006265C..0x80062738`) and the tempo meta `FUN_80061954`
(`0x800619D4..0x80061AF4`), which share one tail - stores an integer BPM and
installs a budget of tenths of a tick
per call, `resolution * bpm * 10 / (divisor * 60)` **rounded to nearest**
(the remainder is compared against `(divisor * 15) << 1`; a half rounds down).
The pump spends that budget once per `SsSeqCalc` and carries the overshoot,
so the rate is exact in the budget and only the rounding is lost. The
divisor `0x801CD2BC` reads `60` in every catalogued save state - the libsnd
per-vsync tick mode. (The tempo *slide* `FUN_800649B0` recomputes the same
budget with a floor rather than a rounding; no shipped track reaches it
through the engine.)

The two paths derive that BPM differently. The tempo meta truncates
`60000000 / us_per_qn` (`div` / `mflo` at `0x800619D4`). The SEQ open rounds the
**header** tempo to nearest: it increments the quotient when the remainder
exceeds `tempo / 2` (`0x800625CC..0x800625E4`). A track whose header tempo is
its only tempo plays at the rounded BPM - the battle theme `2026` (PROT
`1014`, 421052 us/qn, 142.5 BPM) opens at `143` and a budget of `191`, not the
truncated `142` and `189`. Played at the truncated rate it drifts a frame late
every hundred vsyncs against a key-on census of a battle state; at the
rounded rate `166` of its `167` notes land within a frame. `Sequencer` keeps
the header's rounding until a tempo meta fires
(`seq_calc::retail_effective_header_us_per_qn`).

So a track runs at `budget * 6` ticks a second, not at its written tempo.
Over the disc's `music_01` scores the two differ by `0.44 %` on average
(tempos weighted by occurrence); `120` BPM and every tempo whose budget divides
evenly are exact, `80` BPM plays at `80.25`, and the slow tempos the scores
end on drift furthest - `24.83` BPM truncates to `24` and plays `3.4 %` slow.
`Sequencer` plays the retail rate by default
(`seq_calc::retail_effective_us_per_qn`); `Sequencer::set_exact_tempo(true)`
plays the score as written. The port's frame is a flat 60 Hz, which is the
rate the budget is spent at here; the console's own vsync is a little under
that. Retail fires an event at the first `SsSeqCalc` after it falls due and
writes its key-on at that call's flush, so every onset lands on a vsync. The
`Sequencer` runs the same pump: once per `FLUSH_SAMPLES` it spends one vsync's
budget the way `FUN_800639A0` does (`seq_events::pump_delta_time` is the
standalone port) - a wait that outlives the budget shrinks by it; otherwise
events fire until the accumulated waits reach the budget, re-read after every
event so a tempo meta retunes the vsync it lands in, and the overshoot carries
- then writes the period's key-ons
([voice allocator](#voice-allocator--key-onoff-flush-the-middle-tier)).
With the pump, `s3_rimelm_freeroam` matches all `292` census key-ons and
`rugi` all `201`; firing each event on its own sample instead moves notes near
a vsync boundary into the neighbouring flush after any tempo change.
`set_exact_tempo(true)` keeps the sample clock at the written tempo.

**Pitch bend (`0xEn`).** The retail score uses pitch bend - the corpus sweep
(`engine-audio/tests/real_seq_expressive_events.rs`) finds thousands of `0xEn`
events concentrated in a handful of music banks - and retail **stores no
wheel**. The decoder skips the first operand unread; `FUN_8006166C` reads the
second and hands it to `FUN_80067C1C`, which scans every voice through
`FUN_80067A1C`; the handler's only writes are the cursor and the next wait. So
a bend re-pitches what is sounding and is gone, and the next note on the channel
keys at its own pitch whatever the score last bent to. Track `2026` glides
channel 0 down to wheel `0x0F` and never recentres; a port that held the wheel
played the channel's every later note nine semitones flat
(`party_battle_gobu_gobu`'s voices read `0x80E`, the port's `0x4C2`).

`FUN_80067A1C` selects by the voice's driver record, `0x801CDB50 + voice*0x36`:
the sequence, the VAB and the program. Not the channel, and not whether the note
is held, so another channel on the program and a releasing voice bend too; a cue's
record names sequence `0x21`, so a voice a cue took does not. The pitch is the
note's, through the tone's own range: `+pbmax` semitones at wheel `0x7F`, `-pbmin`
at `0`, the remainder passed to `FUN_80066E50` as `fine` in 1/128 semitones. Below
centre the arm is `key + whole - 1` with `fine + 0x7F` whatever the range, so a
`(0, 0)` tone still drops a sixteenth of a semitone under its note there. Port:
`Sequencer::bend_program`, `VabBank::bent_pitch`, over a per-voice `VoiceNote`.

A bend between a note's staging and its flush reaches the shadow pitch register
the flush writes, so that note keys bent (`VoiceNote::staged_wheel`).

A disc-wide tone census (`engine-audio/tests/real_vab_tone_attributes.rs`) pins
the ranges: the common non-zero range is 2 semitones, with a few tones at
4/12/24/40; vibrato (`vibw`/`vibt`) and portamento (`porw`/`port`) are zero on
every tone, so the voice model needs no LFO.

Channel and polyphonic aftertouch (`0xDn` / `0xAn`) are parsed but the
expressive-event sweep confirms the retail score never emits them, so they
have no consumer to drive.

**Loop points.** SEQ loop markers are read from the stream, with the count retail's
handlers keep: a Loop Start with a count (a data entry or an NRPN LSB) repeats from
the last Loop Start, an uncounted one runs on, and end-of-track stops the score, because the field
BGM attach plays with a count of `1`
([`formats/seq.md`](../formats/seq.md#loop-markers)). The rewind resets the integer
sample-clock, so the looped body re-fires on the same sample offset every pass.
`set_loop_to` is a viewer's choice to repeat a score at its end.

`Sequencer::loop_count` exposes a monotonic rewind counter (bumped on every
`rewind_to`), and `render_bgm_loop_region` (in `legaia-engine-audio`) uses it
to render one **seamless loop period** off-line: it renders until the second
rewind and returns the PCM trimmed to that boundary plus the
`[loop_start, loop_end)` sample offsets. The playhead tick alone cannot mark
the boundary - on a zero-delta EOT the tick peaks and resets inside a single
sample. The site plays the result as an `AudioBufferSourceNode` with
`loopStart`/`loopEnd` set to one true period, so minigame BGM repeats without
a seam. An off-line render has to build its SPU the way the live mixer core
does (`StreamResampler`, which every output drives: cpal, WebAudio and the
test sink): `Spu::new()` plus `set_retail_reverb()`. A bare `Spu::new()`
renders the score dry. With the reverb installed the pre-render equals the
live core sample for sample (at the interpolator's two-sample lag;
`test_sink::the_pre_render_path_matches_the_live_mixer_core`).

**Controller census.** A disc-wide sweep of every SEQ-bearing PROT entry
(`engine-audio/tests/real_seq_expressive_events.rs`) fixes which control
changes the retail score actually emits: CC7 (channel volume) and CC10 (pan)
carry the bulk; CC99 carries **only** the two loop-marker values 20 and 30
(so the loop handler drops nothing); and the loop's count is a constant 127,
carried by CC6 (Data Entry) on most scores and by CC98 (the NRPN LSB) on
`2057`, `2072` and `2073`. Retail's two handlers store it alike, so both
loop for good ([`formats/seq.md`](../formats/seq.md#loop-markers)). Notably **absent**: expression (CC11)
and reverb-depth (CC91). So per-channel volume swells and reverb sends are not
encoded in the SEQ stream - consistent with reverb being a fixed global
network (Studio C, master-on) whose per-voice send comes from the keyed tone,
not from the score ([reverb](#per-voice-reverb-send-is-the-tones-mode-bit-2)).

**Dynamic channel expression (CC7 volume + CC10 pan).** Volume and pan are
the two most-used controllers, and both are **dynamic** - the score swells
volume and pans voices around mid-note, not just at note-on (a corpus sweep
finds the majority of CC7 events fire while a note is already sounding). A
voice's volume is the sequencer path of `FUN_80067550` end to end, in retail's
order and integer steps (`Sequencer::note_volume`):

1. CC7 folded into the **velocity**: `FUN_80066308` stages `vel * chvol / 127`
   (the channel record's `+0x60 + ch * 2`) as the velocity the chain reads;
2. the head, `vel * bank_mvol * 0x3FFF / 0x3F01`, then
   `* prog_mvol * tone_vol / 0x3F01`;
3. the **sequence volume** (`SsSeqSetVol`, the record's `+0x58` / `+0x5A`)
   per side, `/ 0x7F`. The game gives every BGM sequence `107`:
   `FUN_8002614C` passes `(DAT_8007B6EC << 15) >> 16` = `(215 << 15) >> 16`
   to `FUN_80064890` for each sound-source record
   (`sequencer::RETAIL_BGM_SEQ_VOL`);
4. the tone, program and channel pans, each attenuating its far side by
   `pan / 63` or `(0x7F - pan) / 63`;
5. the square taper `v * v / 0x3FFF`.

A mid-note CC7 or CC10 re-runs the whole chain for every sounding voice on the
channel (`remix_channel`), as libsnd's re-key does.

<a id="a-sequence-volume-change-re-volumes-the-held-notes"></a>
**A sequence-volume change re-volumes the held notes.** `SsSeqSetVol`
(`FUN_80064890`) on a playing slot, and every step of its slide, runs
`FUN_80067E9C`, which writes the new `+0x58` / `+0x5A` and then recomputes
every voice the sequence owns (`0x80067F4C..0x800683A0`, the loop over the
`0x801CDB50` records matching the owner key). A note held across a summon duck
therefore comes down with the duck; it does not keep the volume it keyed at.
`Sequencer::set_master_vol` does the same at the next flush (`remix_all`).

**What the voices measure.** Every library mednafen state with a sounding
sequence voice is paired with the engine (`parity/tests/mednafen_voice_parity.rs`):
the track is read off the state itself - the owner key's sequence record holds
the score's start at `+0x04`, and the `music_01` entry carrying those bytes
under the VAB header installed in the note's slot names it (`2044` and `2063`
share a score, as do `2013` / `2071` and `2070` / `2074`) - and so are the
sequence volume (`+0x58`) and mono (`_DAT_801CE330`). Over 94 states, field,
town, battle, summon, minigame, menu and ending, every sounding sequence voice's
pitch, ADSR words, left and right volume and reverb send is one the engine
programs for that track at that volume. Two conditions are load-bearing:

- **The engine trace covers the score twice.** Channel state - a pan, a CC7 -
  carries across the loop point, so a track's second pass keys
  notes its first never does (`2009` under `cort_evil_seru_magic_mid_cast`).
  `build_pinned_track_trace` stops two loops in.
- **A ramping duck reads one step behind.** In a state captured mid-ramp the
  voices sit at the record's previous volume (`104` where `+0x58` already
  reads `103`): the SPU registers trail the staged shadow `FUN_80067E9C`
  writes by one flush. A ducked record accepts its neighbouring volume; an
  un-ducked one does not.

**The duck's volume is the level halved.** The same states pin the duck law:
each playing record's `+0x58` equals the applied audio level `DAT_8007B6EC`
halved, `105` for `210`, `103` for `207`, `80` for `161`. Every site that turns
a level into a sequence volume halves the word (`(level << 15) >> 16` in
`FUN_80019898` / `FUN_8002614C`, `sra 1` in `FUN_80026478` / `FUN_800243F0`),
so the level loses its low bit first; a `107 * level / 215` scaling floors an
even level one unit low. Port: `duck::ducked_master_vol`.

**The BGM plays the level one frame back.** `DAT_8007B6EC` is `gp+0x3D4`, the
last level applied. The per-frame driver `FUN_8001698C` compares it with the
duck cell `_DAT_8007B910` (`gp+0x5F8`) at the top of each frame, and on a
change stores the cell there (`sw a0,0x3d4(gp)` at `0x80016A30`) and calls
`FUN_8002614C(level >> 1)`, which sets every sound source's sequence volume.
The action SM steps the cell later in the same frame, so the applied level
trails it by one frame's step: a PCSX-Redux write watch over a summon
([`autorun_audio_level_watch.lua`](../../scripts/pcsx-redux/autorun_audio_level_watch.lua))
logs that one store, once per vsync of the ramp, with `+0x58` following the
applied word halved; the mednafen summon states, captured where a frame spans
more than one vsync, read the cell two or three units ahead. Port:
`AudioDirector::tick_duck` applies the level before it steps it.

**Monaural.** libsnd's mono mode (`_DAT_801CE330 == 1`, the options screen's
"Sound: Monaural") sounds each voice at the larger of its two volumes on both
sides (`0x800677F4..0x80067818`) - every voice of a mono-mode state reads
`L == R == max` - not at their average. `SsSetMono` (`FUN_80068C5C`) is a
single `sh` of the flag, and the flag's only readers are the voice-volume
paths: the key-on chain `FUN_80067550`, the channel remix `FUN_80066F4C`, the
sequence-volume set `FUN_80067E9C` and the utility key-on `FUN_8006861C`, each
with the same `sltu` / `move` fold. Nothing touches the CD input volume or
the reverb return, so in retail mono mode XA voice and FMV audio keep their
stereo image and the Studio C wet signal stays two-channel. `Spu::mono`
applies the fold at mix time (`AudioSink::set_mono`), and that is all the
Monaural row does in the port.

**Full downmix (engine-only).** The options file's `downmix_mono` (the
launcher's and the play page's "Mono output") averages the finished mix -
voices, reverb return and XA alike - into both channels
(`AudioSink::set_downmix`, applied inside the shared mixer core so the cpal
and Web Audio backends cannot diverge). It is a host output setting for
single-speaker setups, independent of the Monaural row; off is the retail
output. A one-channel output device is averaged by the cpal callback either
way.

**BGM / SFX buses (engine-only).** Retail has one SPU mix; the engine tags
each voice at key-on with the bus of whoever keyed it - a sequencer note
(`PitchPath::Sequencer`) is `VoiceBus::Bgm`, a cue key-on (`PitchPath::Cue`)
is `VoiceBus::Sfx` - and `Spu::bus_gain` scales the voice before the dry sum
and the reverb send. The config file's `bgm_volume` / `sfx_volume` (`0..=10`,
linear, level 8 = unity) set the two gains through
`AudioSink::set_bus_volumes` on both play hosts. At the default the mix is
bit-identical to the single-bus one; XA streams ride neither bus.

**Master volume (engine-only, desktop hosts).** `AudioSink::set_master_volume`
scales the finished frame - voices, reverb and XA alike - after the downmix,
`0..=100` percent of the mixer output. An output that never sets it renders at
unity, bit-identical, which is the level every parity oracle measures. The
native play window applies the options file's `master_volume` (default
`25`, `DESKTOP_MASTER_VOLUME_DEFAULT`); Legaia Explorer and the asset viewer
start their previews at the same default. The browser play page keeps the same
option on the same scale and parks the level on `WebAudioOut`'s gain node
instead (`play_page_gain`: the mix at `pct / 100`, the gain node's site trim
`WEB_MASTER_TRIM` divided back out); the minigames page and the viewer keep the
site trim alone.

**Timebase.** The production path ticks the sequencer once per SPU sample
(`tick_sample`), so the music clock is locked to the audio clock. Under
`set_exact_tempo(true)` timing is an **exact integer accumulator** (units of
`sample × ppqn × 1_000_000`; an event of delta `d` fires when the accumulator
reaches `d × tempo_us × 44100`) - no per-tick float, no long-track drift, and
bit-deterministic for the replay oracle. The header tempo is a 240 BPM
placeholder that the first body `0xFF 0x51` overrides
([`formats/seq.md`](../formats/seq.md)).

Implementation:
[`crates/engine-audio/src/sequencer.rs`](../../crates/engine-audio/src/sequencer.rs);
its unit tests use synthetic SEQs and a stubbed `VabBank`, and the disc-gated
tests named above run it over real scores.

## Engine-audio model - from-scratch SPU port

`crates/engine-audio` ports the SPU side of the audio stack as a from-scratch model. No Sony bytes; the spec is this file plus the libspu API surface and the standard PSX SPU register layout. Surface:

| Module | Maps to |
|---|---|
| [`spu::Spu`](../../crates/engine-audio/src/spu.rs) | The 24-voice mixer (one [`Voice`] per slot) + master volume + the [`spu::reverb`] network. |
| [`spu::voice::Voice`](../../crates/engine-audio/src/spu/voice.rs) | Per-voice state: sample address, loop point, pitch, ADSR, L/R volume - the libspu `SpuSetVoiceAttr` surface. |
| [`spu::adsr`](../../crates/engine-audio/src/spu/adsr.rs) | The 5-phase ADSR envelope (Attack-Decay-Sustain-Release-Off) with linear / exponential / increase / decrease modes per the standard PSX formula. Increasing phases step by the `+7..+4` (`7 - step_bits`) StepValue table; every *decreasing* phase (decay, linear/exponential release, sustain-decrease) steps by the `-8..-5` (`-8 + step_bits`) table - the two sign tables differ by one unit, so a decreasing phase driven from the increase table fades ~one step slow. The `(adsr1, adsr2)` words are read verbatim off the VAB tone metadata (a decoded tone's ADSR word equals the SPU `ADSRControl` register libspu writes at key-on - no transform). |
| [`spu::adpcm`](../../crates/engine-audio/src/spu/adpcm.rs) | Streaming SPU-ADPCM block decoder (28 samples per 16-byte block). One stateful instance per voice carries the inter-block `prev1`/`prev2` history. |
| [`spu::ram`](../../crates/engine-audio/src/spu/ram.rs) | 512 KB SPU RAM model + libspu-shaped transfer engine (`SpuRam::set_direction` / `write` / `read` + `SpuAllocator` for `SsSpuMalloc` / `SpuFree`). |
| [`vab_bind::VabBank`](../../crates/engine-audio/src/vab_bind.rs) | Bridges `psx_vab::VabReport` into the SPU: `upload(spu, alloc, report, buf)` drops every VAG body into SPU RAM through the allocator - resolving the body origin off the stream first, see [`vab.md`](../formats/vab.md#two-wrongs-that-cancel-and-the-six-entries-where-they-do-not) - and `play_note(spu, voice, prog, note, velocity)` translates a MIDI key into voice config + key-on. Pitch is the [key-on pitch law](#the-key-on-pitch-law---note-against-the-tones-center); key-on volume and pans are the `FUN_80067550` chain ([above](#voice--mixer-audible-output-critical-path)). |
| [`AudioOut`](../../crates/engine-audio/src/lib.rs) | Owns a single cpal output stream that drains the `Spu` at 44.1 kHz and resamples to the host device rate ([`host_resample`](../../crates/engine-audio/src/host_resample.rs)). Engines call `with_spu(|spu| ...)` from outside the audio thread to push voice attributes / key-on masks. |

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
  ([below](#a-key-on-is-never-deferred)).

## SFX bank + scheduler

Maps battle / field cue IDs (the `kind` byte the art-record `HitCue` / overlay scripts emit) to per-cue `SfxEntry` descriptors that describe how to fire a one-shot through the SPU. Engines populate the catalog at startup, then forward `ScheduledCue`-like requests through `SfxScheduler` which queues each request with its retail timing offset and dispatches when the per-frame tick reaches the firing frame.

`SfxBank::from_descriptors` builds the catalog straight from the disc-decoded static SFX table (`legaia_game_tables::sfx_table`): each active descriptor's `program` becomes the `program_index` and its `note` the `key`, so the cue ids `0x00..=0x63` resolve to the retail program/tone instead of a hand-authored stand-in.

**The bank those programs index is named by the cue itself.** `FUN_80065034`
calls `FUN_80068b98(vab_id, program)` *before* the program lookup, and that
repoints the libsnd current-bank globals
(`_DAT_801ce33c`/`_DAT_801ce334`/`_DAT_801ce340`) at the slot the cue's `+4`
category selects. Not "whichever VAB is open": the globals are shared with the
sequencer, so a save state sampled after a BGM note holds the music bank in
them (13 distinct VABs across the catalogue), which says nothing about where a
cue keys. Full law, the category -> slot -> PROT map and its four entries:
[`formats/sfx-table.md`](../formats/sfx-table.md#category-is-a-bank-selector-and-four-banks-are-open-at-once).

Practically, that makes the low id range emphatically **not** the scene's music VAB. The class-2 bank (PROT 0869) that the battle scene loader `FUN_800520F0` (`a1 = 2`) and the Baka init `FUN_801CF00C` stage carries a purpose-built SFX key map at **program 0**: one distinct VAG per semitone, single-note windows `min == max == 60 + i`, lining up 1:1 with the descriptor notes of the UI cue ids (`0x20` note 60, `0x21` note 61, `0x23` note 63, `0x09` note 69). The slot-0 system bank (PROT 0868) carries its own copy of that map, and it is the one the shared UI cues - which are category `0` - actually key.

A scene *music* VAB's program 0 is an ordinary melodic instrument instead - in the `town01` case two tones spanning keys `0..=68` and `69..=101`, with tones 3/5/9 empty - so those same ids would resolve there to an arbitrary instrument note or to nothing at all. The host therefore stages the two pinned SFX banks itself and fires each cue with `SfxBank::play_one_shot(spu, vab)` against the one its category names, falling back to the scene `VabBank` only when nothing staged.

| Cue ID | Meaning |
|---|---|
| `0x1A` | Generic SFX trigger ("play sound" hit cue). Catalog typically maps to per-strike weapon impact tones. |
| `0x4C` | Hit-effect visual (no sound on its own; engines that fold the visual into a synced sound use this slot). |
| `0x80..=0xFE` | Reserved per-character / per-art SFX IDs. Indexed from the per-actor `+0x9C0` table at retail. |

`SfxBank::play_one_shot` delegates to `VabBank::play_tone` - tone by explicit **region index**, the retail cue shape, not the sequencer's key-range `play_note` - for sample, ADSR and the [cue-arm pitch](#the-key-on-pitch-law---note-against-the-tones-center); the scheduler is a frame-driven queue that returns an `SfxFireBatch` per `tick_frame` call so engines can dispatch through the same `VabBank` they already wired for the BGM sequencer. A `PendingCue` with `frames_remaining = 0` fires on the next tick, so a cue queued mid-frame doesn't fire immediately and gives the host a chance to clear render state first - matching the retail timing where a `HitCue::timing_frames = 1` cue plays one frame after the strike begins.

Implementation: [`crates/engine-audio::sfx`](../../crates/engine-audio/src/sfx.rs).

### The field's scripted cues ride the retail ring

The field scripts' cues are not `PendingCue`s. Field-VM op `0x36` sub `0` and
the motion VM's op `0x09` call the ring enqueue `FUN_80035B50` with the id
straight from their bytecode, and op `0x36` sub `4` sets that slot's
countdown through `FUN_80035BAC`
([`sfx-table.md`](../formats/sfx-table.md#the-fields-producers-op-0x36-and-the-motion-vms-op-0x09)).
The engine queues each call on the world as a `SfxRingOp`;
`AudioDirector::route_world_sfx`, which both play hosts call every tick,
replays the queue onto the scheduler's four-slot ring, and the
scheduler returns due ring cues in `SfxFireBatch::ring`, apart from the router
queue. A ring id is keyed as the drainer `FUN_80016B6C` keys it: below `0x200`
through the static table and its category's bank, at or above it through the
scene's own prescript record 0 and the bank that row's `+4` names - the
side-band slot `3` in a town, staged behind the BGM from the op-`0x36` sub-`1`
request ([`sfx-table.md`](../formats/sfx-table.md#the-side-band-bank-a-field-script-selects)).

Across every scene MAN on the disc, every scripted id resolves to a row of its
own scene's bank except one: `balden2`'s scripts push `0x20B`, one row past its
eleven-row record 0, which reads the next record's header - voice count zero -
and keys nothing in retail either. `engine-scene-host/tests/field_sfx_ring_disc.rs`
is the census. No scene reaches either producer with no input in its first
4000 ticks: the sites sit behind interactions, walk-ons and timeline branches.

The static half of a field cue is mostly category `6` (the rest are category `0`),
so it keys slot `6` - PROT 0876, the field bank, which shares slot `2`'s SPU
region and which retail's field init reloads whenever a battle, a minigame or a
side-band teardown has cleared the field-bank latch `0x8007BAFC`. Both play
hosts refill that region per mode from `World::sync_sfx_residency`, so a
category-`6` cue keys PROT 0876 in the field and is silent in battle, where
retail's slot 6 is closed; the latch, the writers and the closed-slot rule are
in [`sfx-table.md`](../formats/sfx-table.md#one-region-per-mode-slot-2-and-slot-6).

<a id="a-slot-6-side-band-bank-takes-every-cue"></a>

**A slot-6 side-band bank takes every cue.** A side-band request of `3000` or
more (or `1000..=1999`) streams its bank into slot 6, over the field bank, and
when that load lands the swap poller raises `_DAT_8007BA88` (`gp+0x770`; `li v0,0x1`
/ `sw v0,0x770(gp)` at `0x80024B00..0x80024B04`, behind `s1 == 6`). While it is up
the drainer replaces every cue's category with `6` before it reads the mixer record
(`lw v0,-0x4578(v0)` / `li s3,0x6` at `0x80016CB8..0x80016CC8`), the actor tick does
the same for its emitters (`0x8002251C..0x8002252C`), and the poller acknowledges
any new side-band request without loading it (`0x800244C0..0x800244F0`). The only
writer that lowers it is the teardown, op `0x36` sub `3` (`FUN_801D8450`). So a
cutscene that requests such a bank keys its runtime rows from it whatever their
`+4` says: `vozz`'s Genesis Tree touch `P1[7]` requests `3103` (`36 01 80 1F 0C`
at `+0x5B`), pushes `0x211`, a category-`3` row of `vozz`'s record 0, and the
retail states from `vozz_tree_vahn_touch_box` on sound its two voices out of VAB
slot 6 (voice records 22 and 23, `+0x18 = 6`, with the latch at `1`); `map01`'s
story-cutscene arms request `3001` ahead of each spawn, and each of those records
tears it down before its scene change. The port keeps the latch
(`AudioState::sfx_forced_bank`, raised by the sub-`1` arm when the request resolves
to slot 6, lowered by `World::release_field_audio`); both hosts' director keys
ring cues and emitters through slot 6 while `World::sfx_forced_slot` names it.
Without it the tree's cues would read slot 3, which no longer holds the request's bank,
and the whole revival would be silent of its chimes. Retail's latch outlives a fight, in
which slot 6 is closed and a forced cue keys nothing; every shipped request is torn
down inside its own cutscene, and the port applies the latch in the field and on
the overworld only.

### The battle command surfaces' blips

Every press the battle command flow takes sounds a blip, and two producers
write them. The flow SM `FUN_801D0748` calls the cue dispatcher `FUN_8004FCC8`,
which stores `id - 1` on the ring for an id below `0x40`
(`0x8004FD9C..0x8004FE28`), so its three ids key descriptors one lower:

| Dispatcher id | Ring id | Meaning | Sites |
|---|---|---|---|
| `0x21` | `0x20` | a commit | the shared tail `0x801D20D4` (round prompt `Begin` / `Run`, the ring's `Item`, magic and Spirit arms, the arts entry's confirm), the `Attack` arm `0x801D15D0`, the attack-mode prompt `0x801D175C` / `0x801D17CC`, the target cursor's confirm `0x801D22B0`, the commit screen's `Begin` `0x801D31A4` |
| `0x22` | `0x21` | a cursor step | the target cursor's move `0x801D263C`; the highlight walk at `0x801D082C..0x801D0A40` under the cross-button command option |
| `0x23` | `0x22` | a cancel or a refused arm | the shared tail `0x801D2968` (the ring's cancel, its refused arms, the attack-mode cancel), the target cursor's cancel `0x801D2320`, the arts entry's refused directions `0x801D1EA0..0x801D1F78` and its cancel `0x801D2104`, the commit screen's `Reselect` `0x801D3054` |

The item and magic windows are list windows paged by the SCUS list kernel
`FUN_80032A44`, which writes the ring itself: `0x21` a step, `0x20` a confirm,
`0x23` a disabled row, `0x37` a cancel ([`field-menu.md`](field-menu.md)). The
item window's flow state reads the kernel's mode word `0x8007BB94` (`3`
cancelled, `2` chosen) at `0x801D17F8`, the magic window's at `0x801D1B78`.

#### Every press, surface by surface

The whole command UI, read off `FUN_801D0748` and the list kernel. The retail
column is the id on the ring (the dispatcher's argument less one, or the
kernel's own word); the port keys the same descriptor on every row.

| Surface | Press | Ring id | Site | Port cue |
|---|---|---|---|---|
| Round prompt `0x1E` | Left or confirm (`Begin`), Right (`Escape`) | `0x20` | tail `0x801D20D4` | `Confirm` |
| Flee confirm `0x32` | Left (run) | `0x20` | `0x801D1158` | `Confirm` |
| Flee confirm `0x32` | cancel or Right | `0x22` | `0x801D1130` | `Back` |
| Ring `0x28` | Up (`Item`), Right (magic), Down (`Spirit`) | `0x20` | tail `0x801D20D4` | `Confirm` |
| Ring `0x28` | Left or confirm (`Attack`) | `0x20` | `0x801D15D0` | `Confirm` |
| Ring `0x28` | a refused arm | `0x22` | tail `0x801D2968` | `Back` |
| Ring `0x28` | cancel (step back a member, or back to the prompt) | `0x22` | tail `0x801D2968` | `Back` |
| Ring, cross-button option | a direction that moves the highlight | `0x21` | `0x801D082C`, `0x801D08D0`, `0x801D0988`, `0x801D0A40` | `Cursor` |
| Attack mode `0x78` | Left or confirm (`Auto`), Right (`Command`) | `0x20` | `0x801D17CC`, `0x801D175C` | `Confirm` |
| Attack mode `0x78` | cancel | `0x22` | tail `0x801D2968` | `Back` |
| Arts entry `0x50` | an arrow the entry takes | `0x20` | `0x801D1F98` into the tail | `Confirm` |
| Arts entry `0x50` | an arrow its limb's Rot refuses | `0x22` | `0x801D1EA0`, `0x801D1EE8`, `0x801D1F30`, `0x801D1F78` | `Back` |
| Arts entry `0x50` | confirm on an entered or preseeded string | `0x20` | tail `0x801D20D4` | `Confirm` |
| Arts entry `0x50` | the advance off an exhausted gauge | none | `bne` at `0x801D20CC` | none |
| Arts entry `0x50` | cancel (drop an arrow, or leave) | `0x22` | `0x801D2104` | `Back` |
| Arts entry `0x50` | Triangle (the arts list window) | none | `FUN_801D3748` calls no cue routine | none |
| Target cursor `0x5A` | a step onto another seat | `0x21` | `0x801D263C` | `Cursor` |
| Target cursor `0x5A` | confirm | `0x20` | `0x801D22B0` | `Confirm` |
| Target cursor `0x5A` | cancel | `0x22` | `0x801D2320` | `Back` |
| Item `0x3C`, magic `0x46` lists | Up, Down | `0x21` | kernel `0x80032C74` | `Cursor` |
| Item, magic lists | Left, Right when the page flips | `0x21` | kernel `0x80032B9C`, `0x80032C68` | `Cursor` |
| Item, magic lists | confirm on an enabled row | `0x20` | kernel `0x80032D24` | `Confirm` |
| Item, magic lists | confirm on a greyed row | `0x23` | kernel `0x80032D0C` | `Buzz` |
| Item, magic lists | cancel | `0x37` | kernel `0x80032D74` | `ListCancel` |
| One-enemy sub-cursors `0x5B` / `0x5C` | a step onto another seat | `0x21` | `0x801D263C` | `Cursor` |
| One-ally sub-cursors `0x64` / `0x65` | Left, Right (a party of two or more) | `0x21` | `0x801D2BE8`, `0x801D2C78` | `Cursor` |
| The eight sub-cursors `0x5B..0x5E`, `0x64..0x67` | confirm | `0x20` | `0x801D24AC`, `0x801D2690`, `0x801D2828`, `0x801D29B8`, `0x801D2AA4`, `0x801D2D6C`, `0x801D2E5C`, `0x801D2FDC` | `Confirm` |
| The eight sub-cursors | cancel | `0x22` | `0x801D2560`, `0x801D26F4`, tail `0x801D2968` (`0x5D`, `0x5E`), `0x801D2A1C`, `0x801D2B58`, `0x801D2DD0`, `0x801D2F10` | `Back` |
| Commit screen `0x6E` | Left or confirm (`Begin`) | `0x20` | `0x801D31A4` | `Confirm` |
| Commit screen `0x6E` | Right or cancel (`Reselect`) | `0x22` | `0x801D3054` | `Back` |
| Spoils window | a level gained | `0x50` | `FUN_8004E568`, `0x8004F6E8` | `dispatch_battle_cue(0x50)` |
| Spoils window | the page presses | none | `FUN_8004E568` calls the dispatcher nowhere else but for the victory voice (`0x8004FAE8`) | none |

Four rules in that table are easy to get wrong:

- **An arrow sounds a commit.** The arts entry stores the arrow in
  `ctx[+0x1A]`, runs HUD step `0xB` and jumps to the commit tail
  (`0x801D1F80..0x801D1F98`). Step `0xB` returns ahead of its append when the
  gauge cannot pay the arrow, and the tail still runs, so an unpaid arrow
  sounds too. Only the advance off an exhausted gauge is silent: the `bne
  s0,zero,0x801D3290` at `0x801D20CC` steps over the tail.
- **The ring's Magic arm refuses three ways.** Its first test is the member's
  Ra-Seru marker `ctx[+0x25F + member]` (`beq v0,zero,0x801D2968` at
  `0x801D1420`), ahead of Curse (`+0x16E & 0x1000`, `0x801D1440`) and the
  special word's `0x200` (`0x801D1454`). A member with no Ra-Seru hears the
  refusal and the ring stays up; no empty window opens. The port reads a
  member who knows a spell as bound whatever the equipment byte holds: the
  two never part on a disc save, and the Seru cheat on a scene-picker party
  keeps its Magic arm. The Item arm's one
  refusal is the special word's `0x100` (`0x801D1370..0x801D137C`), an arena
  course rule, and `Attack`'s is three rotted limbs (`0x801D1560..0x801D156C`).
- **A list step sounds whether or not the hand moved.** The kernel's Up and
  Down arms both fall into the queue at `0x80032C74` on every path, a one-row
  list included; a page flip queues only when `top` moves (`blez` at
  `0x80032B98`, the `slt` at `0x80032C2C`). The hand wraps inside its
  eight-row page and the horizontal pad is the only way to another page.
- **A greyed row is the list build's.** The battle arm of the spell list
  builder writes a row disabled unless the spell record's `+2` carries the
  battle bit `0x4` and the caster's MP covers the discounted cost
  (`0x800310A0..0x800310D0`), so an unaffordable spell buzzes in the kernel
  and the flow state's own MP test at `0x801D1C10` never meets one. Every
  costed record of the disc's spell table carries the bit, so MP is the only
  thing that greys a spell. The item
  list greys by the descriptor's battle bit alone
  ([`battle-hud.md`](battle-hud.md#the-battle-item-window-0x3c)). The kernel writes
  its confirm word over the slot it last queued (`lh a0,0x15a(gp)` at
  `0x80032D14` / `0x80032D2C`), so a step and a confirm on one frame sound
  the confirm. A slot latched on an earlier frame has been aged to `-1` by
  `FUN_8001698C` before the kernel runs, so the overwrite keys like a push:
  the port's one cue a frame, the press winning, is the same sound.

**The windows open on row 0.** The list kernel seats a new list's hand from the
selection and scroll words `0x8007BB98` / `0x8007BB90` (`gp+0x880` / `gp+0x878`,
`FUN_80030104` at `0x800301F0..0x80030220`: the selection clamped to the last row,
the top to the selection), and writes them back every frame (`0x80032DEC`,
`0x80032DFC`). In battle the window opener `FUN_801D388C` zeroes both for every
sub-draw step whose record's second byte is `3` (`0x801D4C14..0x801D4C28`), ahead
of the step's window build: steps `5` and `7` (the ring's Item and Magic arms)
and `0x13`, `0x17`, `0x1A`, `0x1C`, `0x1E` (each target surface's cancel back to
its window). So both windows open on row 0, a greyed row included, and a cancel
off a target reopens the list on row 0, not on the row picked. The port opens
`BattleSpellSession` on row 0 and returns both windows there on a target cancel;
the pause menu's lists, which no such step resets, keep their row.

**An empty list is a text window.** With a row count of `0`, `FUN_80030104`
builds no list node: it allocates a text buffer, copies the window's message into
it and marks the window's `+0x14` as `0x80` (`0x80030130..0x800301D4`). The
kernel's count test (`0x80032AD8..0x80032AE0`) jumps a zero count straight to the
confirm read, but no window with a zero count reaches it: the walker
`FUN_80031D00` hands a node whose `+0x14` is set to the caption arm
`FUN_80035CB8` instead (`0x8003239C..0x800323BC`). So a Ra-Seru bearer with no
spell opens the battle Magic window as a text panel, and in the battle mode
the caption takes a press under the confirm **or** cancel mask as a cancel:
cue `0x37`, list mode `3`, back to the ring - Cross cannot confirm a row
there, and no string byte is ever read as a count. The field's caster picker
refuses such a caster before any list opens. The port's empty
`BattleSpellSession` backs out on either press with the list-cancel cue; the
retail-exec test `menu_list_rows::an_empty_battle_magic_window_cancels_on_either_press`
runs the builder, the allocator and one walker pass against it.

The dispatcher's de-dup word `0x8007B724` is `gp+0x40C`, the sustained cue the
drainer last keyed ([the repeat rule](../formats/sfx-table.md#a-held-sustained-cue-drops-its-repeat)).
None of the menu's cues is sustained, so it never suppresses one of these.

Every caller's id goes through the same split: `id >= 0x100` takes the
dispatcher's CD-XA arm whoever calls it. The Cort stage modules' cues `0x20A`
(968, `0x801F6AC4`) and `0x20B` (969, `0x801F6A70`) are therefore voice clips -
slot `0x21`, channels `2` / `3` - not SFX rows. Port: `World::dispatch_battle_cue`
is the whole dispatcher; the action SM's one-shots and the stage modules call
it.

The cross-button command entry (option `0x800846C8 != 0`) walks a highlight
instead of committing on a direction: `BattleCommandSession::walk_highlight`
moves the lit arm with cue `0x22` and swallows the direction, and the confirm
takes the lit arm.

The sparring tutorial adds no cue of its own. Its hook `FUN_801F6B70` runs on
the flow state a press has already committed, and neither it nor its box
emitter `FUN_801F747C` calls a cue routine, so a wrong-lesson pick sounds the
commit and nothing else.

Port: `engine-core::world::battle::command_flow::ui_cues` derives one blip per
frame from each surface's state before and after its input (the command
session, the spell and item windows, the arts entry) and pushes its ring id,
which both hosts drain through `AudioDirector::route_world_sfx`; the kernels
are `engine-battle-loop::ui_cues`, and the spell list steps through the same
`list_kernel_navigate_rows` the pause lists and the item window use. The
table's rows are pinned disc-free by
`engine-core/src/world/tests/battle_ui_cue_routing.rs`. Measured by
`engine-shell/tests/battle_ui_sfx_disc.rs` on the play window's frame body:
`Begin`, the `Item` arm, the item list's cancel and the ring's cancel each come
due on the ring and key a voice on the tick of the press.

### Sustained cues loop until the teardown releases them

A descriptor with `+3 & 0x20` is a sustained cue: the drainer keys it on voices
`7 .. 7 + n` and records `n` in `gp+0x5D0`
([`sfx-table.md`](../formats/sfx-table.md#voice-allocation-one-shots-descend-from-23-sustained-cues-ascend-from-7)).
Its sample loops (the VAG repeat flag) under a held ADSR sustain, so nothing in
the voice ends it. Two things do: the drainer's own release of the old run when
the next sustained cue keys, and the teardown `FUN_80017910`, which keys off
voices `7 .. 7 + gp+0x5D0`, clears the count and writes `-1` to `gp+0x40C`, the
latched cue id the battle funnels
[drop a repeat against](../formats/sfx-table.md#a-held-sustained-cue-drops-its-repeat).
With no run held it stores neither.
Its callers:

| Caller | Site | When |
|---|---|---|
| mode init `FUN_8001DCF8` | `0x8001DDA8` | every mode entry - the battle intro's init (`0x801CE974`), a battle's start and the field init after it |
| battle anim commit `FUN_8004AD80` | `0x8004AE68` | any actor's commit whose staged clip `+0x1DA` differs from its latched clip `+0x1DB` (`0x8004AE54..0x8004AE60`), a hit reaction's install and its hand-off to idle included ([below](#a-reactions-commits-release-the-run)); a re-commit of the same clip leaves the run sounding |
| battle tint pass `FUN_80050120` | `0x8005040C` | a monster seat (`3..=6`) in its fade arm, while the low 24 bits of its render node's `+0x74` word are non-zero |
| debug sound test | `overlay_debug_menu` | "stop all" |

So a monster's looping attack sound - the `bse.dat` row a clip's cue track rings
(cue `0x202` in a `map03` fight) - ends on the frame the next clip commits.
Port: `SfxBank::release_sustained` is the teardown over the live voices; the
anim commit raises `SfxRingOp::ReleaseSustained` in call order with the ring
writes, `AudioDirector::apply_sfx_ring_ops` runs it ahead of the frame's drain,
`route_world_sfx` runs it on the edge into or out of a battle, the battle intro's first tick queues it (the intro init's own mode init), a scene load
queues it (`World::release_sustained_sfx`), and the defeat-fade pass
(`World::tick_battle_defeat_sink`) queues it for every fading monster seat
ahead of the sink's absorb / capture gates, as the tint pass's call sits. Measured on the same harness: the `map03` fight keys
`0x202` on voice 7, the next clip commit keys it off, and no cue voice sounds
for longer than a clip.

<a id="a-reactions-commits-release-the-run"></a>
**A hit reaction's commits release the run too.** Retail has one clip channel, so the
victim's flinch, its knockdown and the hand-off back to idle are each a commit
`FUN_8004AD80`, and each latches its staged id into `+0x1DB` and tears down a held run
when that id differs from the one before. Frame-stepped from `theeder_summon_mid_cast`
with every seat's anim bytes and the drainer's latch logged
(`scripts/mednafen/drive-timeline.py --seats-out`), the three struck monsters commit their
knockdown `4` at `+881`, `+890` and `+917` vsyncs from the state, and each knockdown rings the
sustained cue `0x27A` `36` vsyncs in. Seat 3's keys at `+918` and `gp+0x40C` reads `0x27A`
with one voice held; seat 5's push at `+926` is a held repeat and is dropped; seat 3's
hand-off to idle at `+941` (`+0x1DB` `4`, staged `0`) writes `-1` and releases the voice,
so seat 4's push at `+953` keys again, and seat 4's own hand-off at `+977` releases that. The
engine plays reactions on a channel of its own, whose commits ran no teardown, so the cue
latched at the first knockdown dropped both later pushes and sounded to the cast's end:
the recording held `4.7` dB more than the engine's render in the cast's last second. The
reaction channel's commits now run the teardown against a latch both channels share
(`Actor::battle_commit_latch`, `World::commit_sustained_teardown`). On the engine's own
steps the struck seats' knockdowns commit a few ticks apart from retail's, so seat 4's
knockdown lands just after seat 3's cue and tears it down, and the engine keys three
`0x27A` where retail keys two. That is pacing, not a missing law: the three hits land a
constant `6` ticks off retail's and each knockdown rings its cue `36` vsyncs in on both
sides, while the flinches run `99`, `100` and `102` ticks where retail's run `98`, `99`
and `98`. Retail's seat 4 commits its knockdown on the vsync before seat 3's cue drains
(`+917` against `+918`), so its teardown finds nothing held; the engine's comes three
ticks after. The child run on the recording's own steps (`LEGAIA_CAST_STEP_TRACK`) leaves
those flinch ends where they were.

A dead monster's death arm runs inside a commit as well, and its staged id decides it.
For a monster at HP `0` the knockdown's ladder row writes neither `+0x1DA` nor `+0x1DC`
(`0x8004BEB4..0x8004BEE0`), so the knockdown's natural end commits the knockdown's own
id and releases nothing, unless `+0x1DC` bit 2 survived into the knockdown (the cut
commit masks `0xFC`, `0x80047A38`), when it stages `0` (`0x80047B44`) and the run is
released. The held knockdown's later passes commit that same id again.

### Retail capture of the slot-2 / slot-6 residency

The VAB slot records sit at `0x80091508 + slot * 12` (the drainer's `lui t1,
0x8009; addiu t1,t1,0x1508` at `0x80016CD8`), with the enable byte at `+0xB`;
slots 2 and 6 share the header pointer `0x8008D708`, so one header copy serves
whichever of them is open. Two probes of
[`autorun_w5b_field_watch.lua`](../../scripts/pcsx-redux/autorun_w5b_field_watch.lua)
watch the latch `0x8007BAFC` for writes, exec-break the VAB loader
`FUN_8001FC00` (`a0` raw PROT index, `a1` slot), the closer `FUN_8001FF58`, the
mode initialiser `FUN_8001DCF8` and the warp `FUN_80025980`, and sample both
enable bytes every vsync.

**Field -> battle -> field** (`retona_field_card_boot`, the step counter
`0x8007B5FC` poked to `1`, a Cross cadence through the fight; vsyncs):

| vsync | event |
|---|---|
| 174 | `FUN_8001DCF8(0x0A)` - the encounter transition; latch still `1` |
| 444 | `FUN_8001DCF8(0x0C)` with the mode word `0x14`: closes `6` (`0x8001DFB4`) and `3` (`0x8001DFBC`), latch `-> 0` at `0x8001DFC0`; slot 6's enable drops |
| 638, 674 | the battle scene loader (`ra 0x8005241C`) loads raw `0x367` (PROT 0869) into slot `2`, twice; slot 2 enabled at 675 |
| 3853 | raw `0x37B` (PROT 0889) into slot `11` at results, closed again at 3886 |
| 4252 | the field init closes `2`, `7`, `8`, `11` (`0x801D68A4..0x801D68BC`); slot 2's enable drops |
| 4379 | the field init loads raw `0x36E` (PROT 0876) into slot `6` (`ra 0x801D7034`), latch `-> 1` at `0x801D7028`; slot 6 enabled at 4437 |

Every row is the table in `sfx-table.md`, site for site.

**Field -> minigame** (`baka_fighter_entry_pretransition`; that state's resident
SCUS carries the new-game starting-bag seed, a patch site outside every audio
path): the warp `FUN_80025980` (`ra 0x800161A4`) clears the latch at `0x800259A4`
and closes nothing; `FUN_8001DCF8(0x0C)` runs from the minigame overlay
(`ra 0x801CF05C`) with the mode word `0x18`, so its close-and-clear arm - keyed on
the mode word reading `0x14` (`0x8001DF74..0x8001DF80`) - does **not** run; the
overlay then loads PROT 0869 into slot `2` (`0x801CF250` / `0x801CF288`). From
vsync 381 on, slots 2 **and** 6 are both enabled over the one region: slot 6's
header is PROT 0876's, the samples under it PROT 0869's.

**The Muscle Dome's hub** (`minigame_muscle_dome`, a retail mednafen state at mode
`0x19`): latch `0`, slot 2 **closed**, slot 6 **open**, and the shared header at
`0x8008D708` is PROT 0876's (`pBAV`, total size `0x2C090`, the same header bytes
as the field state `s3_rimelm_freeroam`). So at the dome's hub the region holds
the field bank intact and no class-2 bank at all.

**A Muscle Dome round** takes the battle residency, exactly as a field battle
does. [`run_w3a_captures.sh dome`](../../scripts/pcsx-redux/run_w3a_captures.sh)
starts from `baka_fighter_entry_pretransition` (the same seed-only SCUS as
above), re-pokes the warp's `u16` sub-id `0x8007BA34` from `4` to `5` so the
mode-24 init streams the arena (PROT 0977) instead of the Baka overlay, and
drives a Cross cadence into a round (vsyncs):

| vsync | event |
|---|---|
| 140 | the warp `FUN_80025980` clears the latch at `0x800259A4` |
| 347 | the hub runs (mode `0x19`): slot 2 closed, slot 6 open, header at `0x8008D708` PROT 0876's |
| 933 | `FUN_8001DCF8(0x0C)` from `0x80055D64` with the mode word `0x14`: closes `6` (`0x8001DFB4`) and `3` (`0x8001DFBC`); slot 6's enable drops |
| 1095, 1131 | the battle scene loader (`ra 0x800523B4`, `0x8005241C`) loads raw `0x367` (PROT 0869) into slot `2`; slot 2 enabled at 1132 |

In the round the shared header at `0x8008D708` is PROT 0869's (`pBAV`, total
size `0x2FB00`). So the class-2 bank replaces the field bank in the region for a
round, which is the port's model: `World::sync_sfx_residency` runs
`battle_init` on entering `SceneMode::MuscleDome`
([`sfx-table.md`](../formats/sfx-table.md#one-region-per-mode-slot-2-and-slot-6)).

**Engine port.** `SfxBankResidency` tracks slot 2's and slot 6's enables
separately (`slot_open`), so the Baka Fighter state - both open, slot 6 stale
(`stale_open_slot`) - is represented; the hosts stage only the bank the region
holds, so a cue on the stale slot is silent rather than played through the wrong
header. The port's dome mode is a leg and takes the battle arm.

### The banks that borrow the BGM region's tail

The port's SPU map has no room for two of retail's variable banks, so both play
hosts park them behind the current track, in the BGM region above its samples:
the reward bank (PROT 0889, slot `11`, staged when the results frame queues cue
`0x50`) and a script-selected side-band bank (slot `3`, staged while the world
is in a field-family mode). One kernel, `legaia_engine_audio::bgm_tail::BgmTail`,
holds their placement, their residency and the side-band retry memo, and both
directors drive it (`AudioDirector` natively, `LegaiaRuntime`'s SFX channel
on the browser page).

**Residency follows retail's closes, not the track.** Retail gives both banks
their own SPU base (slot `3` at `0x60010`, slot `11` at `0x6F010`,
[`sfx-table.md`](../formats/sfx-table.md#which-prot-entry-reaches-which-slot)),
and `FUN_800243F0`'s BGM stream arm loads the next track into slot `1`
(`jal 0x8001FC00` with `a1 = 1` at `0x80024678`, then `FUN_8001E54C(1, ..)` at
`0x80024780`) with no call to the VAB closer `FUN_8001FF58`. A track change
therefore leaves both banks open. What closes them is their own close: the
battle mode init closes slot `3`, and the field init `FUN_801D6704` closes slots
`7`, `8` and `11` (`jal 0x8001FF58` at `0x801D68A4` / `0x801D68AC` /
`0x801D68B4`, each `a0` a delay-slot immediate; PROT 0897, read from the
image's bytes). The kernel's rule is that pair plus the port's own placement: a
track whose samples end past a borrower's base overwrote it and drops it
(`observe_bgm_end`); one that ends below keeps it. The side-band bank leaves
with the field-family mode, and the reward bank is dropped whenever the world
is in one.

Both directors apply that one rule, including the reward bank's drop at the
field init, so it cannot outlive its battle when the field track is smaller.

**The retry memo keys on the free tail.** A side-band bank that does not fit is
not re-read every tick: the attempt is remembered against
`BgmTail::generation`, which moves only when the free tail can have changed - the
track's sample end moved, or a borrower was dropped. A door stages no bank, so
the free tail is unchanged and the memo survives a door on both hosts, as
retail's side-band request does.

The director calls `observe_bgm_end` after every track upload and before each
tail placement; the call is idempotent.

**A voice follows its bank up the tail.** A borrower's sample can still be
sounding when a track lands on it. `rikuroa`'s entry script, with flag `0x289`
up after the Caruban fight, requests side-band `2012`, starts track `2025` and
spawns P2[50], which shatters Caruban and rings cue `0x20D`. That cue is a
side-band one-shot whose sample ends on an end flag with no repeat, and the
track loads a few frames after it. Retail's slot `3` has its own base, so
the sample plays out. In the port the track overruns the bank, and a voice
left on the old span reads the track's instruments: a looped one holds for
good, which players heard as a horn looping over the scene. `observe_track`
records every voice reading a dropped span (`BgmTail::observe_bgm_end_spans`)
with its key-on count. A re-stage of the same bank in that slot moves those
voices onto the new copy at the same offset (`Voice::rebase`), so the cue
ends where retail's does. Any voice no re-stage claims is cut once the frame's
SFX routing ends, because its sample is gone.
Pinned by `engine-session/tests/rikuroa_caruban_aftermath_audio_disc.rs`.

### The scheduler under a menu-overlay screen

Retail runs the pause menu, a shop and the prize exchange at game mode `0x17`,
with the field overlay swapped out. That mode's per-frame handler `FUN_80025F74`
still calls the cue drainer `FUN_80016B6C` (`jal` at `0x80025F9C`, after
`FUN_8001698C` and `FUN_80017978` both return `0`) - the same shape as the
default handler `FUN_80025EEC`. A cue already delayed when the screen opened
therefore keeps ageing under it and fires on time.

Both hosts step the scheduler once per sim tick under such a screen, through
one session step, `BootSession::step_overlay_sfx`: the native window's frozen
arms call it as `tick_menu_sfx`, and the page's frame loop, which runs no
`tick_frame` while the field is frozen, calls it through the export
`play_tick_overlay_sfx`. Menu blips themselves fire
immediately on both.

### Minigame announcer lines are listed ahead of use

The field's CD-XA one-shots are listed at scene load
(`field_xa::scene_xa_prestage` into `World::drain_field_xa_prestage`), so the
page, which decodes a clip the bank lacks one request per frame, has them
staged before their ops. The two minigame chromes that start `FUN_8003D53C`
lines feed the same list through `World::queue_xa_prestage`:

- **Baka Fighter.** Entering the duel lists every line the chrome can start -
  the intro card's two (`XA33` channels `0x0E` / `0x0F`), the countdown's four
  (`0x0A`..`0x0D`) and the round banner's `XA32` line for this round and the
  next (`baka_fighter_chrome::announcer_xa_prestage`). Each round advance lists
  the banner line one round further (`BakaChrome::take_xa_prestage`).
- **Muscle Dome hub.** The hub starts its first-visit intro line on the same
  frame the leg opens, and the scene host drains a door warp inside the tick
  whose field step armed it, so the hub's two lines (the intro and the ROUND
  card, `muscle_ringside::hub_xa_prestage`) are listed before the door
  instead: when a scene whose MAN carries a `3E 69` warp loads
  (`field_xa::scene_minigame_door_xa_prestage` - koin1's course menu), and at
  a launcher's `World::request_minigame_warp`, whose page export stages the
  list before the next tick. Each leg's opening lists them again (a no-op
  once staged).

The native window reads a clip's span synchronously and drains the list
unread.

## XA-ADPCM

`crates/xa` decodes CD-XA 4-bit ADPCM bit-exactly: on a real cutscene track its
per-channel PCM matches an external lossless reference decode
sample-for-sample. The on-disc `.XA` / `.STR` audio is standard CD-XA Mode 2
Form 2 (read it from raw 2352-byte sectors; a 2048-byte Form-1 view truncates
it). The demuxer (`psx_xa::demux`) splits sectors by `(file_no, ch_no)` and
the group decoder reconstructs each channel. See
[`formats/xa.md`](../formats/xa.md) for the sound-group decode and [Cutscene /
STR](cutscene.md) for the interleaved A/V path.

### The CD decoder's rate converter

Decoded XA reaches the SPU's CD input at 44.1 kHz, converted by the CD
decoder, not by the SPU's per-voice Gaussian interpolator. The converter is a
fixed 7-for-6 polyphase filter: each 37.8 kHz sample enters a 32-entry
history, and every sixth one releases seven outputs, each the dot product of
the last 29 history entries with one of seven coefficient rows (the "zig-zag"
kernel, tabulated in the nocash PSX specifications). An 18.9 kHz stream is
pushed through the same filter with every sample entered twice. The rows sum
to about `0x7400` against a `0x8000` scale, so the converter passes DC at about
`0.906` (-0.86 dB), and its low-pass leaves far less image above the source
Nyquist than a two-point interpolator: a 15 kHz tone's 21.3 kHz image sits at
`0.059` of the tone through the converter against `0.439` through linear
interpolation.

The port runs this converter for every XA stream at 37.8 or 18.9 kHz
(`legaia_engine_audio::xa_resample`, inside `XaPlayback`); a stream at any
other rate keeps the linear path.

### The CD input volume

The SPU scales the CD input by its CD volume registers (`0x1F801DB0` /
`0x1F801DB2`, Q15). Legaia writes them only through libsnd `SsSetSerialVol`
(`FUN_800643C4`, register `= v * 0x102` for a `0..=127` level), from three
places:

| Writer | Level | Register | When |
|---|---|---|---|
| `FUN_8003EE7C(0)` | `0` | `0x0000` | every one-shot cue's start (`FUN_8003D53C`, before the seek) and end (`FUN_8003D764` state `8`) |
| `FUN_8003EE7C(0x75)` at `0x8003D92C` | `117` | `0x75EA` | `FUN_8003D764` state `6`, once the drive reports a read (status bit `0x20`) |
| `FUN_8002614C` / `FUN_8002657C`, the STR overlay | `0x3FFF` clamped to `127` | `0x7FFE` | a BGM volume change; a movie's start |

So every one-shot voice - arts shouts, grunts, cast voices, field voice lines,
minigame announcers - starts at `0x75EA`, about `0.921` (-0.71 dB), while a
movie's audio plays at full scale. A voice does not keep that level through an
audio-level change: the frame driver `FUN_8001698C` hands every change of the
level cell `_DAT_8007B910` to `FUN_8002614C` (`0x80016A1C..0x80016A34`), which
opens on `SsSetSerialVol(0, 0x3FFF, 0x3FFF)` (`0x80026168..0x80026174`) before it
re-sets the sequence volumes, so a summon duck still ramping when the voice starts
lifts the rest of the clip to `0x7FFE`. A frame-stepped `orb_summon_mid_cast` has the
level stepping from `180` to `161` across the first `21` vsyncs of Orb's voice, and
the recording plays it `0.74` dB over the cue gain from its second second on.
The port lifts the sounding clip on every level step
(`StreamResampler::raise_cd_volume_to_full`, from `AudioDirector::tick_duck`). The save-state library agrees: every state
holds `0x0000` (between cues), `0x75EA` (battle states with a voice up) or
`0x7FFE`. `FUN_8003EE7C(v)` is `SsSetSerialVol(0, v, v)` followed by
`SsSetSerialAttr(0, SS_MIX, 1)`; see `ghidra/scripts/funcs/8003ee7c.txt`,
`8003d764.txt`, `800643c4.txt`. The port mixes cues at
`legaia_engine_session::audio_director::XA_CUE_GAIN` and movies at unity, and
`psx_mednafen::PsxSpu::cd_volume` reads the register pair out of a mednafen
state (`mednafen-state spu` prints it). Together with the converter, a real
shout lands in the mix at `0.85` of its decoded RMS
(`engine-session/tests/xa_cue_level_disc.rs`).

## Battle arts-voice shout path (engine)

The Tactical-Arts **shout** - each character's voice clip when an art executes - is CD-XA audio,
not a VAB one-shot. Retail: the staged-animation materialiser (`FUN_8004AD80`) calls the cue
selector `FUN_8004C140(char_id, action_constant, flag)`, which picks a channel from the art's
candidate-channel pool (random, avoiding an immediate repeat) and fires the CD-XA clip player
`FUN_8003D53C(clip_slot, channel, dur)`. Clip files are per character: Vahn=`XA2.XA`,
Noa=`XA4.XA`, Gala=`XA6.XA` (16-channel short-mono banks). The SCUS cue tables are parsed by
`legaia_art::arts_voice` (`ArtsVoiceTable`); the mapping is capture-verified two ways -
PCSX-Redux call-site traces (Vahn's Somersault → XA2 channels 0/6), and recomp-runtime battle
rounds instrumented by `scripts/recomp/xa_cue_capture.py` (frame-tagged reads of the
`FUN_8003D53C` cue globals), whose per-art witnessed picks are committed as
`arts_voice::CAPTURED_ART_CHANNELS`. The captures also pin *which* first-half table variant a
live battle uses - see
[battle-action.md](battle-action.md#battle-voice-cues---the-xa30-grunt-vs-the-xa2xa4xa6-arts-shout).

The engine wires this end-to-end:

- **Cue emission** (`engine-core`): the anim commit's own two voice sites,
  run on the frame a party clip installs (`World::commit_staged_battle_anim_at_boundary`,
  kernels `legaia_engine_battle::arts_voice_cue`). The shout site calls the
  selector when the byte before the queue cursor is the known-art starter
  `0x19` (keyed on the constant behind it), or under the solo latch
  `ctx[+0x243]`; a newly learned art (staged behind `0x1A`) makes no call.
  The SpecialStarter (`0x1A`) commit dispatches its fanfare or generic line
  through `FUN_8004FCC8`. Each selector call is recorded as a
  `BattleShoutCue { cslot, action, resolved }` (`World::drain_battle_shout_cues`).
  Full rules: [battle-action-helpers.md](battle-action-helpers.md#battle-voice-cues---the-xa30-grunt-vs-the-xa2xa4xa6-arts-shout).
- **Selection** (`engine-core`): with the selector's SCUS bytes staged at
  boot (`ArtsVoiceSelectorTables`, installed by
  `World::install_retail_progression_tables`) the world runs `FUN_8004C140`
  itself (`select_arts_voice`, on the world `rand()` stream, last pick
  `gp+0xA4A` in `AudioState::arts_voice_last_channel`) and queues the clip as
  an ordinary `(clip, channel, dur)` request on `AudioState::battle_xa_cues`,
  holding the modelled drive busy for its read span as the starter does. The
  cue is then `resolved`. A disc-free world has no tables: the cue goes out
  unresolved and the director picks from its own bank
  (`AudioDirector::play_art_shout`).
  Both pickers carry the selector's one forced-channel exception: with the
  first formation id `gp+0x9F4` at `0x4F` the played channel is `0xC`
  (`0x8004C3FC..0x8004C414`). The world reads its own formation slot 0
  (`arts_voice_cue::FORCED_SHOUT_FORMATION_ID`); the director's bank is handed
  the same id each battle frame (`AudioDirector::set_shout_first_enemy_id`).
- **Bank staging** (`engine-session` boot): `read_arts_shout_bank` demuxes `XA2/XA4/XA6` per channel from the **raw 2352-byte sectors** (`psx_xa::demux` - the CD-XA subheader carries the channel number, which a 2048-byte ISO view strips), decodes each channel to mono PCM, and pairs it with the `ArtsVoiceTable` pools in a `legaia_engine_audio::ArtsShoutBank`. Disc-image boots only; extracted-directory boots leave arts silent. The browser play page stages the same files through the same calls.
- **Playback** (`engine-session` / `engine-audio`): `AudioDirector::play_xa_clip` serves a request for slot `1` / `3` / `5` out of the shout bank, cut at the starter's read span, and stages it through `AudioSink::play_xa_shout`, which mixes decoded XA into the SPU output the way the PSX CD-input path does (never through the 24 voices).

Two timing behaviours model the retail CD/XA sequencing contract: the drive's start ([`xa_start_delay`](#a-clips-start)) holds the clip silent after its request, and a request while a clip is sounding **replaces** it. There is one drive: the starter `FUN_8003D53C` mutes the CD input and re-arms the seek / filter / read sequencer for the new clip without testing the old one, so the old stream ends on the request. Callers that must not interrupt gate themselves first (the dispatcher's `FUN_8003DE7C(1)` read-span gate, the field op's busy word); the shout site does not.

`OfflineMixer` exposes the same mixing core device-free. Oracles: `engine-session/tests/arts_voice_spar_disc.rs` plays the Rim Elm spar through the real boot (tables and banks) and asserts the battle's CD-XA request sequence - item voice, Spirit line, the Somersault's first-use starter line (`XA1` channel 1), its shout (`XA2` channel `0xC` under Tetsu's formation) - and, differencing a voiced run against a bank-less one, that each clip is silent through the CD delay and then reaches the mix. `engine-session/tests/arts_shout_battle.rs` covers the unresolved (bank-picked) path; `engine-core/tests/battle_shout_cue.rs` is the disc-free cue-emission check (known art, three arts in one entry, first use, a staged selector, the silent synthetic baseline).

### The second shout trigger - the animation cue track (`FUN_800508DC`)

`FUN_8004C140` above is not the only route to a shout. A playing battle action
entry also carries its own **cue track** at `entry + 0x54` - eight `(u16 frame,
u16 cue)` pairs, terminated by `cue == 0` - which `FUN_800508DC` walks once per
animation frame, resuming from a persistent cursor in the battle actor at
`+0x1F6`. Each call fires every cue whose trigger frame the clip has reached and
parks on the first it has not. Everything it fires goes out through the cue router
`FUN_8004FE5C`. Port: `legaia_engine_battle::anim_cue` (`walk_anim_cues`),
called per animation frame by `World::step_actor_anim_cues` beside the
effect-script stepper - retail's `FUN_80047430` makes the two calls with the
same `(slot, entry, frame)` arguments (`0x800478B8` / `0x800478E4`).

A looping clip's cue track runs again every cycle. The loop is not a wrap
inside the player: at the clip's natural end the tick re-commits the
still-queued `+0x1DA` through `FUN_8004AD80`, and every commit stores `0` to
`+0x1F6` (`sb zero,0x1f6` in the delay slot at `0x8004AFD0`; a re-hit inside
the juggle window then stores `1`, so its first cue is skipped). A party
member's approach walk therefore steps once a cycle: a retail capture of Noa's
walk-in fires `0x11` three times in 33 vsyncs, on the cycle's fifth vsync.

**The walk reads the advanced cursor, so a pair on the frame count sounds as
the clip ends.** `FUN_80047430` stores the rate-advanced node cursor
(`sh v0,0x68(s5)` at `0x80047764`), runs only the loop window over it, and hands
the three walks `(+0x68 >> 4) & 0xFF` (`0x80047890..0x800478E8`) before its
natural-end test at `0x80047A48`. On the tick a clip ends, the cue walk
therefore reads the frame count, one past the last keyframe the pose holds, and
a pair authored there fires before the commit installs the next entry. Four
monster entries carry one; the ropeway monster `0x53`'s get-up is one of them,
with a single `(28, 0x17)` pair over 28 keyframes, the thud retail plays as
the monster stands on `battle_ropeway_party_noa_sonic_javelin_open`. Port:
`MonsterAnimPlayer::walked_frame` is the advanced cursor before the wrap or
clamp; the crossing tick walks the cue track on it (for a loop, the ending
cycle's walk runs ahead of the re-commit that zeroes `+0x1F6`). The hit walk
and the effect-script walk take the same frame
([the effect script](battle-action.md#the-per-action-effect-script-fun_801dea50)).

The shout band is the smallest part of the track. Most of what a fight sounds
like rides it: a party swing's entry carries `(0, 0xA7)` / `(0, 0x51)`,
`(3, 0x1A)`, `(7, 0x08)`, a walk cycle `(5, 0x12)` / `(0xB, 0x12)`, a
knockdown `(0, 0x56)`, `(5, 0x17)`, `(7, 0x17)`, a monster's knockdown
`(1, 0xF8)`. Neither the action SM nor the melee kernel emits any of these;
without the walk, a fight is silent but for the
[melee kernel's two rare sites](#what-a-normal-attack-sounds-like).

What the funnel does with each id decides where it sounds. Below `0x48` (party,
or below `0x1B`) the id enqueues as `id - 1`, a static
[`sfx-table.md`](../formats/sfx-table.md) row; `0x48..0x64` enqueues unchanged;
`0x64` and up enqueue as `id + 0x19C`, a row of the battle runtime bank
[`bse.dat`](../formats/bse-dat.md), after the funnel writes that row's `+4`
category. The category is the firing actor's render-node `+0x80` byte, which
is a **VAB slot**, not an element: battle init seeds it `7` on every node
(`FUN_800513F0`, `0x80051548`) and the battle scene loader re-seeds monsters
`7` / `8` by monster id (`FUN_800520F0`, `0x8005225C` / `0x8005234C`) - the
two `monster.snd` banks. A party cue `>= 0xA7` takes the literal `2`, the
class-2 battle bank. So a swing's `0xA7` keys PROT 0869 and a monster's
`0xF8` keys its own `monster.snd` bank.

Both hosts receive the routed ids on the field SFX ring
(`World::take_sfx_ring_ops`) and resolve ring ids `>= 0x200` against
`World::runtime_sfx_bundle`, which is `bse.dat` in battle (installed fresh per
battle by `SceneHost`, PROT 888) and the scene's prescript record 0 elsewhere.
The `monster.snd` slots `7` / `8` are staged per battle on both hosts:
`World::battle_monster_sound_banks` reads the bank choice off `FUN_800520F0`
(slot 7 = bank `min id - 1`, slot 8 = bank `max id - 1` when the formation
mixes ids, each through `FUN_8003E104`'s sector table), and the native
director and the browser page park the banks behind the BGM like the reward
bank (`BgmTail`'s monster borrower), dropping them when the battle ends.
Retail gives the two slots their own SPU bases (`0x65010` / `0x6C810`); the
port's SPU map has no room reserved there.

The voice band is per character in blocks of sixteen - Vahn `0xC8..=0xD7`,
Noa `0xD8..=0xE7`, Gala `0xE8..=0xF7`, each block ending on that character's
shout - so after the `+0x38` re-base each block lands on two clip slots:
`0` / `26` (`XA1` / `XA27`), `2` / `27` (`XA3` / `XA28`) and `4` / `28`
(`XA5` / `XA29`). The **Spirit** command's sound is this path: the commit
stages art-bank record 0 (`0x10`, installed at dynamic slot `0x11`), whose
track opens `(0, 0xC8)` - `XA1.XA` channel 0 - and whose effect script
spawns the aura (`0x07`, `0x08` and the direct `0x14`) on its first frame.
Both hosts stage those six banks with `XA30` as the battle clip set
(`BATTLE_XA_CLIP_SLOTS` in `engine-session::boot` and `web-play::play_xa`).

On a **party** seat (battle slot `< 3`) the cue-id band `0xC8..=0xFF`, minus the
single hole at `0xFA`, is the arts voice: the id is re-based by `+0x38`, which is
exactly what lifts `0xC8` to `0x100` and so puts the whole band in the `>= 0x100`
namespace `FUN_8004FE5C` routes to `FUN_8003D53C` instead of the SPU ring. Three
ids inside it are the per-character shout, and they map onto the same clip slots
the `FUN_8004C140` path uses:

| cue id | re-based | clip slot | character | XA file |
|---|---|---|---|---|
| `0xD7` | `0x10F` | `26` | Vahn | `XA2.XA` |
| `0xE7` | `0x11F` | `27` | Noa | `XA4.XA` |
| `0xF7` | `0x12F` | `28` | Gala | `XA6.XA` |

Those three, and only those three, get a **two-take coin flip**: one BIOS `rand()`
draw and `id + 0x38 - (r % 2)`, so the shout alternates between channels `7` and
`6` of the character's bank. They also bump a per-character tally at the live
`0x414`-stride record's `+0x98`, before any gate, and they honour a mute bit at
record `+0xF8 & 0x2000` that suppresses the shout outright.

The coin flip is further conditional on the CD being **free**. While a load is in
flight (`_DAT_8007BC20 != 0`) no XA stream can start, so the shout degrades to a
fixed SPU ring cue through `FUN_8004FCC8` - and the roster mapping there is not
monotonic: Vahn `0x56`, Noa `0x62`, Gala `0x5C`.

Cue ids below the band (and `0xFA`, and every id on a monster seat) route
unchanged except for a `+1` nudge when the entry's staged anim id is exactly
`0x12`; on a party seat whose record carries the `0x2000` bit that nudge becomes a
**suppression** for ids `>= 0x4D`. Source: `ghidra/scripts/funcs/800508dc.txt`
(disassembly).

### CD-XA voice-clip dispatchers and static cue census

Two SCUS entry points drive CD-XA voice/clip playback off the clip descriptor
table at `0x801C6ED8` (stride 8; `[+4]` = slot-valid flag, `[+0]` = the
descriptor word copied into the CD-read staging window):

- `FUN_8003D53C(clip_id, chan, dur)` - one-shot clip player. `clip_id` is the
  descriptor slot, `chan` the CD-XA channel inside that clip's interleave, `dur`
  the physical read span (clamped `<= 0x2A30`). Issues CD command `2`
  (see `ghidra/scripts/funcs/8003d53c.txt`). One request reads from inside
  its file: clip `0x13` on channel `2` moves the `CdlSetloc` position `0x10`
  sectors past the file's start (`0x8003D670..0x8003D690`), and the stop point
  is taken from the moved start. That request is Plasma Strike's voice
  ([the moved start](#plasma-strikes-voice-starts-inside-its-file)).
- `FUN_8003EAE4(_, clip_id)` - **seek-ahead** to one descriptor slot: it
  issues `CdlSetloc` (`a0 = 2`, the slot's MSF) and then `CdlSeekL` (`li
  a0,0x15` at `0x8003EB68`), sets the drive-state word `gp+0x908` to `1` and
  records the slot in `gp+0x890`. It installs no callback and issues no read,
  so nothing plays: it parks the head on the file a following one-shot will
  read. `gp+0x890` has no reader on the disc. Its first argument is unused
  (see `ghidra/scripts/funcs/8003eae4.txt`). Most callsites pass a
  compile-time literal `clip_id` - see the streamed-cue census below, which is a census of seeks.
- `FUN_80019794(clip_id)` - SCUS wrapper around `FUN_8003EAE4`: a resumable
  five-state starter SM (state word `0x8007B9C8`, jump table `0x800103E4`) that
  arms the CD-busy byte, stops any in-flight read (`FUN_8003DE7C`), issues
  `FUN_8003EAE4(0, clip_id)` and finishes via the `CdSync`-shaped wait
  `FUN_8003F2B8(1)`. Returns 1 while in progress, 0 once the seek has
  settled. The field overlay is its only caller (both sites below).

#### The cast voice in the engine

A Seru cast's voice is the paged slot-B module's own `FUN_8004FCC8` head cue
([`cast-module.md`](cast-module/cast-voice.md#the-casts-own-cd-xa-voice)). The engine
scans it off the module's bytes at the arming seam
(`legaia_engine_battle_vm::battle_cast_cue::module_head_cue`), runs the dispatcher's
CD-XA arm with its two gates (`admit_voice_cue`; the `ctx[+0x276]` side-band
stage is `0` on a resident side-band, and `FUN_8003DE7C(1)` is a data stream
read in flight, which the port has only for the side-band read's stand-in:
[a sounding clip does not hold it](cast-module/cast-voice.md#the-casts-own-cd-xa-voice)) and raises the starter triple on
`battle_xa_cues`. Neither host decodes the seventeen voice files up front: a
`(slot, channel)` the clip bank lacks is read from the file's first sector to
the starter's stop point and that one channel decoded
(`XaClipBank::decode_channel_span`, `read_span_sectors`), kept under
`LAZY_CLIP_CAP` - the native director off the disc image
(`AudioDirector::set_xa_lazy_source`), the play page's director by deferring
the request (`XaStageRequest`) until the page has served it through a
`play_xa_stage_requests_json` / `play_xa_install_span` round trip over the disc
bytes it holds. The per-host wiring is on
[`host-drift.md`](../tooling/host-drift.md#the-cast-voice-leg).

#### The clip-table writer - `FUN_801CFA78` (PROT 0895 `init.pak`)

The filler is not in `SCUS_942.54` and not baked into any disc file - it lives
in the **boot init overlay**, PROT entry 0895 (`init.pak`, CDNAME-labelled
`bat_back_dat`), which links at the slot-A base `0x801CE818`. Base recovery is
capture-free: the blob's own format strings (`\XA\XA%d.XA;1` at file `+0x124`,
`xa %s` `+0x134`, `not xa file %d` `+0x13C`, `\LEGAIA\MOV\MV2.STR;1` `+0x14C`)
are addressed by the code as `0x801CE93C`/`0x801CE94C`/`0x801CE954`/`0x801CE964`,
all four consistent with `base = 0x801CE818`, and every internal `j`/`jal`
resolves in-file under that base.

`FUN_801CFA78` (file `+0x1260`) fills all 34 slots at boot:

1. Zero-clears every slot's `+4` length word (loop from slot 33 down) and the
   counters `_DAT_8007BC20` / `_DAT_8007BBF8`.
2. For `i = 0..=0x21`: `sprintf(buf, "\XA\XA%d.XA;1", i+1)` (`FUN_800567B8`),
   debug-log `xa %s` (`FUN_800567A8`), then ISO9660 directory lookup
   `FUN_8005DBB4(&file_info, buf)` - the CdSearchFile-shape resolver that fills
   `{msf[3], size}` from the disc directory (its per-directory `CdlFILE` cache
   at `0x801CAE08` is why a title capture shows the `XA` directory resident).
3. On success, stores the three BCD-MSF bytes at slot `+0..+2` (byte `+3` stays
   zero) and the byte size at `+4`, then increments `_DAT_8007BBF8`. On a miss
   it logs `not xa file %d` and retries (retry budget 4; the retail flag
   `_DAT_8007B8C2` gates an immediate-retry variant).
4. After the loop, one extra lookup of `\LEGAIA\MOV\MV2.STR;1` - a dev-disc
   path that misses on the retail layout; it only re-targets the directory
   cache.

Caller: the init overlay's boot tick at `0x801CF500` (phase word == 3, one-shot
guarded by `_DAT_8007B868`), followed by `FUN_8003F120`. Three consequences:
the table is byte-exact against the disc's `XA/XA1.XA..XA34.XA` in a title
capture because it is *built from* the ISO directory at boot (slot `i` = file
`XA<i+1>.XA` by constructed name, not directory order - the raw directory is
alphabetical: `XA1, XA10, XA11, ...`); no `XA` filename exists anywhere in
SCUS because the names are `sprintf`-generated inside the overlay; and a disc
relayout stays safe because no absolute XA LBA is stored anywhere on the disc
(see [`formats/disc.md`](../formats/disc.md)).

#### One-shot cue census (`FUN_8003D53C`)

Byte-level `jal` sweep over `SCUS_942.54` + the full static-overlay corpus
(a decoded `jal` target is a property of the bytes - see
[`call-target-integrity.md`](../tooling/call-target-integrity.md)), deduplicated
against PROT entry over-read: a site only counts for the entry whose **true
extent** (`next_start_lba - start_lba`) contains it, because consecutive
entries' extraction footprints over-read into each other (the field-overlay
file carries PROT 0898's bytes from `+0x25000`, the slot-machine file carries
PROT 0976's from `+0x6000` - see
[`dump-corpus-integrity.md`](../tooling/dump-corpus-integrity.md)). Every
"field" hit above `+0x25000` and every "slot machine" `FUN_8003D53C` hit is
such an alias. The per-character-voice site sometimes cited as `0x8020a264` is
the same double-shift (PROT 0897 file `+0x4A264` mapped at `0x801C0000`); it is
battle-overlay VA `0x801F3A7C`.

**Literal `(clip_id, chan, dur)` cues** (`clip_id` = `0x801C6ED8` slot; slot
`i` = `XA<i+1>.XA`):

| clip | chan | dur | context | callsite |
|---|---|---|---|---|
| `0x10` (XA17) | `7` | `0x135` | scripted-scene fixed voice | field 0897 `0x801D509C` |
| `0x1D` (XA30) | `0` | `0x26` | normal-move grunt | battle 0898 `0x801EEB44` |
| `0x1D` (XA30) | `4` | `0x2E` | normal-move grunt | battle 0898 `0x801EEB44` |
| `0x1D` (XA30) | `6` | `0x1A` | normal-move grunt | battle 0898 `0x801EEB44` |
| `0x20` (XA33) | `1` | `0x36` | Baka Fighter duel line | 0976 `0x801D04EC` |
| `0x20` (XA33) | `2` | `0x45` | Baka Fighter announcer | 0976 `0x801D3968` |
| `0x20` (XA33) | `3` | `0x6D` | Baka Fighter announcer | 0976 `0x801D38E4` |
| `0x20` (XA33) | `4` | `0x35` | Baka Fighter announcer | 0976 `0x801D38A0` |
| `0x20` (XA33) | `5` | `0x39` | Baka Fighter announcer | 0976 `0x801D39BC` |
| `0x20` (XA33) | `8` | `0x4A` | Baka Fighter announcer | 0976 `0x801D1264` |
| `0x20` (XA33) | `9` | `0x4E` | Baka Fighter announcer | 0976 `0x801D0DF4` |
| `0x20` (XA33) | `0xA` | `0x46` | Baka Fighter announcer | 0976 `0x801D2220` |
| `0x20` (XA33) | `0xB` | `0x4D` | Baka Fighter announcer | 0976 `0x801D2258` |
| `0x20` (XA33) | `0xC` | `0x5A` | Baka Fighter announcer | 0976 `0x801D22FC` |
| `0x20` (XA33) | `0xE` | `0x3F` | Baka Fighter announcer | 0976 `0x801D5A50` |
| `0x20` (XA33) | `0xF` | `0x76` | Baka Fighter announcer | 0976 `0x801D5A98` |
| `0x1F` (XA32) | runtime (`0x801DBF8C`) | `0x48` | Baka Fighter duel line | 0976 `0x801D5CC4` |

Machine-readable form: `legaia_art::arts_voice::STATIC_XA_CUES`.

**Runtime-derived cues** (operands computed; the pair is named by its decode
rule):

| caller | clip_id | chan | note |
|---|---|---|---|
| `FUN_8004C140` arts shout | char `*2-1` = `1`/`3`/`5` | per-art pool pick | XA2/XA4/XA6; sites `0x8004C45C`/`0x8004C5B4`; parsed by `arts_voice` |
| `FUN_8004FCC8` / `FUN_8004FE5C` jingle | `(id-0x100)>>3` (odd slots 1/3/5 remap to `0x1A`/`0x1B`/`0x1C`) | `(id-0x100)&7` | dur `(u16[0x800788B8+n*2]*0x3C+99)/100`; sites `0x8004FD74`/`0x8004FF18` |
| `FUN_8004AD80` Hyper fanfare | char `*2` = `0`/`2`/`4` (XA1/XA3/XA5) | per-art pair, `rand()%2` flip | anim-`0x1A` block via the jingle queue; pinned in [battle-action.md](battle-action.md); mirror `legaia_art::hyper_fanfare` |
| `FUN_8004AD80` Super/Miracle fanfare | char `*2` (same banks) | `1` (generic, ids `0x101`/`0x111`/`0x121`) | Super-mark / scratch-word branch of the same block |
| anim cue track (`FUN_800508DC`) | `(cue+0x38-0x100)>>3` | `(cue+0x38)&7` | party cue ids `0xC8..=0xFF`; Miracle finisher witnessed at `0x12D` = XA29 ch 5 |
| field-VM XA opcode, `dur != 0` | `op>>3` | `op&7` | site `0x801E0420`; operands are per-scene MAN script literals |
| per-character voice | `char_byte + 0x19` = `0x1A`..`0x1C` (XA27..29) | `0` | dur `0x5A`; battle 0898 `0x801F3A7C` |
| debug sound-test | menu variable | menu variable | site `0x801CEF48` (overlay 0971) |

The field-VM opcode operands (`op>>3`, `op&7`) live in the per-scene MAN
scripts, which are disc-sourced and outside the committed dump corpus, so those
cues stay named by their decode rule. The arts-shout channel is a runtime pool
pick; the Hyper-fanfare channel pair and the Super/Miracle generic ids are
compile-time immediates of `FUN_8004AD80` (Confirmed - disassembly + recomp cue
captures; the full per-art table lives in
[battle-action.md](battle-action.md#battle-voice-cues---the-xa30-grunt-vs-the-xa2xa4xa6-arts-shout)).

#### Streamed cue census (`FUN_8003EAE4` / `FUN_80019794`)

Same sweep + dedupe. None of these rows plays audio: command `0x15` is
`CdlSeekL`, not a play command, so each row parks the drive on the file named
and the voice itself is a later `FUN_8003D53C` one-shot on the same slot. The
scripted-scene program shows the pairing in two consecutive states -
`FUN_80019794(0x10)` in state `0x16`, then `FUN_8003D53C(0x10, 7, 0x135)` in
state `0x17` - and the battle selector and the summon modules both store `0`
into the drive-state word `_DAT_8007BC20` straight after the call, so a seek
never reads as a clip in flight. The world-map-render (0901) and gameover
(0902) raw hits are pure over-read aliases - neither overlay seeks of its own.

| clip | file it seeks to | context | callsite |
|---|---|---|---|
| `0` (XA1) | slot-machine file | casino slot machine entry | 0975 `0x801CF0AC` |
| `0x1F` (XA32) | Baka Fighter duel-line file (the `0x801D5CC4` one-shot's) | duel start + round restart | 0976 `0x801CF6CC` / `0x801CFD90` |
| `0x21` (XA34) | long battle file | battle actions `0x2E`/`0x2F` | battle 0898 `0x801EBDD4` |
| `0x800787AF` table (heroes `0x08` = XA9) | battle voice file | `FUN_801E295C` SM state `0x6E` | battle 0898 `0x801E4F40`; same table in SCUS `FUN_8004DA00` |
| `(char-1)*2` = `0`/`2`/`4` (XA1/3/5) | per-character long bank | `FUN_8004DA00` battle seek selector | SCUS `0x8004DAFC` |
| `char + 0x19` = `0x1A`..`0x1C` (XA27..29) | per-character voice file | `FUN_8004DA00` (spell-table class `< 0x14`) | SCUS `0x8004DB70` / `0x8004DBC4` |
| `7` (XA8) | fallback battle file | `FUN_8004DA00` (other spell classes) | SCUS `0x8004DB9C` |
| `0x10` (XA17) | scripted-scene voice file | scripted-scene program state `0x16`, ahead of the state-`0x17` one-shot | field 0897 `0x801D4FCC` via `FUN_80019794` |
| `op>>3` | MAN-script literal | field-VM XA opcode, `dur == 0` path | field 0897 `0x801E0430` via `FUN_80019794` |
| `7` (XA8) | Ra-Seru summon file | summon overlays 0903/0904/0905/0906/0907/0908 | each at its own `0x801F6Cxx`-`0x801F71xx` site (slot-B base `0x801F69D8`) |
| `6` (XA7) | summon file | PROT 0909 (outside the static corpus; head decoded from PROT.DAT) | 0909 file `+0x218` |
| `0x11` (XA18) | attack-art stager file | stagers 0924/0925/0926 | 0924 `0x801F6C80`; 0925/0926 file `+0x240` |
| `0xE` (XA15) | high-summon / evil-god file | summons 0927..0934 | each at its own `0x801F6Cxx`-`0x801F6Dxx` site |

The three SCUS rows all belong to one resident selector, and it is not called
from anywhere: `FUN_8004DA00` is the `+0x08` tick of the
[static actor template](../reference/functions/runtime-libs.md#static-actor-templates)
at `0x800767F4`, which the battle scene-loader `FUN_800513F0` spawns into the
system actor pool as its last act (`0x80051D3C`). So the party seek selector
is a per-frame pass that goes resident when the battle loads and stays up for
its duration, seeking at most once per action behind the `_DAT_8007BDB0`
latch. Its side-band gate declines while the context's `+0x276` stage byte is
**non-zero** (`beq v0,zero` at `0x8004DA50` continues on zero), the same
polarity as `FUN_8004FCC8`. The port keeps the choice
(`legaia_engine_audio::battle_voice`) as `REPLACED-BY` the pre-decoded clip
bank: with no drive there is no seek latency to hide.

The field-VM XA opcode thus has **two shapes**: a non-zero third operand plays
one channel one-shot (`FUN_8003D53C(op>>3, op&7, dur)`); a zero operand seeks
ahead to the clip (`FUN_80019794(op>>3)`) and plays nothing. The engine queues
the first shape on the field XA queue both hosts drain in their field SFX
routing (`World::push_field_xa_cue`, `engine-core::world::field_xa`), the same
queue the scripted-scene programs' voice state feeds. The seek reads nothing in
the engine, but its starter's stepping still holds the script
([script-vm](script-vm.md#the-seek-ahead-holds-the-script)).

## What a normal attack sounds like

The plain melee swing is the most common sound in a fight, and it is **one of
two** emissions from one routine, selected by the `_DAT_8007BD84` word.
`FUN_801EC3E4` (battle overlay 0898, the melee roll pair) calls:

- `FUN_8003D53C(0x1D, chan, dur)` at `0x801EEB44`, the **XA30 grunt** - three
  arms select `(0, 0x26)` / `(4, 0x2E)` / `(6, 0x1A)` off the seat's 1-based
  character id, the same character-indexed channel spacing the XA2/XA4/XA6
  shout banks use. `XA30.XA` is a ten-channel mono 37.8 kHz bank of ~1.5 s
  clips; `dur` cuts Vahn's to `0x26` vsyncs. The seat here is `s6`
  (`0x801EEA70 andi a0,s6,0xff`), not the `s4` seat the sting uses. Taken
  while `_DAT_8007BD84` is **zero** - every ordinary battle, see the writer
  census below - and further gated on the voice pass's in-flight level
  (`0x801EEAB8 slti v0,v0,0x2` over `_DAT_8007BC20`, so a level of `2` mutes
  the grunt while `1` does not) and on a per-strike equality: `s7` must be
  non-zero and equal the `s4` actor's `+0x1F3` (`0x801EEA88` / `0x801EEAA0`).
  `s7` is the staged pose byte the routine later commits to `+0x1DA`
  (`0x801EEC6C`); fourteen definitions reach the compare and only one of them
  (`0x801EC884`) loads `+0x1F3`, so this is a real per-strike condition and
  not a latch that always passes. `+0x1F3` is the defender's **block** entry
  (tag `0x0B`, [monster-animation.md](../formats/monster-animation.md#action-tags-and-the-0x1ef-reaction-map)),
  so the grunt is the sound of a strike being blocked: a swing that commits
  the flinch or the knockdown is silent here, which is what a capture of
  ordinary swings measured
  ([battle-action.md](battle-action.md#the-sound-a-melee-swing-makes-and-which-half-of-it-the-port-has)).
  Tabulated under the [one-shot cue census](#one-shot-cue-census-fun_8003d53c).
- `FUN_8004FE5C(0x10C, cat)` at `0x801EEBE8`, the cue router, with the
  **target's** index as `cat` (`s4`, the attacker's `+0x1DD`). `0x10C` is
  above `0x100`, so for a party target it takes the router's **XA voice**
  leg - clip `(0x0C >> 3) = 1` remapped to `26`, channel `0x0C & 7 = 4`, i.e.
  `XA27.XA` channel 4 (an eight-channel *stereo* bank of 2.4-4.5 s clips; the
  duration table entry `373` covers the whole clip) - and for a monster target
  the high ring leg (`id + 0x19C = 0x2A8`). Taken while `_DAT_8007BD84` is
  **non-zero** (`bne v0,zero,0x801EEB70` at `0x801EEAC8` jumps over the
  grunt), and further gated on the attacker's clip being a plain action-table
  entry and - inside the router - no data stream read in flight
  (`FUN_8003DE7C(1) == 0`, `0x8004FE9C`). The grunt arm has its own CD gate:
  the drive word `_DAT_8007BC20 < 2` (`0x801EEAA8..0x801EEAB8`), so a block
  inside a sounding one-shot grunts nothing.

Both are `see ghidra/scripts/funcs/overlay_0898_801ec3e4.txt` (disassembly,
not the C). The word decides, never the order: after the grunt the routine
re-reads `_DAT_8007BD84` at `0x801EEB60` and, still zero, skips the cue at
`0x801EEB68`, so one strike never attempts both. Neither is the ordinary
impact sound: an unblocked swing reaches neither site. What a swing sounds
like is the playing clip's own cue track - see
[the animation cue track](#the-second-shout-trigger---the-animation-cue-track-fun_800508dc).

**`_DAT_8007BD84` is a pointer, and its writers are enumerable.** A sweep in
every reference form (`lui`-absolute, `lui`+`addiu`/`ori` materialise, literal
word, and the `gp`-relative `0xA6C(gp)` that an absolute-only scan cannot see -
zero hits in that form) over `SCUS_942.54`, all 1233 `PROT` entries and the
extracted overlay images finds exactly **three** stores: `0x8004D658` and
`0x80056080`, both `sw zero` (the per-frame actor pass `FUN_8004CE2C` and the
battle setup `FUN_80055B6C`), and one non-zero store at PROT 0940 file `+0xCA0`
= `0x801F7678` under that slot-B module's base `0x801F69D8` - the Cort "Mystic
Shield" stager, storing the `FUN_80021B04` effect handle it just spawned.
`FUN_8004CE2C` then *dereferences* the cell (`0x8004D548`, writing `+0x56` and
`+0x72`, reading `+0x10`) and consumes it - `0x8004D658` clears it in the same
block that fires cue `0x10D`. So the cell holds an effect-instance handle, and
an ordinary party swing - which pages in no capture-class module - reads it as
null. Callers that treat it as a mode flag (the melee selector here, and the
damage finisher's enemy-defender halve) are testing that handle for null.

**Port.** `World::fire_melee_impact_cue` is the producer: the selector on
`MonsterAiState::flag_bd84`, the grunt request or the routed `0x10C`, a
modelled busy window of `dur` vsyncs for the router's drive gate, and the
`0x800788B8` table off the user's SCUS. Both hosts play it. The native window
demuxes `XA27` / `XA30` into a `legaia_engine_audio::XaClipBank` at boot
(`read_battle_xa_clip_bank`) and `AudioDirector::play_xa_clip` mixes the
requested `(slot, channel)` PCM, cut at the retail read span, through the same
XA path as the arts shouts. The browser page's `web-play` `play_xa` demuxes
the raw sectors the page slices out of the visitor's own disc bytes into the
same banks and plays them through `WebAudioOut::play_xa_shout`. The monster
leg's `0x2A8` resolves to a `bse.dat` row keyed through the struck monster's
`monster.snd` slot (7 / 8), which both hosts stage per battle. A Seru cast's
own voice also sounds on both hosts ([above](#the-cast-voice-in-the-engine));
what both decline is the cast-audio dispatcher's separate cue band, which no
measured retail cast raises
([`host-drift.md`](../tooling/host-drift.md#the-cast-voice-leg)).

`FUN_8004DA00`, the resident per-frame selector `battle_voice` ports, hands
its clip to `FUN_8003EAE4`, which seeks the drive to the clip file (`CdlSeekL`,
`li a0,0x15` at `0x8003EB68`) and raises `gp+0x908` / `gp+0x910` / `gp+0x890`.
Those three cells do not drive playback. The CD-callback sequencer is
`FUN_8003D764`
([`functions/script-vms.md`](../reference/functions/script-vms.md)); it
dispatches solely on the state ring `gp+0x928`, and the only writer of `gp+0x928`
is `FUN_8003D53C` (`0x8003D6F4`, `0x8003D724`), which also registers the
callback. `FUN_8003EAE4` never writes `gp+0x928` - it only *reads* it, as an
entry gate that makes the whole routine a no-op while a clip is already armed
(`0x8003EAE4 lw v0,0x928(gp)` / `0x8003EAF8 bne v0,zero,<epilogue>`). Of its own
three cells, `gp+0x908` is read widely as a "streamed clip busy" level (the
grunt gate above is one reader), while `gp+0x910` and `gp+0x890` have **no
reader anywhere** in SCUS or the 1233 PROT entries - every access to them on the
disc is a store. So `FUN_8003EAE4` alone is a seek plus bookkeeping; without a
`FUN_8003D53C` arm nothing streams. The engine models the busy level and has no
drive to seek.

## Audio-trace parity oracle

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
| CD input | every library mednafen state | CD audio enable, CD input volume, CD reverb send ([above](#the-cd-input-enable-volume-and-reverb-send)) | exact per state (`parity/tests/cd_input_parity.rs`) |

### Capture shapes and the trace record

The retail side has two capture shapes with one `AudioTraceFrame` JSONL wire
format:

1. **Single-cycle snapshot** lifted from a mednafen save state's `SPU` section via `psx_mednafen::PsxSpu` (24 voice records, master volume sweep, voice-on/-off masks, reverb registers, 512 KiB SPU RAM). One `.mc{slot}` save → one retail `AudioTraceFrame`.
2. **Multi-frame trace** captured by [`autorun_audio_trace.lua`](../tooling/pcsx-redux-automation.md#runtime-probes-lua-autorun) inside PCSX-Redux and decoded offline into JSONL by [`extract_audio_trace_from_sstates.py`](../../scripts/pcsx-redux/extract_audio_trace_from_sstates.py), compared frame by frame via [`first_audio_trace_divergence_multi`](../../crates/parity/src/audio_trace_oracle.rs).

PCSX-Redux's Lua API does not expose the SPU register file
(`SPUInterface::lockSPURAM` is C++-internal), so the probe calls
`PCSX.createSaveState()` each vsync, walks the ~20 MiB protobuf slice in place
via FFI and writes only the ~600 KiB SPU sub-message, which keeps GC pressure
from disrupting `GPU::Vsync` delivery (the `readAt(2 MiB)` caveat in
[`pcsx-redux-automation.md`](../tooling/pcsx-redux-automation.md)). The schema
is PCSX-Redux's `src/core/sstate.h` + `src/spu/types.h`.

The engine side runs a standalone `legaia_engine_audio::Spu` + `Sequencer`
alongside a headless `BootSession::tick` (a real cpal `AudioOut` cannot open in
CI), sampling voice / master / reverb state after each frame. A private
`TraceBgmDirector` owns that `Spu` the way `AudioDirector` owns the cpal
one, takes the
[cold scene-entry sequence](#the-cold-scene-entry-sequence-and-what-each-missing-step-sounds-like),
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

- Library: [`legaia_parity::audio_trace_oracle`](../../crates/parity/src/audio_trace_oracle.rs) - `build_engine_audio_trace`, `load_runtime_audio_trace_from_save`, `load_runtime_audio_trace_jsonl`, `first_audio_trace_divergence`, `first_audio_trace_divergence_multi`, JSONL round-trip.
- CLI (an `oracles` feature build of `legaia-engine`): `legaia-engine audio-trace --scene NAME` (explicit), `--scenario LABEL` (single-snapshot vs `.mc{slot}` SPU), `--retail-jsonl PATH` (multi-frame vs PCSX-Redux capture), `--per-voice`, `--retail-keyon-csv`.
- Disc-gated tests:
  - [`audio_trace`](../../crates/parity/tests/audio_trace.rs) - auto-discovers scenarios with both `expected_active_scene` and an on-disk `.mc{slot}` save.
  - [`audio_trace_multi`](../../crates/parity/tests/audio_trace_multi.rs) - same scenario walk but skips unless `LEGAIA_AUDIO_TRACE_JSONL_DIR` points at a directory containing `<label>.jsonl` files from the PCSX-Redux probe.

### Why `converged` is not the audio oracle's fidelity measure

**Audible means a non-zero envelope, on every emitter.** Mednafen's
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

### Which channel differs first on the per-vsync comparand

None of the global channels does, once both sides play the same track.

**Pair by the loaded track, not by the scene.** An engine `--scene town01`
trace plays the id that scene's prescript selects, global `2016`. A retail
capture taken in `town01` can hold a different track: one such capture holds
`_DAT_8007BAC8 = 2000`, the overworld theme, because the save reached the town
by chaining forward from the world map (`0x8007BA9C` / `0x8007BC64` both read
`990`, the pool's first entry). `0x8007BAC8` names the track the scripts
asked for; the scene does not - and in this capture neither does the word.
Its field-BGM source holds `2064` (sound-test #64, the opening's act 2),
playing, under the `2000` word ([the audio state
sweep](#the-audio-state-sweep), `s2_rimelm_town01`), so the pairing below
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
([above](#per-voice-reverb-send-is-the-tones-mode-bit-2)), so a battle bank's
dry hit tones leave their voices out of `EON`.

The voice-count rows measure the window. The engine trace starts a track at
tick 0; a retail save is frozen somewhere inside it. Decoded straight from the
SEQ, track `2000`'s note concurrency peaks at **9** over the first 4.3
seconds, 14 by 15 seconds, and **19** over the whole piece - the retail
capture's maximum. Nothing is dropped on the way: with trace logging on, the
sequencer's three note-drop paths (no tone for the program/key, tone not
playable, no voice free) fire **zero** times across the 60-second window.

### Comparing per voice

`first_audio_trace_divergence_multi` asks whether some engine frame's mask
*covers* a retail frame's, which two windows taken at different moments of the
same track can fail while playing identically. The per-voice comparison
([`compare_voice_allocation`](../../crates/parity/src/audio_trace_oracle.rs),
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

### Align the windows before comparing them

An engine trace opens its track at tick `0`; a capture sits wherever the
playthrough parked it. Pairing frame 0 of each compares two different bars of
one piece.

[`best_alignment_offset`](../../crates/parity/src/audio_trace_oracle.rs)
slides the retail window over the engine trace and scores each offset by the
mean per-frame **Jaccard** of the two frames' sounding-pitch multisets. The
symmetry matters: an intersection-only score ranks the busiest engine window
first whatever it is playing, because a window with more voices contains more
of retail's pitches by construction.
[`compare_voice_allocation_aligned`](../../crates/parity/src/audio_trace_oracle.rs)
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

### The envelope channel is not on emulated time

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
[`autorun_w1a_audio_clock.lua`](../../scripts/pcsx-redux/autorun_w1a_audio_clock.lua),
with `scripts/pcsx-redux/analyze_audio_clock.py` as its offline half. A
mednafen `.mc` save is a single frozen SPU cycle, so it has no per-frame rate
to distort, and cannot measure a rate either.

### Count the key-ons, not the edges

A key-on is a register write the score performs from the game's own vsync
handler, so it is on the emulated clock on both sides, and counting it needs
no SPU state:

- **Retail**:
  [`autorun_keyon_census.lua`](../../scripts/pcsx-redux/autorun_keyon_census.lua)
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

**Result.** On `s3_rimelm_freeroam` (track `2016`) a 597-vsync census reads
**`292` engine key-ons against `292` retail**, every one matched. No drops:
the allocator never returns its out-of-range sentinel, so every note-on the
score issues reaches the KON register. The same holds across the field states
cold-booted from a memory card, the Gobu Gobu battle (`2026`), the title menu
(`2065`) and the minigames - the casino floor (`2018`), the Baka Fighter duel
(`2055`), the dance (`2060`), the fishing pond (`2017`) - with one exception:
`dolk2_market_noa` reads `358` against `357`. Its odd key-on is not explained:
it is not a KON parked behind a transfer ([below](#a-key-on-is-never-deferred)),
and the state is on the patched-disc audit's re-shoot list
([measurement threads](../reference/open-rev-eng-threads.md#measurement--tooling)).

<a id="a-key-on-is-never-deferred"></a>
**A key-on is never deferred.** `FUN_8006B854` (`SpuSetKey`) has a second path
under `_DAT_8007AF38 & 1` (the branch at `0x8006B88C`) that writes the mask into
shadow words for a later flush instead of the KON register, and `FUN_8006A7C8`
has the same fork for the voice attributes. The word is libspu's event-queueing
switch, not a transfer-busy flag, and nothing turns it on: across SCUS and every
based overlay image its one store is `SpuInit`'s `sw zero` (`FUN_800693D8`,
`0x800694B8`), with no gp-relative, `lui`-pair or base-plus-displacement writer
(`find-address-word-refs.py`, `find-gp-relative-refs.py --va 0x8007af38`). A
PCSX-Redux run agrees
([`autorun_seq_calc_clock.lua`](../../scripts/pcsx-redux/autorun_seq_calc_clock.lua)):
on `rugi_field_card_boot` (1200 vsyncs) and across `s4_rimelm_door_transition`'s
scene load (900 vsyncs) the calc `FUN_80062F98` runs exactly once a vsync, and
every KON (168 and 102 of them) comes from the flush (`ra = 0x80065F7C`) within
`17300` cycles of its calc's entry, under a twentieth of a vsync. That flush
runs at the head of the calc (`jal 0x80065BAC` at `0x80062FDC`), ahead of the
calc's own event read, so it keys what the previous calc staged: on
`kor5_post_436_organic`
([`autorun_score_first_key.lua`](../../scripts/pcsx-redux/autorun_score_first_key.lua))
calc `24` reads the score's first note (read offset `118 -> 148`, the voice
records' `+0x6` up) and calc `25`'s flush writes its KON. The port stages the
note in the vsync it fires in and writes the KON at that vsync's end, the same
instant, so its key-on is retail's, and no residual of a key-on census or of
the cast channel is a parked mask.

The sequencer rules the census pins, each of which moves the count when
broken: every tone layered over a key keys a voice
([voice allocator](#voice-allocator--key-onoff-flush-the-middle-tier)); a note
on an unused program slot keys none
([`vab.md`](../formats/vab.md#program-slots-vs-packed-tone-pages)); a note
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

### The Field↔Battle swap is not on this axis

The per-voice oracle above pairs no battle-entry window. What a fight does to the
music is measured separately, by the [battle music timeline](#the-battle-music-timeline).
The default battle track is the global-pool id `2026`
(`music_labels::BATTLE_THEME_1_BGM_ID`), which resolves through the `music_01`
bank arm of `route_bgm_events` (`music_bank_entry_bytes` → `start_owned_vab`),
the path the disc-gated `global_bgm_owned_vab_disc` test pins. The swap *contract*
(track stash → battle start → field restore) is pinned at the `World` level
(`battle_bgm_swaps_on_encounter_and_restores_on_finish`,
`playable_default_swaps_to_the_standard_battle_theme`). The battle key-on
census above covers the battle theme's notes once it is playing.

## The audio state sweep

The comparands above pair one track's notes. The sweep asks the question
before that, state by state across the whole library: is the engine playing
the **same** thing retail is? It reads libsnd's own state out of each retail
state's main RAM - so both emulators' states take part - and seeds the engine
into the state through the retail comparison corpus's seeding, with the audio
director attached over a device-less output and every settle tick running the
hosts' audio frame (`BootSession::step_audio_frame`). Driver
`scripts/ci/audio-sweep.py` (`--jobs` seeds states in parallel; the report is
the same at any count), CLI `legaia-engine audio-sweep`, module
[`legaia_parity::audio_sweep`](../../crates/parity/src/audio_sweep.rs).

| Retail word | Reads |
|---|---|
| `_DAT_801CD2B8`, `*(0x801CD2C0 + slot * 4)` | open libsnd sequences, each record's `+0x04` score start, `+0x26` VAB id (`FUN_80062410` `0x8006244C`), `+0x58` volume, `+0x94` tempo, `+0x98` flags (`0x1` playing) |
| `0x8007051C + n * 0x10` | the sound-source records: `+0x8` open, `+0xA` the libsnd sequence `SsSeqOpen` returned (`FUN_80026410` `0x8002643C..0x80026464`); source `1` is the field BGM, `5` the battle track, `10` the ending theme |
| `0x801CDB50 + v * 0x36` | per-voice records: `+0x06` live envelope, `+0x10` owner (`0x21` the cue slot), `+0x18` VAB slot |
| `0x8007BAC8`, `0x8007BAB8` / `0x8007BA9C`, `0x8007B750` | the track word, the requested / loaded bank index (unequal while a swap is in flight), the sound flags |

A sequence's track is the `music_01` entry whose bytes carry its score and
whose VAB header matches the bank its id installed. Two ids can carry the
same score and bank (`2014` and `2015`, which `retock`'s states play under the
word `2015`); the sweep counts those as one track.

| Channel | Scores | Result |
|---|---|---|
| `track` | the field-BGM source's track (else the ending source's, else any playing track) is the engine's attached one | every walkable state |
| `playing` | that sequence is playing exactly when the engine's gate is open | every walkable state |
| `seq_vol` | its `+0x58` against the engine sequencer's volume, same track | every state on one track |
| `tempo` | its `+0x94` is a tempo its score writes, rounded as `FUN_80062410` rounds (`0x80062598..0x800625E4`) | every state on one track |
| `ambient` | the engine sounds as many SFX-bus voices as retail has cue voices ringing; on a PCSX-Redux state, looping voices only | every state with a cue voice; a PCSX-Redux state with a looping one |
| `battle_track` | the battle source's track is what `music_labels::battle_track_for_sound_set` (the rule `World::swap_to_battle_bgm` runs) picks from the state's own sound set and `DAT_8007B64B` | every battle state scored |

Battle states are not seeded - the battle half of the corpus is
`retail_compare_battle`'s - so their channel tests the rule on retail's
inputs. Seventeen are not scored, and say why: thirteen forced entries that loaded
no battle bundle (the field track plays on under sound set `0`), and four
inside the Gaza fight, whose intro zeroes the set it read (formation head
`0xA6`).

<a id="the-sweep-on-menus-and-minigames"></a>
**Menus, the front end and the minigames.** A menu state is the field seed with its screen driven open
as the image corpus drives it (`pause_menu_drive`: the pause menu, a shop, the prize counter), and is
heard on the screen: the field is frozen under it, as retail's mode `0x17` swaps the field overlay out,
and the audio frame alone runs on. The screen is seated rather than pressed to, so the cue a retail
press left ringing is history it has none of, and a menu state scores no `ambient`. A state with no track
word yet stands in the front end (the title, the Continue grid and its card check), which the hosts
score with the title theme (`BootSession::start_title_bgm`); nothing seeds it as a field. A minigame
takes the image corpus's own seed (the departure's card load, the door warp, the phase's drive) and is
heard while the phase holds. A casino seat's latch (`0x4B6..0x4B8`) is its own record's, raised after
`koin1`'s entry chose the floor's `2018`, and the seed lowers it for that entry: raised, the entry's
`+0xEF..0x10C` arms park the track.

Scored this way, every pause-menu, shop and prize state plays retail's track. The fishing states found
the venue's own track ([`minigame-fishing.md`](minigame-fishing.md)): the init stages `2017`, and the
port played the departure's. The dance's count-in states (`minigame_dance_retail_ready`, `_go_in`,
`_go_out`) hold the hall's `2055` open on the field source and stopped: the dance init stops that
source (`FUN_800266E0(0x8007052C)` at `0x801CF3FC..0x801CF404` in `FUN_801CEF54`, PROT 0980) and
raises pause bit 1 (`0x801CF320..0x801CF328`), and the song attaches on the minigame source when the
count-in clears. The port's door warp pauses the hall's track the same way
(`World::pause_for_minigame_bgm`, the script pause's sub-op `2`), where it had let it play on under
READY. The seed lowers the sign-up latch for `koin3`'s entry as it lowers a casino seat's: the
sign-up host raises `0x59B` or `0x59C` before the warp, after the entry started `2055`, and an entry
that reads one raised parks the track and spawns the contest's return record (`75 9B` / `75 9C`,
then `35 00 10 01`, at P1[0] `+0x16D..0x185`). `conc_pre_entry_card_boot`
holds the title theme at sequence volume `127`, the others at `107`: its live audio level
`_DAT_8007B910` reads `254` against the reference `_DAT_8008457C`'s `215` (every other front-end state
holds `215`), and every reader halves the level into the sequence volume. The state stands inside the
Load's result line, and [the load fades the title theme](#the-load-fades-the-title-theme) names the
writer. The sweep hears such a state under the port's own Load: `RetailAudio::card_launch` reads the
arm's hold and ramp words off the state, and the front-end seat drives the save-select session through
a Load to the same frame of its result line, storing the level that session gives each frame, so the
row reads `127` on both sides.

`kor5_p2_5_pre_raise` is the one field row whose `track` misses, and it is the seed's history, not
the port's music. Retail's field source holds `2028` open and stopped, its loaded index on the park's
(`3086`), under a sub-op `9` select of `2033` waiting for its commit (flags `0x0001`): the occupant is
what the scene played before Gaza's fight, which the field init after the fight's park left in the
slot. The seed resumes the save into `kor5`, whose entry starts `2019`, and runs `P2[5]` to the same
select of `2033`. Neither side sounds, and the commit replaces either occupant.

<a id="the-load-fades-the-title-theme"></a>
**The load fades the title theme.** A successful Load's "Load successful." line is the card manager's
`LaunchFade` arm (sub-mode `0x16` of `FUN_801DD35C`), the arm the New Game's black runs too. While the
title's entry word `_DAT_8007BB00` is up it stores the live level every frame
(`0x801DFA00..0x801DFA58`): `(0x1000 - ramp)` clamped to `0..=0xFFF`, times `0xFF` (`sll 8`, `subu`),
over `0x1000` (`sra 12`), with `ramp` the word `0x801EF154`. The ramp stays `0` through the `0x5A`
hold and then climbs `0x100` a frame, so the title theme swells from `107` to `127` under the line and
fades out over sixteen frames before the field loads. A PCSX-Redux write watch from the Continue grid
([`autorun_continue_level_watch.lua`](../../scripts/pcsx-redux/autorun_continue_level_watch.lua),
`load_grid_endgame_card`, Cross / Up / Cross) reads that store and no other until the scene's own:

| Vsync | Store | Level | Title sequence volume |
|---|---|---|---|
| `327` | sub-mode `0x16` begins | `215` | `107` |
| `328` | `0x801DFA58` (every frame to `434`) | `254` | `107` |
| `329..417` | | `254` | `127` |
| `418..433` | the ramp | `239`, `223` .. `15`, `0` | the level one frame back, halved |
| `435` | master mode `2` | `0` | `0` |
| `672` | `0x8003B6B4`, the MAN loader's rest | `215` | the field's track |

A press during the hold adds `0x5A` to it, which starts the ramp on the press's frame: the line always
runs its eighteen ramp frames. The pause menu's Load runs the same arm with the word down and stores
nothing. Port: the Continue's result line is the hold and the ramp
(`save_select::COMMIT_LOAD_RESULT_FRAMES`), `ContinueScreen::music_level` is the store
(`save_select::launch_fade_music_level`), both hosts hand it to `AudioDirector::front_end_level_frame`,
which applies it one frame back as the frame driver does, and the landing rests the level
(`AudioDirector::rest_audio_level`).

The New Game's black is the same arm. The same probe from `title_menu_idle` (Up, Cross) reads the store
at `0x801DFA58` from the confirm's frame: `254` for `90` frames, the theme at `127`, then the ramp to `0`;
`LaunchGame` (sub-mode `6`) stops the title's source (`FUN_800266E0(0x8007052C)`, `0x801DFB74`) on the
launch frame, two vsyncs before master mode `2`, and the level stays `0` until the MAN loader rests it.
Nothing cuts the theme earlier. The port enters the opening scene ahead of the black, so the director
holds the opening's BGM commands for it (`AudioDirector::begin_launch_hold`, from
`BootSession::begin_new_game_launch`): the title theme plays on under `World::launch_fade`, the audio
frame stores the arm's level over it, and the frame the fade hands over stops the theme
(`AudioDirector::stop_launch_source`).

Nothing sounds under the field MAIN INIT's load either. A key-on census of the same New Game
([`autorun_keyon_census.lua`](../../scripts/pcsx-redux/autorun_keyon_census.lua), Up, Cross from
`title_menu_idle`) reads master mode `2` at vsync `202`, the MAN loader's rest at `418`, the opening's
track word `2063` at `420`, mode `3` at `582` and the opening's first note at `595`: the track is
first heard on the field's own frames. The port's held commands wait for the same point: the first
audio frame with `World::field_init_hold` run out rests the level and runs them
(`AudioDirector::end_launch_hold`), so in the faithful mode (`skip_load_holds` off, a `380`-vsync
hold) the title's release and reverb ring out under the black and the opening's first note sounds
`15` frames past the load, and with the load skipped it follows the launch frame. Pinned by
`engine-session/tests/new_game_launch_audio_disc.rs`: `90` frames at `254`, then `239` .. `15`, `0`,
`0`, and a silent load.

The minigame seed also times the cues. With `LEGAIA_SWEEP_LISTEN_TICKS=<n>` it listens `n` ticks past
the phase whatever the phase does, records each keyed cue on the listener's tick (`cue_ticks` in the
report), and runs the arms' own audio steps both hosts run each frame (`sound_baka_announcer`,
`sound_muscle_hub`). Against a retail key-on census from the same state
(`autorun_keyon_census.lua`, `cuekey` and `xa` rows): the Baka Fighter attract card's announcer line
(`XA33` channel `15`, `118` sectors) starts `43` ticks past the engine's phase where retail's starts `41`
vsyncs into the state, and the dance's `GO!` cue `0x201` keys `69` ticks past the phase where retail
keys it `61` vsyncs in (the ring store `0x801CFBF4` a vsync before). Both phases are matched with a lead
(the cabinet's intro clock, the READY counter less the display lag), so these name an upper bound, not an
offset. The slot reels, the Muscle Dome's Welcome card and the fishing shore key nothing on either side
over `320` vsyncs.

A state reached through a door carries history a card load does not replay:
the music a sub-op 6 door kept
([above](#a-door-keeps-its-music-only-behind-sub-op-6)). A manifest entry
that names its door (`arrival = { from = "kor4", door = 13 }`,
`psx_ram_image::scenarios::ScenarioArrival`) is seeded through it
instead: the card load lands in the door's scene, its entry settles,
`SceneHost::take_door_to` stands the player on the door's walk-on tile (or
installs a door record no tile spawns), and the session ticks until it holds
the captured scene. Whatever track sounds there is the engine's own door
logic. `s2_rimelm_town01` (from `opurud`, `P2[9]`), `koin6` / `koin4` (from
`kor4`, `P2[13]` / `P2[9]`) and `retockin_field_route_walk` (from `retock`,
`P2[18]`), `station_field_door_hop` (from `ropeway`, `P2[27]`) and `son_field_door_hop` (from the overworld
`map03`, `P2[13]`) are seeded this way and match retail; with the sub-op 6 latch
disabled the first three fail again (the head start replaces the kept
track), while `retockin` passes either way because its entry parks.

The credits vignettes are the same shape on a scripted chain. Their entries
park on `0x1000`, so what sounds is what the chain's earlier scenes started.
`town0e`'s `P2[6]` (the ending's walk out of Rim Elm) selects and commits
`2001` (sub-ops `9` / `0xA`), raises sub-op 6 and changes scene to `map01`,
whose entry parks: `ending_vignette_rimelm_walkaway` plays `2001` under the
word `0x1000`. `edteien`'s entry starts `2068` on the ending source, and its
`P2[0]` raises sub-op 6 and changes scene to `edbylon`, which parks:
`ending_vignette_biron` plays `2068` under the same word. Both are seeded
from the scene before (`arrival = { from = "town0e", door = 6 }`,
`arrival = { from = "edteien" }`) and match retail on every channel. The PCSX-Redux
credits states take the same arrivals where one hop reaches them (`credits_rimelm_walkaway_pcsx`,
both `credits_edbylon_*_pcsx`). The vignettes after `edbylon` are several parked scenes past
`edteien`'s start, which no one-door arrival replays, so they name the history instead
(`kept_bgm = 2068`); that the engine's own chain sounds `2068` through every one of them is
`engine-scene-host/tests/door_keep_bgm_disc.rs`'s credits-chain test.
`P2[6]` opens on a line of text at `+0x61`, which the replay pages because
`World::dialogue_owns_input` counts a modal cutscene record's box as it
counts the other channels'.

`town0d_arrival_narration` is the same shape on a cutscene. `concend`'s `P2[0]` raises sub-op 6
(`35 00 00 06`) ahead of its scene change into `town0d`, and the narration there selects `2016`
with sub-op 9 and holds the commit, so retail still plays `concend`'s `2041` under the word `2016`
(flags `0x9`: bit 0 pending, bit 3 settled). Seeded through the cutscene
(`arrival = { from = "concend", door = 0 }`), the engine's own door logic keeps `2041` too; a card
load into `town0d` starts `2016` at once. The record waits `3293` frames on its own `WaitFrames`
ops, so the replay's deadline is long enough for it.

A record's side-band request is history of the same kind. `conc3`'s entry
requests `2116` (`36 01 80 44 08`), the inn's `P2[9]` requests `2070` at `+0xCD`, and the
ceremony `P2[10]` keys its runtime rows (`0x201` .. `0x214`, category `3`) out of
`2070`'s bank until its own `2116` at its end. A card load runs the entry and not
`P2[9]`, so the resumed ceremony keyed its cues into a bank that holds none of their
programs, and nothing sounded. The seed stands the pair on the one the state holds
(`_DAT_8007BABC` / `_DAT_8007BAA0`, settled) when it resumes the gate's record, through
op `0x36` sub `1`'s own handler (`World::seat_side_band_request`); the record's own
requests on its way to the gate replace it as retail's did.

The sweep found the sub-op 9 defect: the port started a cutscene's new track
at the select where retail holds it to the commit
([`script-vm.md`](script-vm.md#sub-op-9-selects-its-commit-starts-the-track)),
the two `chapter2_garmel` states catching retail inside that window. The
swap walk ([above](#the-swap-takes-a-settle-and-a-read)) settles
`kor5_post_436_organic`, captured between a commit and the install (flags
`0x19`, no field-BGM source open, requested `1009` against loaded `1023`):
the engine seeded there holds the committed track as retail's poller does.
`tower_field_walk` holds a one-shot on voice 22 that reads as cue `0x30`
(inference): the voice record's `+0x14` / `+0x16` / `+0x18` hold 2 / 3 / 6 and its note
is 63, which is static row `0x30`. `tower`'s lift pads fire it as the first op of their
activation arm (`36 00 80 30 00`), and the engine's seed sounds the same cue
(`engine-scene-host/tests/tower_lift_pad_touch_disc.rs`).

`vozz_ozma_hatching_hover` sounds `map01`'s `2000` under the word `2035`. Its arrival names
`map01`'s `P2[31]` and the flag `0x2C3` that `vozz`'s `P2[17]` cleared before the capture, so
the engine keeps `2000` too ([the overworld's story cutscenes](#the-overworlds-story-cutscenes-are-door-records-too)).
`map01_tree_revival_cutscene` sounds `2035`, kept by `vozz` `P1[7]`, under `map01`'s word
`2000`. A card-load seed has no arrival through a partition-1 beat, so the scenario names that
history (`kept_bgm = 2035`). The seed starts the kept track after the entry's first slice and
latches the scene's word onto it once it sounds. Its `ambient` row is the revival's emitter
on `0x22B`; the `0x22A` one-shots `P2[31]` pushes (`36 00 80 2A 02` at `+0x152` and `+0x1AF`)
ended long before the state ([below](#a-pcsx-redux-state-vouches-only-for-its-looping-cues)).
Neither is a card load's music: a save cannot be made inside either record, and across the
library's walkable states (the retail card boots among them) the seeded engine sounds
retail's track on every other row.

The still corpus scores the track word alone, and reads `2035` on both `vozz` states by the
script gate: `P2[17]` cleared `0x2C3` before either capture, so the entry starts `2002`, and
the resume of the record replays the `Bgm 2035` of the entry arm that spawns it
(`72 C3` at `+0x8C`, the start at `+0x93`). The replay lands between two ticks, where a
session with no director of its own would drop it as stale; the corpus routes it at once.

The engine's sequence volume is read where a state is saved: at the vblank, after the frame
body and before that vsync's `SsSeqCalc`, so the listener takes it ahead of the tick's mix.
A ramp reads one calc apart on the two sides of that order; `nilboa_delilas_family_pose`,
captured inside a [timed release's](#the-timed-release-is-a-scheduled-bgm-pause) fade, reads
`83` on both, where the reading after the mix is `82`.

The channel reads a PCSX-Redux state's cue voices off libsnd's records, whose `+0x06` is that
emulator's `ENVX`, and its SPU runs on the host's audio clock
([above](#the-envelope-channel-is-not-on-emulated-time)), so a one-shot can read as still
sounding long after its sample ended. `son_field_door_hop` is the case: its records hold
voices 22 and 23 at `7FFF`, where one ambient part keys a `40`-vsync sample every `63` vsyncs
and only one voice sounds ([settled](../reference/re-settled-threads/audio.md#why-son_field_door_hops-records-hold-two-0x201-voices)).
So the channel counts a PCSX-Redux state's records that agree on tone page, program, tone and
VAB slot once (`RetailAudio::cue_sounds`); a mednafen state brings the SPU's own envelopes and
every sounding voice counts.

<a id="a-pcsx-redux-state-vouches-only-for-its-looping-cues"></a>
**A PCSX-Redux state vouches only for its looping cues.** A state's SPU channel records (the
`spu` message's `channel` list: `on`, the `start` and `current` pointers, the envelope) are the
SPU thread's, and that thread runs on the host's audio clock. Over the `72` vsyncs between
`minigame_fishing_retail_ready` and `minigame_fishing_retail_shore` the shore's cue voice on
voice 20 moves `0x380` bytes through its sample, about five vsyncs of playback, and a key-on
census run from the ready state (`autorun_keyon_census.lua`) keys no cue voice in the `300`
vsyncs after it. The shore's three cue voices are one-shots of `16` to `20` vsyncs, keyed before
the ready state, and still `on` at `7FFF`. On `map01_tree_revival_cutscene`, voices 22 and 23
carry the `0x22A` that `P2[31]` pushes at `+0x1AF`. A census from `vozz_tree_grown` through
`vozz` `P1[7]` and into `P2[31]` keys them `607` vsyncs before the teardown that lands `554`
vsyncs after the state. Their sample is `371` vsyncs long and ends without repeat. They
should have gone silent long before the state, and in the state they are still sounding. So a
current pointer is no clock, and a PCSX-Redux record of a one-shot is no evidence that it sounds
at the state's instant.

The sample's own end flags are static, though: a one-shot's ends in an end block without repeat
(flag `1`), which mutes the voice; a loop's ends in end and repeat (flag `3`). The channel reads
each counted voice's sample out of the state's sound RAM (`psx_pcsx_redux::SpuView`) and, on a
PCSX-Redux state, scores only the looping cues
(`RetailAudio::cue_loop_sounds`) against the engine's looping SFX voices over the same span
(`EngineAudio::sfx_loop_voices_peak`); a state whose cue voices are all one-shots leaves the
channel unscored. A mednafen state's envelopes are on emulated time, and every sounding voice
counts as before. Read this way:

- **`garmel_zeto_defeat_pre_line`'s looping pair is an emitter the card load never spawned.**
  Voices 19 and 20 are stager record 4 (cue `0x20C`, its record base `+0x196` at the part's
  `+0x48`), which `garmel`'s `P2[12]` installs (`34 30 03`) and which loops while flag `0x363`
  is up. `chapter2_garmel_pre_zeto` already holds it, keyed, before the fight. The part survives
  the fight, and the arm keys it again once the mode word returns to `3`: the census keys voices
  19 and 20 at `0x80022644` on the vsync record `P2[14]` pushes `0x20F`. A card load replays
  neither `P2[12]` nor the part, so the audio seed spawns each live retail emitter whose record
  no engine part runs, at retail's position, program words and levels
  (`World::seat_missing_emitters`), and the engine's own arm keys it.
- **`map01_tree_revival_cutscene`** holds the revival's emitter (`0x22B`, voices 16 and 17) on
  both sides; its two `0x22A` voices are the stale one-shots above.
- **`conc3_ceremony_lab`'s one-shot is a gate seat.** `P2[10]` pushes `0x204` five times at
  `+0x7C9` .. `+0x7F6`, with delays of `12`, `32`, `45`, `55` and `68` vsyncs. The fifth push
  overwrites the first slot, so the delay-`12` cue never plays. The state's ring holds `0x204`
  on two slots, with `3` and `16` vsyncs left: those are the delay-`55` and delay-`68` pushes,
  `52` vsyncs after the pushes. The gate is `+0x810`, the `AD` test that waits on actor `0x45`'s
  move; retail had stood on it for about `30` vsyncs. The engine meets the gate on its first
  tick there, `18` vsyncs after its own pushes, so it is still ahead of its delay-`32` key.
- **The quiz picker, the fishing shore and `urudre2_rampart_flyer`** count one-shots only and
  are unscored.

## The keying differential

The PCM channels score a window of a state's own music against an emulator's output, and
the key-on census counts edges. Neither runs a whole score, and neither sees a voice number.
`legaia-engine seq-differential` ([`legaia_parity::seq_differential`](../../crates/parity/src/seq_differential.rs))
runs retail's `FUN_80062F98` off a library state's RAM in
[`crates/retail-exec`](../tooling/retail-kernel-differential.md), beside the port's `Sequencer`, and
compares every sounding voice's registers at every vsync.

libspu reaches the chip through one base pointer, `DAT_8007AF40`, so the harness points it at
a block of RAM and reads the registers there. The port's `Spu` is the hardware model on both
sides, with the samples where the port's bank put them (the bank's program table maps a retail
VAG address onto the port's). Retail's writes are applied to one copy, and that copy's envelopes
go back as `ENVX`, which is the input the allocation scan feeds on. Both sides start the score
from the top on an idle voice file. The port's KON falls one vsync ahead by construction
(retail flushes at the top of the next calc), and the lag is measured off the first key-on. The
port's sample clock starts that vsync on as well, so each of its steps renders the samples of the
retail vsync it pairs with: on a clock started level with retail's, every vsync whose share of
the `44100 / 59.94` samples rounds differently on the two sides ended a release tail one vsync
apart (level `1` against `0`), and the next note took the next free voice up.

| Channel | Counts vsyncs where |
|---|---|
| `key` | the keyed notes differ, voice numbers aside: sample, pitch, both volumes, ADSR, reverb bit |
| `voice` | the notes agree and the voice numbers do not |
| `release` | a different number of voices went into release |
| `sound` | the held voices differ, voice numbers and levels aside |
| `level` | only the envelope levels differ: a few samples of KON lag |

`--cues` keys a seeded run of cues beside the score on both sides, through `FUN_800653C8` and
`FUN_80065034` on retail's and `play_tone_pair` on the port's, on the drainer's voices: the
contention a state cannot show on demand. `--filter`, `--vsyncs`, `--all-states`, `--dump-at`
(retail's voice records and both sides' voices at one vsync), `--track` / `--host` (below),
`--duck START:FROM:TO` (a sequence-volume ramp on both sides, a vsync a step, set only when it
moves: `SsSeqSetVol` `FUN_80064890` against `Sequencer::set_master_vol`).
Disc-gated test: `parity/tests/seq_differential_disc.rs`.

Both sides run their flushes from the state's own silent-history index `_DAT_801CE204`
([below](#the-silent-historys-phase)): the harness leaves retail's where the RAM holds it and
stands the port's beside it (`Sequencer::set_silent_ring_phase`).

Over every track the library holds, four minutes each, it reads zero in `key`, `voice`,
`release` and `sound`. With `--cues` it reads zero in the first three and `sound` on a dozen
single vsyncs over six tracks, each a cue's tail retail still holds for one vsync. Before the
sample clock was seated, the voice and sound rows the cues raised on `2006`, `2036` and `2068`
were that rounding: a tail ending a vsync apart sent the next note, and every cue after it, to
other voices.

`--track` takes the library out of the choice: each listed `music_01` track (or `all`) is
seated into one state's RAM (`--host`, `mei_house_inside` by default) through retail's own
code, its VAB header opened on the slot's bank by `SsVabOpenHeadSticky` (`FUN_80068D34`) and
its score by `_SsSeqInit`, with the samples in both SPUs where the port's bank put them. The
open leaves the bank at `2` in its in-use byte (`0x801CE368 + vab`), header only, and the
program reads behind a key-on (`FUN_80068B98`) refuse anything but `1`, the value
`SsVabTransBody` stores once the bodies are sent, so the harness stores `1`. Seated, a track a
state holds reads what the state reads, and the seventy-seven tracks with a score of their own
read zero in `key`, `voice`, `release` and `sound` over four minutes each, two single-vsync
`sound` rows of `2071` aside.

That run found two port defects, both on tracks no library state was saved under:

- `2057`, `2072` and `2073` count their loop with the NRPN LSB, which the port did not take
  as a count: the scores ran to their end and stopped, `1165` key-ons against `505` on
  `2057`, where retail loops them ([`formats/seq.md`](../formats/seq.md#loop-markers)).
- A note past the table's front. A key more than five octaves under its tone's centre reads
  `DAT_8007A940` at a negative index, into the globals below it. The disc's scores reach two
  such indices: `-25` (`2030`), a word every library state holds at zero, and `-23` (`2072`,
  `36` key-ons over four minutes), the high half of libsnd's tick-function pointer at
  `0x8007A910`, which holds `FUN_80062F98` in every state. That note sounds at `0x8006 >> 5 =
  0x400` in retail; the port read zero for every such word and keyed it still. A cue keyed
  as far under its tone reaches the rest: `--cues` on `2006` keyed one at index `-14`, the low
  half of timer 0's address `0x1F801100`, which sounds at `0x88` where the port, reading zero
  for every word but `-23`, held it still. Every index a key can reach (`-176..=-1`) is a
  libsnd or libapi word that holds one value in all 498 PCSX-Redux library states, and the
  port reads that value (`vab_bind::table_front_word`).

What it leaves open:

- `2071`, two single-vsync rows of a voice sounding on one side alone, and the dozen under
  `--cues`: a one-shot sample ending on a vsync boundary, a sample or two apart.

## The cue differential

`legaia-engine cue-differential` ([`legaia_parity::cue_differential`](../../crates/parity/src/cue_differential.rs))
keys every static cue and every runtime row both ways in one library state, one state per scene.
Retail's side runs `FUN_80016B6C` off the state's RAM with one ring slot armed, up to its first call past the
ring walk, and reads what it staged from libsnd's shadow registers. The engine is seeded into the
same state through the corpus's seed and keys the ring id through its audio director. A row that
differs is a cue that sounds different: another bank open, another tone, another level.

Every static cue of every ordinary scene reads alike, the bank residency included. What it found is one
level: `FUN_80067550`'s head has no cap, so a bank master above `127` carries a cue past `0x3FFF`
(`0x4B63` on the rows that reach it), where the port clamped. And one voice rule: a one-shot pass stops
its voice before programming it, which cancels a key-on the same cue staged there a pass earlier
([sfx-table](../formats/sfx-table.md#voice-allocation-one-shots-descend-from-23-sustained-cues-ascend-from-7)),
so a field row with more voices than the limit's two keeps only its last two passes. The port keeps
the same last two, so `jouina`..`jouind`, `jiji`, `rugi`, `uru` and `kor5` read alike on both sides. A state saved
in Monaural folds each cue voice to its larger side in retail's key-on chain and at the port's mix, so
the probe folds the port's registers to compare. What remains is not a defect:

- A row past the end of a scene's runtime bank. Retail reads whatever follows the table, and the port
  stops at its own bound, so the last row of a scene's run disagrees. Such a row often carries a voice
  count near `0x1F` (`balden`'s `0x214` reads `01 00 E0 FF`): its empty tone slots (`vag 0`) key nothing
  on either side, but where the count runs a sustained cue past tone `15` retail reads a tone beyond the
  program's sixteen slots and keys it (voice `23`, pitch `0xB000`, a non-zero start address), where the
  port's program holds sixteen slots and stops. No producer is known to push one of these rows.
- `conc3_field_inn_night`, saved after the inn's night sequence. Its side-band request is `2070`
  (`_DAT_8007BABC` and the acknowledge `_DAT_8007BAA0` both), which `conc3`'s P2[9] stores
  (`36 01 80 16 08`); the entry script's own request is `2116` (P1[0], `36 01 80 44 08`). The seed
  enters `conc3` on its entry script alone, so its category-`3` rows key `2116`'s bank where retail's
  key `2070`'s: the state's history, not the cue path.
- `doman_arrival_from_korb2`, whose runtime bank is still `korb2`'s on the frame the state stands on.
- The credits vignettes seeded without their chain (`arrival` in the manifest). The slots the
  ending theme overwrote hold stale tone data in retail's RAM.

Menu and minigame states take the sweep's seeds ([above](#the-sweep-on-menus-and-minigames)); the
front end runs no field and is left out. Two findings:

- **A menu screen keys on the field's two voices.** The drainer's one-shot limit is `1` in game modes
  `3` and `0x17` (`0x80016B70..0x80016BBC`), and the pause menu runs in `0x17`. The port took the field
  limit in the field and on the world map only, so under its pause menu (`SceneMode::Menu`) a cue with
  more voices than two kept all its passes: `0x1F` and `0x4D` keyed a third voice in every pause-menu
  state. `SceneMode::Menu` is in the field family now, and every pause-menu, card-grid and shop state
  reads alike.
- **The fishing venue's runtime bank is its own.** The init's scene loader `FUN_8001F7C0(.., 0x4AB, 0)`
  (`0x801CF1D4..0x801CF1E0`) reads the `other1` venue's sidecars, so its rows (`0x201` the rod's creak,
  `0x204` the lure's landing) resolve in `other1`'s event-scripts container. The port resolved them in
  the departure scene's, and `0x201` keyed three voices where retail keys one
  (`MinigameState::fishing_sfx_bundle`).

What the minigames leave: every static row on category `6` (and, in the Muscle Dome's hub, category
`2`) keys on retail and not on the port. In those modes retail's slot `6` is the stale header over the
minigame's slot-2 samples ([the residency](#retail-capture-of-the-slot-2--slot-6-residency)), and none
of those cues is one the minigames are known to raise.

`--battle` takes one battle state per formation, with the class-2 bank, the formation's two
`monster.snd` banks and the state's own `bse.dat` rows, whose `+4` categories retail has already
written. These read alike but for a state in the battle loader (slot `2` not open yet, as
`v0_1_battle_loading_tetsu` shows beside `v0_1_battle_start_tetsu`), the reward cue `0x50`,
whose bank the port stages on demand.

The engine side takes the rows as retail's RAM holds them, so the run checks the port's `+4` writes
apart: it prints each seat's category byte at node `+0x80` against `monster_sound_category`, the rule
behind `World::battle_sound_category`
([settled](../reference/re-settled-threads/audio.md#where-a-monsters-4-category-comes-from)).

## Real retail PCM

Everything above compares registers and notes. This compares sound: mednafen's
own output, recorded while it plays on from a library state, against the
engine's mix of the same bars. The older [`pcm_oracle`](../../crates/parity/src/pcm_oracle.rs)
cannot do this, because its "retail" window is the engine's mixer seeded from
a snapshot, which has no way to disagree with the mixer. Driver
`scripts/ci/audio-pcm.py`, CLI `legaia-engine pcm-retail`, module
[`legaia_parity::pcm_retail`](../../crates/parity/src/pcm_retail.rs). No listening
is involved: every statement here is a number off the two waveforms.

**The recording.** `mednafen -autosave 1` loads a state before its first frame,
so sample 0 of `-soundrecord` is the state, and the run is deterministic in
emulated time however slowly it goes (a headless `softfb` window runs near half
speed here). At `-sound.rate 44100` the emulator's rate converter is close to the
identity. A resumed SPU fits the recording at correlation `1.0000`, lag `0`, level
**`0.750`**, in every band, in every state tried, which puts that factor in the
recorder and not in the console; the oracle divides it out
(`MEDNAFEN_RECORD_GAIN`). The WAVs are Sony-derived and stay under `captures/`.
The driver reads them from `--out` (`captures/audio-pcm`) and writes nothing
there unless it is recording: the engine's cast renders, their logs and the score
JSONs go to `--work` (`target/audio-pcm` by default), whose paths it never
resolves through a symlink, so an engine render cannot land among the retail WAVs.
Each recording has a private home, disc stage and X server, so `--capture --jobs N`
runs them side by side with the same bytes, and `--jobs` scores that many states at
once with the same report. `-nothrottle` changes neither the bytes
nor the speed: the emulator is not being held back by its throttle here.

**The numbers.** Each channel's `corr` is the median, over the half-second windows the
recording does not hold silent, of the correlation at the window's best lag; `level` is
retail's energy over the engine's across those windows, in dB, so a positive level is an
engine that plays quieter. A row reading `0.0` or `-0.0` dB is a level match inside the
`0.005` dB rounding, not an unscored row: `keikoku_chest_pre`, `mei_house_inside`,
`minigame_baka_fighter`, `sebucus_overworld_resident`, `title_screen_new_game` and
`terra_party_battle` each score their `88` windows (the title screen's `18`), and their
correlation beside it says the same. A row the oracle cannot score reads correlation `-1`,
and so does a recording whose windows are all silent, which the oracle's empty score
would otherwise report as correlation `0` at `0.0` dB, a level match.

**The channels.**

- **`core`: the SPU model alone.** A scratch copy of the state has the open
  sequence bitmap `_DAT_801CD2B8` zeroed, so no sequence writes a voice while the
  emulator plays on. `Spu` is stood exactly where the state's SPU stands (decoder
  ring, block position, pitch counter, envelope, reverb tank and both resampler
  histories, `pcm_retail::spu_resumed_from_retail`) and renders with no sequencer.
- **`track`: sequencer and SPU.** The engine starts the state's track and steps
  vsync by vsync until its sequencer stands where the state's libsnd record stands:
  the event the read cursor `+0x00` waits on, with `+0x90` tenths of a tick left.
  From there it renders with no world, so a state's own cues are retail's alone.

| State | `core` corr | `track` corr | Residual | Level (retail / engine) | Reading |
|---|---|---|---|---|---|
| `party_battle_gobu_gobu` | | `0.9996` | `-30` dB | `0.00` dB | battle theme; [the bend](#engine-audio-model---sequencer-port) it found |
| `minigame_fishing` | | `0.9998` | `-32` dB | `0.00` dB | |
| `terra_party_battle` | | `0.9991` | `-27` dB | `0.00` dB | battle theme |
| `menu_status_town` | | `0.9990` | `-27` dB | `0.00` dB | the score's body, past its first pass |
| `sebucus_overworld_resident` | | `0.9990` | `-27` dB | `0.00` dB | |
| `mei_house_inside` | `1.000` | `0.9989` | `-27` dB | `0.00` dB | |
| `keikoku_chest_pre` | `1.000` | `0.9986` | `-26` dB | `0.00` dB | |
| `title_screen_new_game` | `1.000` | `0.9984` | `-23` dB | `0.02` dB | first 10 s; it then times out into the attract sequence |
| `minigame_slot_machine` | | `0.9984` | `-25` dB | `0.00` dB | |
| `minigame_baka_fighter` | | `0.9972` | `-23` dB | `0.00` dB | the note fit moves `7` of `195` flushes, all one tone (`6AC0`), by `+670` samples at pitch `0x800` and `+376` at `0x720`: not a vsync, and [the keying differential](#the-keying-differential) has these keyed alike, so the fit is locking on that tone's period |
| `rimelm_wall_press_left` | | `0.936` | `-9` dB | `+0.49` dB | retail's river emitter is in the recording, which this channel does not render; the `emitter` channel below does |
| `noa_levelup_field_pre` | | `0.9990` | `-28` dB | `0.00` dB | |
| `new_game_cutscene_intro_a` | | `0.9994` | `-29` dB | `0.00` dB | |
| `ending_vignette_fullscreen` | | `0.9997` | `-32` dB | `+0.01` dB | the credits theme on source 10 |
| `door_warp_town01_to_map01` | | `0.9992` | `-29` dB | `0.00` dB | |
| `keikoku_chest_open` | | `0.9987` | `-26` dB | `0.00` dB | |
| `karisto_overworld_resident` | | `0.9981` | `-24` dB | `0.00` dB | |
| `menu_status_field` | | `0.9991` | `-28` dB | `0.00` dB | |
| `name_input_ui` | | `0.9992` | `-28` dB | `0.00` dB | |
| `noa_levelup_field_post` | | `0.9994` | `-29` dB | `0.00` dB | |
| `ending_vignette_biron` | | `0.9995` | `-30` dB | `+0.01` dB | `2068` on the ending source |
| `v0_1_battle_command_menu` | | `0.9997` | `-32` dB | `0.00` dB | a fight's command menu |
| `menu_equipment_field` | | `0.9993` | `-28` dB | `0.00` dB | the field's track under the Equipment page |
| `menu_options_field` | | `0.9993` | `-29` dB | `0.00` dB | under the Options page |
| `door_warp_rim_elm_to_mei_house` | | `0.9991` | `-28` dB | `0.00` dB | across a door into a house |
| `noa_levelup_banner` | | `0.9991` | `-28` dB | `+0.02` dB | the victory theme (`2026`) under the level-up banner, its first `7` s: the script then leaves the theme, which this channel does not run. Seconds `0..4` read `0.97..0.99`, retail's release tails of two older notes that the render from the score's top does not hold |
| `v0_1_battle_loading_tetsu` | | `0.9996` | `-31` dB | `0.00` dB | the battle theme's opening bars (`2026` from event `29`) under the fight's loading screen |
| `v0_1_battle_start_tetsu` | | `0.9996` | `-32` dB | `0.00` dB | the same theme on the fight's first frame |
| `overworld_battle_bg_angle_a` | | `0.9996` | `-31` dB | `0.00` dB | a turn menu in an overworld fight |
| `enemy_ally_charm_gobu_slime` | | `0.9990` | `-27` dB | `0.00` dB | `2027` under a two-monster fight |
| `player_steal_skeleton_banner` | | `0.9993` | `-29` dB | `0.00` dB | `2027` under the steal banner |
| `rim_elm_gimard_seru_capture_after` | | `0.9955` | `-21` dB | `+0.10` dB | `2027` under the capture banner, its first `11` s; the field init's ramp takes the score from second `12` and the field's track opens at `16` |
| `keikoku_chest_preload` | | `0.9990` | `-28` dB | `0.00` dB | the overworld beside a scene entrance |
| `menu_equipment_town` | | `0.9990` | `-27` dB | `0.00` dB | the town's track under the Equipment page |
| `ending_panel_corner` | | `0.9996` | `-32` dB | `0.00` dB | the credits theme under a cornered panel |
| `ending_scene_load_gap` | | `0.9995` | `-31` dB | `0.00` dB | the same theme through the black between two vignettes |
| `zeto_call_wave_mid_cast` | | `0.9995` | `-30` dB | `+5.09` dB | the cast's CD-XA voice, which this channel does not render: `+2` to `+16` dB over the recording's first six seconds, then within `0.11` dB in every two-second window. The [`cast` channel](#the-cast-channel) renders it and is the state's ratchet; this score is kept as `place_corr` / `place_level`, as an emitter state's is |

The other mednafen states the channel was run over stay out of it, each for a reason the score does
not carry. `rim_elm_zoom_intro`, `vahn_walks_out` and `minigame_dance_noa` stand before their
score's first event (cursor on event `0`, no wait), where no pass of the render is the state's;
`minigame_muscle_dome` holds no open sequence. `rim_elm_gimard_seru_capture_before`,
`ending_vignette_rimelm_walkaway` and `noa_levelup_fight_pre` read `0.99` to `1.00` second by
second until their script stops or changes the score (`15`, `12` and `17` s in), which this channel
does not run. `battle_gimard_tail_fire_a`, `player_steal_skeleton_pre`, `evil_medallion_rage_battle`
and `zora_glare_petrify_pre` read `0.991` to `0.999` with `+0.6` to `+3.5` dB of their own cues in
the recording.

The `rimelm` row's residual is the emitter, and a silenced recording cannot show it alone:
stopping the sequences leaves their held notes ringing beside the emitter. The fourth channel,
**`emitter`** (`--cue-voices`), mixes the track with the state's cue voices resumed from its SPU
(voice records owned `0x21`: voices 16..18 here, nothing else stood up). An offset scan between
the two halves has its best residual at `0` in every window, so the river is right to the sample.

What the river does to the score is its flush: the emitter's voices delay the score's key-ons
([an emitter's level rides the score's flush](#an-emitters-level-rides-the-scores-flush)). With
that in the render the channel reads:

| State | Track | `emitter` corr | Level |
|---|---|---|---|
| `rimelm_wall_press_left` | `2016` | `0.997` | `+0.01` dB |
| `rimelm_wall_press_down` | `2016` | `0.998` | `+0.01` dB |
| `rimelm_npc_press_tetsu` | `2016` | `0.997` | `+0.01` dB |
| `v0_1_post_battle_tetsu_town` | `2016` | `0.998` | `+0.00` dB |
| `v0_1_pre_battle_tetsu` | `2016` | `0.998` | `+0.01` dB |
| `v0_1_tetsu_dialogue_accept` | `2016` | `0.998` | `+0.00` dB |

The same track reads `0.999` in `mei_house_inside` and `menu_status_town`, where no emitter
sounds. The plain track score of these states keeps the river's energy (`0.78` to `0.98`,
`+0.2` to `+1.7` dB), so it says where the score stands and not how it sounds: the driver
writes it as `place_corr` / `place_level`, prints it under `--check` and never counts it a
drop, and the state's ratchet is its `emitter` row.

The engine's own river differs from retail's only in where its loop stands. Recorded from the
seeded `rimelm_npc_press_tetsu` (the capture child's mix from its still's tick, `LEGAIA_DIAG_AUDIO_WAV_FROM_TICK`, music bus silent) and
mixed over the track render, it sounds at retail's level (`+0.04` dB) and reads `0.68`: half-second
windows alternate `2` to `3.5` dB over and under the recording with a period near `5.5` s. The
river's three voices (`16..18`, pitches `0x3AB`, `0x376`, `0x3E2`) loop one sample whose loop
section is `57120` samples, `5.3` to `6.0` s at those pitches (read off the state's SPU RAM and
voice registers), so the windows are the loop's own swell, a seed keying it at scene entry against
a state that keyed it long before. The voices themselves are retail's register for register
([measured](#positional-sound-emitters)); nothing in the port's river differs.

Heard whole, the port's shore is retail's. `v0_1_post_battle_tetsu_town` stands near the head of its score, where
a seed starts it, so the engine's own mix of the seeded state, score and river together, can be read against the
recording over the same bars: over `40` s every octave from `40` Hz to `16` kHz agrees on both sides within
`0.6` dB, and all but one within `0.3`. The `+1.7` dB its plain track score reads is the river.

<a id="the-cast-channel"></a>
**The cast channel.** A battle state mid-cast keeps sounding what the cast keys after its instant:
its CD-XA voice, its cue ring, the victims' reaction cues. The fifth channel, **`cast`**
(`--cast-wav`), renders those from the engine itself. The retail comparison corpus seeds the
fight into the state (its image child, `LEGAIA_RC_CHILD_LOG=1`); the child is run again reading
the disc's CD-XA, with its director on a device-less output that it pulls once a tick, one console
vsync of samples a tick, and records the mix from the seed's gate on with the music bus at `0`
(`LEGAIA_DIAG_AUDIO_WAV`, stopped `20` vsyncs past the action SM's Done band, where the child plays
on into a turn retail's recording never takes). That recording is mixed into the track render on the
track's lag, at an offset fitted and reported, because the gate tick stands near the state's instant
and not on its sample; the score is over the cast's own span. `--per-second` prints level and
correlation second by second.

<a id="the-cast-channel-seats-the-scores-held-notes"></a>
**The cast channel seats the score's held notes.** The track render reaches the state's instant by
playing the score from its top, and a note it keyed long before can stand in the block the state's
voice stands in yet not at the state's phase within it. On a long looped tone a fraction of a block
is a phase shift for as long as the note holds, and a low tone's waveform dominates the window
correlation. `theeder_summon_mid_cast` holds three voices of one pad tone (ADSR `DFE9A7D7`, pitches
`0x1A2`, `0x272`, `0x3AB`) through the whole cast: over the first `0.4` s the state's own SPU resumed
with its sequences silenced reads `0.92` against the recording, and the replay `0.40`, with every
replay voice on the block the state's voice reads, the same bank at a base `0xF010` bytes lower.
Per octave band the two sides' levels agree within `0.5` dB while the coherence below `250` Hz
falls to `0.3`..`0.6`, the signature of a phase and not of a level or a note. The `cast` and
`cast_steps` channels seat every sounding voice of the replay on the state's voice of the same
tone and pitch, at the track's lag (`pcm_retail::reseat_sounding_voices`, `Voice::take_position_from`):
the decoder, the pitch counter and the envelope move, while the registers and the note's owner stay
the replay's, so its note-offs still find it. Theeder's `cast` row reads `0.954`, against
`0.712` unseated, its seconds `1..13` `0.82..0.99` against `0.52..0.98`; every other cast row holds
within `0.0005`. Harness-only: the replay is the oracle's reconstruction of the state, not the engine's
battle. Why the replay's held pad stands off the state's phase is not established.

<a id="the-cast-offset-reaches-a-frame-step"></a>
**The cast offset reaches a frame step.** The gate is a game-frame boundary, and a fight on a frame
step of `2` or `3` vsyncs puts the state's instant up to that far from the nearest one. Fitted as one
shift against what the track leaves of the recording, second by second, the Cort casts sit outside a
one-vsync reach and hold one shift for every second: `cort_guilty_cross_mid_cast` (step `3`) `1.89`
vsyncs early, `cort_mystic_shield_mid_cast` (step `2`) `1.45`, `gilium_summon_mid_cast` (step `2`)
`1.86`. A fit held to one vsync put the cast where its loudest second agreed and left the rest a vsync
or two off, which read as the ring's cues being wrong. The reach is now the state's frame step
(`pcm_retail::fit_cast_offset`, the step off `retail_compare_battle::frame_step`). A wider reach can
also lock a voice the drive model misplaces onto a louder stretch (Zenoir's whole-cast fit prefers
`+2.4` vsyncs and scores `0.45`), so both reaches are mixed and the one that scores better is kept:
one alignment parameter, chosen on the score, and printed with the reach it came from.

The fit tries every sample of the reach. A cue's waveform correlation has lobes a few samples apart,
so a grid of every eighth sample with a fine pass of eight either side lands on whichever lobe the
grid happens to sample: `battle_melee_hit_spark`'s `cast_core` read `0.984`, `0.935` or `0.947` as the
engine's recording started a sample earlier or later, where the full search reads `0.997` on each and
its offset follows the shift sample for sample. Harness-only.

<a id="the-piecewise-cast-fit"></a>
**The piecewise cast fit.** One offset holds a cast whose keys keep one shift against retail's. A cast
whose keys drift partway through fits that offset to its louder stretch, and a cue a vsync off its
retail copy does not correlate, so the row reads how much of the cast sits at one shift, not how far
the rest is off. It also reads the mix: where the score or the resumed SPU's held voices carry most of
a window's energy, the cue can sit anywhere. On the Rage string `cast_core_corr` reads `.9922` while
its cue windows, taken alone at that offset, read `.067`.

`pcm_retail::piece_cast_score` refits each half second whose cast is not silent within four vsyncs of
the chosen offset (a CD-seek wait's voice on its own offset, the track as the mix re-rendered it), on
what the track leaves of the recording, and reports three readings beside each cast channel:
`piece_<channel>_at_offset` (the windows' median correlation at the cast's offset),
`piece_<channel>_corr` (at each window's own shift) and `piece_<channel>_shift` (the mean distance
of that shift from the offset, in vsyncs). `audio-pcm.py` prints them under `--check` and never
counts one a drop, as it does `place_` rows. The `cast` channel's windows keep the score's residue
and read noisier than `cast_core`'s, and a sustained tone's correlation repeats every period, so its
shift can land on another lobe (Megaton Press's `cast_core` reads `3.14` vsyncs at `.026` and `.9995`
on its own row).

| State, `cast_core` | `at_offset` | `corr` | `shift` |
|---|---:|---:|---:|
| `evil_medallion_rage_battle` | `.0671` | `.9922` | `1.45` |
| the same, [console twin](battle-stage-camera/frame-cost-console.md#the-console-twin) | `.0357` | `.9931` | `.80` |
| `player_steal_skeleton_pre` | `.0219` | `.9036` | `1.61` |
| `cort_mystic_circle_mid_cast` | `.9674` | `.9770` | `.47` |

The summons whose voice follows a CD-seek wait read `.98` to `.9998` at their offset, a shift of
`.3` or under. Harness-only. Grade `capture`.

<a id="a-landings-reaction-cue-keys-a-frame-early"></a>
**A landing's cue and its reaction's cue ring a frame apart.** Under a homing cast the landing pass rings the
record's cue (`0x49..0x4B`) and lands the hit, and the victim's reaction clip sounds its own cue track
(Thunder Break on `retona_viguro_v2_pre_thunder_break`: `0x56` on party seat `0`). Retail's probe
(`seats.csv`) has the reaction staged at `+0x1DA` on the landing vsync and committed at `+0x1D9`, its cue
cursor `+0x1F6` at `1`, on the next game frame: `3` vsyncs on
Thunder Break, `7` on Gaza's Astral Wave, the [cast-sequence](../tooling/cast-sequence-oracle.md#the-sound-channel)
films' `0x4A` / `0x56` and `0x4A` / `0x62` pairs. The cause is the battle frame order: the cast tick
`FUN_801E09F8` runs from the draw, after every node's tick, so the victim's node commits the reaction
a pass later ([the order inside the pass](battle-stage-camera/frame-step.md)). The port runs the cast tick at the
tail of its anim pass (`World::tick_battle_anim_pass`), and the next pass's walk sounds the reaction's first cue.
Over the harvested enemy-cast films (`<scene>_<monster>_pre_<spell>`), the landing cues `0x48..0x4B` pair a median of one
tick off retail's on that order and all inside the six-tick tolerance, where the head-of-pass seat rang every one late, a
median of four ticks. What is left follows the flight's own length: Thunder Break's lands five ticks on, behind retail's
step-`4` frames at the head of `0x2D`.

Over the cast films' cue channel the same order reads from the other side. Their clock pairs the
two sides state by state, and on it the landing cues (`0x48..0x4B`) never pair at offset `0`: five in six
sit a game frame late in the port (median `+3` vsyncs, `+8` on Gaza's step), while the reaction cues beside
them (`0x56`, `0x5C`, `0x62`) pair at `0` in most films. Retail rings the landing cue in the last frame
of the flight state `0x2B` and leaves it for `0x2C` on the next frame, with the reaction's commit; the
port lands, leaves the state and commits in one tick (`World::tick_homing_slots_with` into
`fold_pending_cast_target`). No cue table or key-on rule differs on any of those casts.

<a id="the-duck-names-the-states-tick"></a>
**The duck names the state's tick.** A state taken while the summon duck ramps carries its own
instant on the engine's clock: the applied level `DAT_8007B6EC` steps one unit a vsync, and the
engine's recording writes the level it applied each tick (`<cast>.duck`). The tick where the
engine's ramp passes the state's level is the state's instant, and the fit takes a third candidate,
one vsync either side of it (`pcm_retail::duck_anchor_tick`; a level the ramp rests on or passes
twice names none). `zenoir_summon_mid_cast` stands at `195`, which the engine passes on tick `5`: its
cast fits `5.5` vsyncs from the gate, past any frame step, and reads `0.836` to `0.998`. Its gate is a
black frame, which holds still for many vsyncs, so the image corpus cannot place it closer.

That is the fit for a recording opened on the gate. Opened on [the state's own pass](#where-a-voices-lateness-sits),
Zenoir's stands a tick past the duck's and fits `0.5` vsyncs off it, and the duck's candidate is a fallback.

**The duck's candidate reaches a frame step.** The duck names a vsync, and the cast's instant can stand
a frame step off it, as off the gate. Fitted second by second against both of its retail recordings (the
full one less the track, and `.castcore`), `zenoir_summon_mid_cast`'s cast body lands `-5500` samples
(`7.5` vsyncs) from the gate in seconds `2..12`, where the duck names tick `6`. A one-vsync reach about the
duck stopped at `-5157`, and the fit fell back on the gate's step reach, which locks the closing reaction
cues (seconds `13..14`, best at `-2170`) and misplaces the body: `0.881`. The duck candidate now reaches the
state's frame step, and the channel reads `0.997`, level `-0.08` dB. Harness-only. What it leaves is the
closing cues: they fit `4.5` vsyncs later in retail than the body predicts, the ring cues of arm `11`'s
splash keying ahead of retail's ([a ring cue keys at its frame's end](#a-ring-cue-keys-at-its-frames-end)).

<a id="the-monaural-states"></a>
**Five summon states were saved in Monaural.** `theeder`, `zenoir`, `nighto`, `orb` and
`swordie_summon_mid_cast` carry the options screen's Sound word `0x800846BC = 1` and libsnd's mono
flag `_DAT_801CE330 = 1`, and every sounding voice in them has `L == R`, the larger of the two sides.
That is the fold `FUN_80067E9C` and the key-on make after the three pan stages (`lh v1,-0x1cd0(v1)`
at `0x800682BC`, the `sltu` / `move` pair to `0x800682E8`), and `Spu::mono` is the port's. The
track render takes the flag off the state
(`RetailSeqPosition::mono`), and the retail comparison corpus hands the child the state's Sound word
(`LEGAIA_SOUND_OPTION`, pinned like the Battle Camera word). The cast recordings came out
byte-identical with the word set: the cue voices these casts key are centred, so only the score
moved.

A summon ducks the score to `75` % across the cast, and the track render plays the state's own sequence
volume, so the channel renders the score under a duck as well: the child writes the audio level its
director applied each tick beside the WAV (`<wav>.duck`), and the render walks a level from the state's
own `_DAT_8007B910` one unit a vsync toward where the engine's level is heading, halved, on the track's lag
(`pcm_retail::duck_schedule`). The walk is the measurement's, not the engine's: the child's seed does not
carry the state's level (`zenoir_summon_mid_cast` stands at `192`, mid-ramp, and seeds at `215`), so the
score is rendered as retail's ramp would carry it from where the state stands. On Orb the engine's applied
level tracks a frame-stepped retail one within `8` units across the ramp.

| State | `cast` corr | Level | Offset | Reading |
|---|---|---|---|---|
| `zeto_call_wave_mid_cast` | `0.9992` | `+0.01` dB | `+159` | the voice `XA11` channel `0` lands where retail's does, at the cue gain |
| `zeto_big_wave_mid_cast` | `0.986` | `-0.03` dB | `+104` | the voice alike to `5.5` s (quarter-seconds at `0.99..1.00`); from `5.75` to `7.25` s, the party's hit and its reactions, the quarters read `0.33..0.74` with the level right, and the best fit at `6.75..7.0` s puts the engine's sounds `67` ms (four vsyncs) early. No retail cue capture of the cast exists |
| `cort_mystic_shield_mid_cast` | `0.995` | `+0.00` dB | `-1070` | the cast fits `1.45` vsyncs before its gate ([a frame step](#the-cast-offset-reaches-a-frame-step)) |
| `cort_guilty_cross_mid_cast` | `0.859` | `+0.02` dB | `-1910` | [the frame step](#the-casts-step-is-pcsx-reduxs) moves the arms; the voice `XA22` channel `5` lands within `32` ms of retail's; the cast fits `1.89` vsyncs before its gate, past the one-vsync reach that read as the ring's cues |
| `theeder_summon_mid_cast` | `0.964` | `+0.03` dB | `+389` | the score's held pad seated from the state ([below](#the-cast-channel-seats-the-scores-held-notes)); the cast ends with retail's, `17` s in, so the score is over those seconds alone; the band runs on its arm table, which the seed's `0x33` step had held off; the voice on the cast's own offset; the sweep strikes all three seats, as retail's does ([cast module](cast-module/notes-seru.md#prot-0904-theeder)) |
| `zenoir_summon_mid_cast` | `0.998` | `-0.03` dB | `-347` | opened on [the state's own pass](#where-a-voices-lateness-sits), where arm 3 drains its word to `0` exactly; [Monaural](#the-monaural-states); seconds `13..14` hold both struck seats' reaction cues ([settled](../reference/re-settled-threads/audio.md#what-sounds-at-the-end-of-zenoirs-cast)), the port's a few vsyncs late on the module's frame step |
| `nighto_summon_mid_cast` | `0.983` | `-0.08` dB | `+463` | the voice past the drive's wait aligns `9.7` vsyncs earlier than the engine's, inside the seek window |
| `orb_summon_mid_cast` | `0.993` | `-0.01` dB | `+608` | the voice `64` ms after retail's, at retail's gain (`0.906` against `0.905`); it started `0.99` s early and `0.7` dB quiet before the drive's wait and the CD volume |
| `swordie_summon_mid_cast` | `0.990` | `+0.04` dB | `-1042` | the voice `6` ms after retail's, at retail's gain (`0.906` against `0.908`); it started `0.71` s early before |
| `gilium_summon_mid_cast` | `0.991` | `+0.02` dB | `-1365` | the voice `6.0` vsyncs after mednafen's, inside the seek window; the state stands inside arm 1's `CdlSetloc` ([below](#the-selector-seeks-when-the-side-band-drops)) |
| `battle_gimard_tail_fire_a`, `_b` | `0.992`, `0.999` | `-0.10`, `+0.00` dB | | Tail Fire's two frames: the monster's own cues alone |
| `zora_glare_petrify_pre` | `0.947` | `-0.01` dB | | Glare from inside the capture band's seek ([seated](#the-capture-bands-seek)); the voice `XA23` channel `7` |
| `cort_evil_seru_magic_mid_cast` | `0.996` | `+0.04` dB | | Evil Seru Magic from inside the same seek; the voice `XA22` channel `6` |
| `cort_mystic_circle_mid_cast` | `0.962` | `+0.04` dB | | [the drain](#what-the-drain-does-to-the-cast-rows) |
| `gi_delilas_blazing_slash_mid_cast` | `0.995` | `-0.06` dB | | Blazing Slash from inside the capture band's seek, its offset on [the seated seek's reach](#a-seated-seek-reaches-a-step-and-a-vsync); the voice `XA20` channel `0` |
| `che_delilas_megaton_press_mid_cast` | `0.999` | `0.00` dB | | Megaton Press, the same; channel `1` |
| `lu_delilas_plasma_strike_mid_cast` | `0.996` | `-0.02` dB | | Plasma Strike, the same; channel `2`, [read from inside the file](#plasma-strikes-voice-starts-inside-its-file) |
| `cort_evolved_final_crisis_mid_cast` | `0.997` | `+0.01` dB | | Final Crisis from inside its voice, `XA25`, [seated off the drive head](#a-voice-under-the-gate-stands-on-the-states-drive-head); the [wipe's freeze](#final-crisis-ends-on-a-frozen-party) |
| `cort_evolved_ultra_charge_mid_cast` | `0.994` | `0.00` dB | | two windows; retail's arm `1` frames overrun their step ([below](#ultra-charges-gate-is-inside-a-long-arm)), and the voice is [seated off the drive head](#a-voice-under-the-gate-stands-on-the-states-drive-head) |

The channel also scores the rest of the Seru the library holds mid-cast, and Evil Medallion's Rage.
Five of them first read `0.14..0.33` with their level envelopes matching retail only `0.62..1.35` s
apart. Frame-stepped against the engine's band log (`<wav>.band`), four were the port keying the
voice at the wrong time ([a gate after the poll](#a-head-cue-behind-a-gate-the-detector-missed)) and
one was the replay's hold ([the hold ends at the gate](#the-side-band-hold-ends-at-the-gate)). Rage
read `0.42` because the replay's delegated fill drew two arts where retail's drew five
([a delegated seat's stream](../tooling/retail-compare/battle-camera-ease.md#a-delegated-seats-stream)); on retail's
stream and target its cues are retail's and what the row keeps is their time
([Rage's string](#rages-string-sounds-retails-cues)).

Three party actions stand beside the casts, so a strike's sound is scored as a cast's is:

| State | `cast` corr | Level | Reading |
|---|---|---|---|
| `battle_melee_hit_spark` | `0.997` | `-0.08` dB | a melee impact; `cast_core` `0.998` at `0.00` dB ([held cues once](#the-held-cues-sound-once), [the drain](#what-the-drain-does-to-the-cast-rows)) |
| `noa_levelup_fight_pre` | `0.9996` | `0.00` dB | Noa's last blow; the engine's recording ends `20` vsyncs past the Done band, before the level-up banner, and the retail cue tail is silent past `0.5` s: no cue sounds for the level-up |
| `player_steal_skeleton_pre` | `0.71` | `+0.18` dB | Vahn's arts string into the kill and the steal banner, `5.7` s of cues. Quarter-second windows fit `0.65..0.99` at their best lag, and the lag walks from `+1` to `+4` vsyncs (the engine early) over the string: [the frame step](#the-casts-step-is-pcsx-reduxs) on a party strike. The last second, cue `0x0D` decaying, fits `0.99`. Its shouts are `rand()` picks past the gate ([the stream at the gate](#the-stream-at-the-gate-is-the-states)) |

`rim_elm_gimard_seru_capture_before` is not a row: the state stands partway into its action, and the
gate replays the action from its start, about thirty vsyncs before the recording opens.

<a id="the-casts-step-is-pcsx-reduxs"></a>
**The cast's step is PCSX-Redux's.** The battle frame step carries each pass's cost into the next
frame and charges a loading CD-XA clip from the pass after its cue, both fitted to PCSX-Redux recordings
with cue-caller logs, where Guilty Cross ramps its arm step `3` then `4` and Zenoir `1`, `3` then `4`.
These recordings are mednafen's, which prices those arms at other steps. Stepped frame by frame
(`scripts/mednafen/drive-timeline.py`, the step byte `0x1F800393` beside the frame counter `gp+0x480`),
mednafen runs Guilty Cross's arms `1` and `2` at `3` and arms `3` to `5` at `2` or `3`, and Zenoir's
arms `5` to `12` at `2` or `3`, where the arm tables say `4` throughout. The frames run at their step
in both recordings, so this is the emulator's cost, not an overrun.

The sixth channel, **`cast_steps`**, runs the engine's cast on those steps: `--steps-out` writes them as
a step track (`<label>.steps` beside the WAV), and the child takes it as the cast-sequence oracle's
`--retail-steps` does (`LEGAIA_CAST_STEP_TRACK`, `RetailStepTrack`). It is harness-only and scores the
cast's sound with the two emulators' frame costs taken out; `cast` stays the engine's own clock.

<a id="the-step-track-opens-on-the-states-instant"></a>
**The step track opens on the state's instant.** The recording's frames start at the state, so the
track must start there too, not at the cast's begin, where the child's replay of the cast's opening
would spend them. A state inside the summon sustain `0x35` names its instant by the band word: the
child arms the track on the first pass that leaves the SM in the state's `(state, arm)` with
`ctx[+0x6D8]` at or below the state's (`LEGAIA_DIAG_CAST_STEP_ARM`, read off the state by `audio-pcm.py`).
On Zenoir it matters because PROT 0908's arm 3 waits for that word to read exactly `0`
(`lh v0,0x0(s8)` / `beq v0,zero` at `0x801F6E08..0x801F6E10`), and `0x35` re-reads it after the stager
call and leaves once it is negative ([state `0x35`](battle-action.md#state-0x35---summon---sustain)).
`zenoir_summon_mid_cast` stands in arm 3 with the word at `97`, and its eleven step-`3` frames and
thirty-two step-`2` frames drain it to `0` exactly. Armed at the cast's begin, the engine spent them from
arm 3's entry at `112`: the step-`2` frames carried the odd remainder past `0`, the SM left `0x35` for
`0x36` during arm 3, and arms 5 to 10 ran in a state the track never recorded. Armed on the word, every
arm from 4 to the module's `0xFF` lands within `2` vsyncs of mednafen's frame-stepped run.
A `0x70` capture gated on its module's arm word names its pass the same way: the gate is met on the
pass that lands the state's word, and the recording opens the state's frame phase behind it
(`arm_word_gate` in `audio-pcm.py`). `cort_guilty_cross_mid_cast` stands two vsyncs into that frame;
opened on the pass, its recording ran two vsyncs ahead (arm `2` at `57` against `55`) and the cast
offset fit took it up at `-1391` samples, where it now fits at `+83`.

<a id="a-ring-cue-keys-at-its-frames-end"></a>
**A ring cue keys at its frame's end.** On retail's steps the channel also holds each battle ring batch
one frame step before the director keys it (`LEGAIA_DIAG_CAST_RING_AT_FRAME_END`, in
`AudioDirector::route_world_sfx`): the frame driver drains the ring after the frame's work, so a cue keys
a frame step after the pass that pushed it ([settled](../reference/re-settled-threads/audio.md#when-does-a-ring-cue-sound-against-the-frame-that-pushed-it)).
The play hosts keep keying on the pushing tick, with the picture they show on it. On Mednafen's battle
timing, whose frames the engine prices on that machine's own clock, the `cast` rows hear the engine's own
drain: each batch keys where its pass's priced CPU work ends (`World::battle_ring_drain_vsyncs`).

| State | `cast` (the engine's steps) | `cast_steps` (mednafen's steps) |
|---|---|---|
| `cort_guilty_cross_mid_cast` | `0.859` | `0.981` |
| `zenoir_summon_mid_cast` | `0.854` | `0.881` |
| `theeder_summon_mid_cast` | `0.954` | `0.964` |
| `swordie_summon_mid_cast` | `0.990` | `0.990` |

These states are Mednafen's, and the `cast` channel's child runs Mednafen's own CD timing
(`CdTiming::Mednafen`, [emulator timing](../tooling/emulator-timing.md#cd-response-psxcdccpp)):
Theeder, Zenoir and Swordie on the steps their recordings ran, every other arm on a console's
table. Still on the engine's own clock, `cast` reads Guilty Cross `0.981` (`0.859` on
PCSX-Redux's timing), Zenoir `0.881` (`0.805`), Theeder `0.964` (`0.954`), and Swordie, Nighto
and Orb unchanged. So Zenoir's arms 8 to 12 ran at `4` because the child ran PCSX-Redux's CD
response, where Mednafen's polls take a fifth of the CPU and the recording ran them at `2`.

Guilty Cross's whole loss is the step. Theeder's is not: mednafen runs its arms `6` to `12` at `1`
or `2` against the table's `3` and `4`, and the score moves by `0.01` either way. Zenoir's arms now
match, and what its row keeps is the cast's sound against them: the ring cues of arm 12 still key
about four vsyncs ahead of retail's, two of them the arm's own lead, and the voice sits about two
vsyncs late against the track. Which emulator a console agrees with is
[open](../reference/open-rev-eng-threads.md): PCSX-Redux's entry is the CPU's alone, and mednafen's adds
a GPU wait on a CPU that costs less. The GPU wait is the table's drawing, and what moves Guilty Cross's
arms is PCSX-Redux's CD command wait ([a real console's frame cost](battle-stage-camera/frame-cost-console.md#what-a-real-consoles-frame-costs)).

<a id="guilty-cross-runs-its-capture-arms-at-mednafens-cost"></a>
**Guilty Cross runs its capture arms at Mednafen's cost.** The capture band has no Mednafen table, so
the Mednafen-timed child read Guilty Cross's arms `1` to `4` off the console's, all at `3`. The
frame-stepped recording of the state, its WAV and its key-ons taken in the same session
(`scripts/mednafen/drive-timeline.py --wav-out --keys-out`), runs arms `1` and `2` at `3`, but arm `3`'s
frames cost rung `2` (`332..335` hblanks) from its first, arm `4`'s `2` for `27` passes and `3` after,
and arm `5`'s `3` for `21` passes and `2` after; the ring's sixteen entries hold the step on `3` until
vsync `233` and drop it back at `371`. Every cue of the cast keys in arm `4`, and the key-on
accumulator `0x801CDB48` in the recording's images shows each one keyed a vsync into its pass
(vsyncs `314`, `362`, `383`, `488`, `500`), where the engine's step-`3` frames keyed it two in (the ring
drains behind the frame's work, [`World::battle_ring_drain_vsyncs`](#a-ring-cue-keys-at-its-frames-end)).
`MEDNAFEN_CAPTURE_ARM_COST_TAILS` (`crates/engine-cast/src/cast_module_frame_step.rs`) holds those rows,
Mednafen only: the child's band drops to `2` at vsync `232`, enters arm `4` at `312` and returns to `3`
at `368`, and `cast` reads `0.9813` from `0.9718`, what `cast_steps` reads on the recording's own steps.
`cast_core` reads `0.9904` from `0.9921`: arm `4`'s cues now key a vsync early where they keyed a vsync
late, the pass arm `3`'s countdown lands on at step `2`. Grade `capture`.

Swordie's loss is the step as well, and it sits in the kill. The finish's three ring cues (`0x18`
twice, then `0x27A`, at `839`, `875` and `917` vsyncs from the state) fit `4.6` to `7.6` vsyncs behind
the recording on the engine's steps; mednafen runs arms `9` and `10` at steps `2` and `3`
(`scripts/mednafen/drive-timeline.py --steps-out`). On mednafen's timing they fit `0.6` vsyncs behind, and the `cast_core` row reads
`0.995` with a tenth percentile of `0.84` (PCSX-Redux's: `0.989` and `0.28`). The cast-sequence film of the same
cast from the Gobu Gobu opener (PCSX-Redux) keys its own finish's ring cues at `dt 0`, so the cues
are not late against the game: the two emulators price the arms apart, as on Guilty Cross. What the `0.6`-vsync
fit leaves is `0x27A` itself, a rising sweep whose pitch the two sides hold within `20` Hz at every
quarter-second: a few milliseconds of phase on a sweep near `7` kHz.

<a id="the-cast-core-channel"></a>
**The `cast_core` channel: the cast with no score under it.** Every channel above renders the score
from its top and mixes the cast over it, so a cast row's loss mixes two things: the cast's own sound and
the score's reconstruction under it. The seventh channel takes the score out. A scratch copy of the
state has the open sequence bitmap zeroed and every sounding voice whose libsnd record names a
sequence (`0x801CDB50 + v * 0x36`, owner `+0x10` other than the cue slot `0x21`) stopped, its envelope
zeroed in release; mednafen records that copy (`<label>.castcore.wav`), so what plays is the cast alone
over the cue voices already sounding at the state. A held note is stopped rather than left to ring,
because a summon's duck re-volumes it (`FUN_80067E9C`, the square taper) where a resumed SPU does not:
left ringing, Theeder's held pad read `4.5` to `5` dB louder in the render than in the recording through
the seconds the cast is quiet. The engine's side is the cast recording the `cast` channel already makes,
mixed onto the resumed SPU at lag `0` on the same offset fit (`pcm-retail --resume-state <copy>
--cast-wav`); `cast_core_steps` does the same with the `cast_steps` run. Harness-only.

<a id="the-held-cues-sound-once"></a>
**The held cues sound once.** The resumed SPU renders the cue voices the state holds, and the engine's
recording holds its own copies of them: the replay keys the action from its start, so whatever it keyed
before the gate still sounds when the recording opens, and mixed onto the resumed SPU the held cues
sound twice. On `battle_melee_hit_spark` cues `0x4C` and `0x2CC`, keyed `12` and `9` ticks before the
gate, ring through the first second, which reads `3` to `3.5` dB over the recording that way while the
rest agrees within `0.1` dB. The channel's engine side is therefore a second run of the child with `LEGAIA_DIAG_AUDIO_WAV_FRESH=1`
(`<label>.fresh.cast.wav`) wherever the first run's gate held a cue voice (its log's `held cue voices`)
and the plain recording scores under `0.99`, which moves every cue voice sounding at the gate onto the
silent music bus;
a key-on that takes one puts it back on the cue bus, so a cue that steals a held voice still cuts its
tail as it does on retail. Over every cast row the fresh recording moves nothing else by more than
`0.005`, so a row at or above `0.99` keeps the plain one and its second child is saved. The `cast`
channel keeps the plain recording, since its score render holds no cue voices of the state's.

<a id="a-cast-key-on-takes-over-a-held-voice"></a>
**A cast key-on takes over a held voice.** The drainer keys a one-shot on voice `23 - cursor` whether
or not it still sounds ([the drainer's voices](../formats/sfx-table.md#voice-allocation-one-shots-descend-from-23-sustained-cues-ascend-from-7)), and the KON restarts that
voice on the new note, so the held cue it carried stops there. The resumed SPU knows nothing of the
cast's key-ons and rang the held cue on under the cast's copy. `battle_gimard_tail_fire_b` stands with
all four one-shot voices sounding and its cursor on `1`; the cast's first cue `0x16` takes voice `22`
three vsyncs on, and its first half second read `0.870` at `-0.95` dB that way. Cutting the resumed
voice `22` on that frame reads `0.999` at `0.00` dB. The child therefore writes each cue key-on's frame
and voice beside the recording (`<label>.cast.keys`), and the channel's resumed SPU stops each voice
it names on the key's frame at the cast's fitted offset (`pcm_retail::render_resumed_with_takeovers`);
the reverb it had already sent rings on. Harness-only.

Which voice the cast takes is the cursor's, and the cursor carries every one-shot keyed since boot:
`FUN_80016B6C` is its only reader and writer in `SCUS_942.54` and the overlays (`gp+0x4BC`,
`0x80016D10..0x80016DA8`). The seed replays the fight from its entry on its own history, and on most
cast states its first cue opens on another voice than the state's cursor names. The child seats the
state's cursor at its gate (`LEGAIA_DIAG_SEAT_GATE_SFX_CURSOR`, `SfxBank::seat_one_shot_cursor`), beside
the stream and the HP. On the recorded set it moves no row: wherever the seat names another voice,
the voices either side of it hold nothing the cast's first cues cut. Harness-only.

<a id="the-stream-at-the-gate-is-the-states"></a>
**The stream at the gate is the state's.** The seed replays the fight from its entry on a fixed stream,
so every `rand()` the cast draws past the gate is the replay's draw, not retail's
([the stream at the entry](../tooling/retail-compare/battle-seeding.md#the-stream-at-the-entry)). On
`player_steal_skeleton_pre` that draw is the arts shout's clip pick (`arts_voice_cue::select_arts_voice`) on
strikes `3` and `6` of Vahn's string, and a battle-timing change that moves the replay's draw count by
one re-deals it: the round prompt opening a pass later picked another pair of clips and moved `cast_core`
from `0.587` to `0.165`. The state holds the stream at its own instant, the BIOS seed word
`0x80009010`, so the child seats it on the tick after its recording's gate (`LEGAIA_SEAT_GATE_RAND`,
read off the state by `audio-pcm.py`). On that stream the steal reads `cast` `0.694` and
`cast_core` `0.665` at `-0.07` dB, where no replayed stream read past `0.59` or under `+0.14` dB; the
rest of that gap is the [frame step](#the-casts-step-is-pcsx-reduxs) and the push-to-key lead
([Rage's string](#rages-string-sounds-retails-cues)). Every other cast row moves under `0.001` but Aluru's
`cast_core` level (`-0.005` to `-0.08` dB) and Evil Medallion's `cast` (`+0.006`). Harness-only.

<a id="past-the-gate-the-hits-are-their-own-rolls"></a>
**Past the gate the hits are their own rolls.** Two more things of the seed outlive the gate. Its melee
amounts are the pushes the state's damage ring held, hits retail landed before the state
(`BattleState::forced_melee_hits`, `forced_melee_total`), and a replay that plays on prices the next
string with what is left of them. And it stands the fight on the state's HP before it replays the
action the state stands in, so a string that HP already carries comes off twice.
`noa_levelup_fight_pre` stands in `0x51` behind Noa's string, total `19`, with Gobu Gobu on `57`:
Vahn's three hits past the gate took `18`, `0` and `1` of that total against a monster on `38`, the
second rang no reaction cue, nothing died, and Gala's turn made the kill four seconds late. The
recorder drops the seed's melee amounts where it seats the stream and stands each seat on the state's
HP (`LEGAIA_SEAT_GATE_HP`, the seats' `+0x14C` read off the state by `audio-pcm.py`). Harness-only.

Frame-stepped beside it (`drive-timeline.py --seats-out`, the BIOS seed word and every seat's HP per
vsync), retail and the engine then make the same fight. Counted on the generator from the state's
word, both reach the first hit's block roll on draw `64`, `63` draws past the gate, and the hit
frames draw `6`, `7` and `5`, the effect frames `38` each, the death's frames `37`, `5`, `5`, `5` on
both sides. The hits roll `48 - 25`, `40 - 25` and `51 - 27` against the `57`, and the ring takes
retail's ids in retail's order: `17`, `81`, `25`, `7` + `540`, `82`, `25`, `7` + `540`, `81`, `25`,
`7` + `512`, `22`, `22`, `13`, each on retail's vsync through the second hit and two to four vsyncs
early from there, where mednafen's frames run at step `3` and the engine's at `2`. The level-up
jingle `0x50` and the pose's voice cue `573` follow, `38` vsyncs apart on both sides, the jingle
on retail's results frame once the load hold is the drive's
([the results sequencer](battle-round-loop.md#battle-end-retails-way---the-results-sequencer)). The row's score does not move: its span ends at the first
Done band.

| State | `cast` | `cast_core` | `cast_core` p10 |
|---|---|---|---|
| `zeto_call_wave_mid_cast` | `0.999` | `0.9998` | `1.00` |
| `zeto_big_wave_mid_cast` | `0.986` | `0.998` | `0.45` |
| `cort_guilty_cross_mid_cast` | `0.859` | `0.992` | `0.55` |
| `cort_mystic_shield_mid_cast` | `0.995` | `0.998` | `0.98` |
| `theeder_summon_mid_cast` | `0.954` | `0.990` | `0.20` |
| `zenoir_summon_mid_cast` | `0.854` | `0.998` | `-0.05` |
| `nighto_summon_mid_cast` | `0.982` | `0.998` | `0.98` |
| `orb_summon_mid_cast` | `0.995` | `0.999` | `0.99` |
| `swordie_summon_mid_cast` | `0.990` | `0.989` | `0.28` |
| `gilium_summon_mid_cast` | `0.991` | `0.996` | `0.92` |
| `zora_glare_petrify_pre` | `0.947` | `0.996` | `0.79` |
| `cort_evil_seru_magic_mid_cast` | `0.996` | `0.999` | `0.60` |
| `cort_mystic_circle_mid_cast` | `0.962` | `0.967` | `0.25` |
| `gi_delilas_blazing_slash_mid_cast` | `0.995` | `0.998` | `0.61` |
| `che_delilas_megaton_press_mid_cast` | `0.999` | `0.9995` | `0.97` |
| `lu_delilas_plasma_strike_mid_cast` | `0.996` | `0.995` | `0.59` |
| `cort_evolved_final_crisis_mid_cast` | `0.994` | `0.999` | `0.40` |
| `battle_gimard_tail_fire_a`, `_b` | `0.992`, `0.999` | `0.984`, `0.971` | two windows each |

Taken out of the score, every summon and boss cast reads `0.99` or better at the median but Mystic Circle
(`0.977`); the Tail Fire states hold two scored windows each. Where the
two halves stand alone, quarter-second by quarter-second, the level and the pan of each window agree to
`0.1` dB, and an XA voice's or a cue's octave bands to `0.02` dB, so the voices are retail's: pitch,
volume, pan and send. What the tenth percentile keeps is time, in two kinds. The hit and reaction cues
of Big Wave (`5.75` to `7` s) and Mystic Circle (`4.5` to `6.75` s) fit best `4.5` to `4.9` vsyncs early: a battle frame step, the key on the pushing tick against retail's drain at
the frame's end ([settled](../reference/re-settled-threads/audio.md#when-does-a-ring-cue-sound-against-the-frame-that-pushed-it)).
And the voices that fit at their best lag still read `0.8` to `0.9` with the band levels equal, which is
phase: the clip's start or the converter's phase a fraction of a sample apart. Glare's `cast` row is the
score, not the cast, while the cast alone reads `0.996`. Fitted note by note against the recording
(`scripts/ci/audio-note-fit.py`), its `537` notes key on the render's sample: the per-flush offset reads
`-0.04 + 0.063` a staged voice with a scatter of `0.62` samples, and `0.156 / ratio` against pitch. What
the render loses (`0.975` as rendered, `0.996` with every note at its own offset) is not a vsync: the
whole-window lag holds at `0` across every quarter-second, and the fit's few whole-vsync moves are long
looped tones and notes under the cast, where the fit locks on a period. It is nine flushes between
`3.3` and `8.3` s (vsyncs `202`, `234`, `244`, `307`, `308`, `317`, `380`, `474`, `495`), each keyed
`28` to `34` samples *ahead* of the rest, every note of the flush alike; every flush before the cast's
voice and after it fits at `0`. Moving those nine by `-31` samples lifts the score's half-second median
from `0.823` to `0.934` against the whole recording. They are the calc running ahead of the vblank's
usual stage while the CD-XA voice plays
([the calc's place in the vblank](#the-calcs-place-in-the-vblank)); Theeder's and Nighto's casts show
the same `-31`-sample flushes inside their voices. The port keys every flush at the usual stage.

<a id="the-calcs-place-in-the-vblank"></a>
**The calc's place in the vblank.** `SsSeqCalc` is not libetc's `VSyncCallback`: the SEQ start
`0x80062C80..0x80062D38` reads the tick word at `0x8007A91A` (`0` in every state, the vblank),
replaces interrupt `0`'s callback through `FUN_8005FDB8` (`InterruptCallback`, `jal` at `0x80062D30`)
with the chain `FUN_80062D98`, and keeps the old one at `0x8007A914`. The chain calls that old
callback, libetc's vsync handler `FUN_80060550` (the `VSync` count `0x8007A894`, then the eight
`VSyncCallback` slots `0x8007A874..`, of which Legaia fills one, the rumble tick `FUN_80018DB0`), and
then the calc through the word `0x8007A910`. libetc's dispatcher `FUN_8005FFFC` services every pending
interrupt bit in order and loops while any stays pending. So the flush's place in its vsync is the
dispatcher's: a PCSX-Redux run over Theeder's cast from `theeder_pre_cast_vs_gobu_gobu`
([`autorun_vblank_chain.lua`](../../scripts/pcsx-redux/autorun_vblank_chain.lua), `1400` vsyncs) enters
the chain `16.6`k cycles after the vblank on every vsync outside the voice, behind the BIOS's own
handlers between the exception vector and the dispatcher, and inside the voice (vsyncs `506..1336`, the
clip's span) about half the time `0.5` to `1.6`k cycles after it, with no exception taken at the
vblank: the dispatcher was already looping on the CD interrupt the clip's reading raises, and took the
vblank bit there. Mednafen's recordings carry the same two places, `~31` samples (`~23.8`k cycles) apart.
Which vsyncs fall early is where the CD interrupt stands against the vblank, a matter of the drive's
and the frame's timing: no phase of a sector period orders Glare's nine. Grade `disassembly` for the
chain, `capture` for the two places; not ported.

What it found on Call Wave, both from the disassembly and both confirmed by the recording:

- **The voice was Big Wave's.** PROT 0946's arm 0 forks on the caster's latch: clear, Call Wave's
  branch calls `0x150` (`XA11` channel `0`); set, Big Wave's calls `0x151` (channel `1`), and the head
  cue scan reads the first call laid out, Big Wave's. The recording's residual places `XA11` channel
  `0` at correlation `0.995`, channel `1` at `0.03`. PROT 0953 has the same shape (the charge `0x159`,
  the punch `0x15A`); both resolve their branch now
  ([cast module](cast-module.md#the-cast-voice-cd-xa)).
- **Call Wave folded as a hit.** The port landed it on its target, Zeto himself, for `289`, and his
  knockback's cues (`0x23B`, three of `0x18`) sounded `5.8` s in, `12` dB over a recording that holds
  the score alone there. Call Wave's branch never reaches the module's one damage site
  ([cast module](cast-module/camera-capture-band.md)).

Over the six seconds the per-second levels sit within `0.15` dB, and second six at `-0.4` dB. The first second keeps `+0.65` dB in
its first `100` ms, which is the recorder's start: the track channel skips that window for the same
reason.

<a id="the-mix-channel"></a>
**The `mix` channel: what the player hears.** Every channel above stands something of the state's under the
engine: its score, its SPU, its held voices. The eighth stands nothing. The child plays on from the seeded state
with both buses open (`LEGAIA_DIAG_AUDIO_WAV_BUS=all`) for as long as the recording, through whatever the state
leads into with no input: a fight's end and the field's return, a cutscene's fade into its next scene, a
minigame's front end. Its score and its scene changes are the engine's own, so no waveform lines up with the
recording's; each second is compared on its band envelopes (four bands and both sides, twenty a second) at its own
best lag. `mix_within` is the share of seconds within `2.5` dB and `mix_lag` the widest lag among them.

A score that starts late is late in every second after it, and each second is read over two, so a true lag is one its
neighbours share. A second whose best lag stands alone (more than `0.1` s from both neighbours') has found a bar
that repeats: it is read at the nearest shared lag, and the driver says so.

| State | `mix_within` | `mix_lag` | What it crosses |
|---|---|---|---|
| `noa_levelup_fight_pre` | `0.84` | `0.10` s | the battle score's ramp, the close and the field track's head |
| `rim_elm_gimard_seru_capture_after` | `0.91` | `0.10` s | the same from a scripted fight, with the river behind it |
| `minigame_muscle_dome` | `1.00` | `0.10` s | the ROUND card's line, silence, the battle theme |
| `minigame_baka_fighter` | `1.00` | `0.10` s | the duel's theme |
| `new_game_cutscene_intro_a` | `1.00` | `0.10` s | the prologue |
| `vahn_walks_out`, `rim_elm_zoom_intro` | `1.00`, `1.00` | `0.05`, `0.15` s | Rim Elm's opening: the river alone, then the town's track over it |

A battle end is read from its score's ramp on, because a replay stands anywhere in the fight's score. Both
returns' fields open within `0.1` s of mednafen's, on the [seeking drive's reads](cutscene.md#a-return-on-a-seeking-drive).
Three seconds at the Gimard field's head (`17` to `19`) fit best alone, at `+1.40`, `-0.15` and `-1.25` s; every second
from `20` on fits at `0.05` s, and at the shared lag `18` and `19` stand within `1.9` dB.

Second `16` and `17` are out of it for one cue the replay plays and retail does not, `0x24B` on the first field frames. It is the replay's: `town0b` `P1[7]`
calls out (`36 00 80 4B 02`), commits the fight (`3E 00 02`) and then parks its actor off the map (`23 7F 7F`), and a state
taken inside the fight holds no such record to resume, so the Gimard still stands by the player and speaks again. A fight
walked into plays the cue once, ahead of it (`town0b_battle_softlock.rs`, `the_gimard_is_gone_and_silent_after_its_fight`).

<a id="the-round-cards-line-waits-for-the-sled"></a>
**The ROUND card's line waits for the sled.** The Muscle Dome hub raises the line
(`FUN_8003D53C(0x1F, round, 0x54)` at `0x801CFF6C`) as the battle's pre-stage ends, and the pre-stage's last act parks
the head on `XA1`. Frame-stepped, `minigame_muscle_dome` seeks `XA1` from the pre-stage's reads on vsync `97`,
raises the line on `101`, seeks `XA32` on `121` once the first seek is done, and is heard on `164`. Started on
the parked-head figure, the port's line sounded `0.80` s early against the theme behind it; the two seeks on
the drive's law put it on retail's (`battle_cd_drive::dome_round_line_cycles`,
`AudioDirector::set_xa_start_lead`). Grade `capture` for the order, the law for the lengths.

<a id="the-drive-holds-a-summons-voice"></a>
**The drive holds a summon's voice.** Placed against its decoded channel on both sides, a summon's head
clip started up to a second early in the engine. A summon module seeks the drive to its clip file on one
arm (`FUN_8003EAE4`, Orb's `(0, 0xC)` at `0x801F6B98`) and polls it on a later one (`FUN_8003F2B8(1)`,
`CdSync(1)`, at `0x801F6BB8`), returning busy until the seek is done, and only then calls the head cue. The
battle's seek-ahead selector (`FUN_8004DA00`) has just sent the drive to the caster's fanfare file, and the
module's `CdlSetloc` blocks the game loop until that seek ends. `scripts/mednafen/drive-timeline.py` steps a
state frame by frame and logs the module phase beside mednafen's drive: on `orb_summon_mid_cast` the seek
arm holds `27` vsyncs behind the selector's `XA27` seek with the audio level frozen at `211` and almost
nothing else in RAM moving, then the `XA13` seek runs `29` vsyncs under the poll arm while the frame loop
runs. Every seek of the five summon states fits one law, `0.3` s plus a full-disc traverse a second, plus
two vsyncs of logical seek ([`battle_cd_drive`](../../crates/engine-battle-vm/src/battle_cd_drive.rs)). The
port runs that drive: the selector's seek once the side-band stage drops
([below](#the-selector-seeks-when-the-side-band-drops)), the module's own on its seek arm, both arms
held while it is busy, the head cue not called on a busy pass, and the whole frame held while the seek arm
blocks (`World::cast_drive_blocks_frame`): `World::tick` steps only the drive, and the audio frame (the duck,
the cue ring), the camera, the actors and the display-frame clock they count on stand still. Advancing that
clock alone hands the camera the held vsyncs as a catch-up on the first pass after; holding the module while
the rest ran moved `zenoir_summon_mid_cast`'s camera off retail's (`1.000` to `0.980`), which the held
frame puts back. The seek and poll arms are read
off each image (`module_drive_arms`); PROT 0903..0934 carry the pair, no capture module does.

Orb's and Swordie's voices then play at retail's level too, which the drive's wait is what exposes: the
level change under a sounding clip lifts it to the full CD volume
([the CD input volume](#the-cd-input-volume)), and Orb's duck is still ramping when its voice starts only
because the blocked frames held the ramp.

<a id="the-capture-bands-seek"></a>
**The capture band seeks its voice file too.** A monster's special or a boss cast is a capture-class
module, and the band ahead of it parks the drive the same way: state `0x6E` calls `FUN_8003EAE4(0, clip)`
(`0x801E4F40`) with `clip` the acting monster's voice file, the byte `0x800787AF[DAT_8007BD09[seat]]`
(`0x801E4F18..0x801E4F3C`), and `0x6F` polls that seek (`FUN_8003F2B8(1)`) before the module's first arm
runs. Frame-stepped, `zora_glare_petrify_pre` and `cort_evil_seru_magic_mid_cast` both stand in `0x6F`
with mednafen's `CdlSeekL` in flight to `XA23` and `XA22`'s first sectors, the files Glare's and Evil Seru
Magic's head cues then play from, and `0x70` follows `20` and `31` vsyncs on, as the physical seek's
cycles left (`9.64M`, `15.58M`) and the logical seek put it. The port does not hold `0x6F` for PCSX-Redux's `4`
vsyncs, a drive that answers any seek at once; it takes the drive law from the module's head
(`battle_cd_drive::capture_seek_vsyncs`, `CAPTURE_MODULE_LBA`), `33` vsyncs to `XA23` and `32` to `XA22`,
the file read off the module's head cue (`voice_cue_clip`). Every capture child (film, retail
comparison, this channel) keeps PCSX-Redux's hold, which its seeds stand on
([capture band's reads](../tooling/cast-sequence-oracle.md#the-capture-bands-reads)); the seat below
places a state inside the seek.

Seeded with an idle drive, a state inside that seek would run the engine's band `18` and `27`
vsyncs ahead of the recording and every sound of the cast with it.
The cast channel seats what the seek has left off the state's own CD controller (`PSRCounter`
while `DriveStatus` is `2`, plus the logical seek; `LEGAIA_SEAT_CAPTURE_SEEK_LEFT`, a harness seat), and the
rows read `0.947` and `0.996`. The summon rows that read as whole-cast shifts were not seeks
([below](#a-head-cue-behind-a-gate-the-detector-missed)).

<a id="a-seated-seek-reaches-a-step-and-a-vsync"></a>
**A seated seek reaches a step and a vsync.** The seat rounds what the seek has left up to a whole
vsync, and the poll leaves on the first pass after the seek ends, which on a step-`n` fight stands up
to `n` vsyncs past it, so the gate of a seated state can stand a step and a vsync off the state's
instant where an unseated one stands a step. The cast channel's offset fit reaches the frame step, and
`gi_delilas_blazing_slash_mid_cast` (step `2`, `14.7` vsyncs of seek left, seated `17` with the logical
seek) fits its cast `2.46` vsyncs before the gate. Inside the step's reach the fit held it `0.71`
vsyncs off, and the whole-recording lag then followed the loud cast and left the score `1.74` vsyncs
off it: the seconds the score carries (`10` and `14`) read `0.31` and `0.45`. The `cast_core` channel
never showed it, since a resumed SPU is quiet enough for that lag to follow the cast alone. A state the
child seats inside a seek takes one more reach, the step and a vsync (`pcm-retail
--cast-reach-extra 1`, passed by `audio-pcm.py` beside `LEGAIA_SEAT_CAPTURE_SEEK_LEFT`), kept like the
others only where it scores better: Blazing Slash reads `0.995` against `0.890` without it, Megaton Press
`0.999` against `0.962`, Rage `0.659` against `0.633`; Glare, Evil Seru Magic and Plasma
Strike hold. Harness-only.

<a id="the-pre-action-wait-polls-the-selectors-seek"></a>
**The pre-action wait polls the selector's seek.** State `0x0A` makes the same poll,
`FUN_8003F2B8(1)`, and the command it waits on is the battle seek-ahead selector's: `FUN_8004DA00`
seeks the acting seat's voice file once per action behind its latch `0x8007BDB0` (party Attack and
Spirit `(slot - 1) * 2`, `0x8004DAFC`; an Item `slot + 0x19`; a Magic `slot + 0x19` or `7`; a monster its
`0x800787AF` byte). `evil_medallion_rage_battle` stands in `0x0A` with mednafen's `CdlSeekL` in
flight (`2.87M` cycles left) and leaves for `0x0C` nine vsyncs on, where the seed's idle drive left
on its third: every sound of Rage's five-strike string ran six vsyncs early. The cast channel
seats the seek there too (`LEGAIA_SEAT_CAPTURE_SEEK_LEFT`, harness-only).

<a id="rages-string-sounds-retails-cues"></a>
**Rage's string sounds retail's cues; what its rows keep is time.** On retail's target (seat `5`)
the rows read `cast` `0.659` and `cast_core` `0.829`. Split into quarter-seconds and each fitted at
its own lag within `40` vsyncs, the `cast_core` windows read `0.89` to `1.00` with the level within
`0.5` dB, at lags that walk from `0` to `-6` vsyncs over the string: the cues, their pitch and their
level are retail's, and one lag per cast cannot hold a string whose strikes drift apart. Frame-stepped
(`scripts/mednafen/drive-timeline.py`, the cue ring's ids per vsync), retail's ring takes `0x11`
three times, then `0x19` / `0x4C` / `0x2CC` per strike, and the engine pushes each on retail's vsync
within one through the first three strikes. From the fourth strike on, where retail's frames run at
`4` and `5` vsyncs, the engine's land `3` to `7` vsyncs early, and its `0x1F` and `0x20` open `2` and
`5` vsyncs ahead of retail's: the [frame step](#the-casts-step-is-pcsx-reduxs), and the push-to-key
lead the port keeps ([a ring cue keys at its frame's end](#a-ring-cue-keys-at-its-frames-end)).

The `cast_steps` run had never taken the recording's steps here. The child opens a step track on the
acting seat's cast begin (`0x28` / `0x3C`) unless the state names a band instant, and a party strike
enters neither, so the track stayed unarmed and the run was the engine's own clock with the ring held.
The channel now opens such a track on the capture's gate (`LEGAIA_DIAG_CAST_SEQ_BEGIN=gate`), where
the recording opens; on it each cue keys within one or two vsyncs of retail's push plus its frame
step, and Rage's `cast_core_steps` read `0.972` (`0.855` unarmed), `cast_steps` `0.730` (`0.701`), on the step hold.
`player_steal_skeleton_pre`, the other party strike with a step track, reads `0.690` and `0.656`
on it, from `0.721` and `0.703` unarmed: its cues key within a vsync of retail's push plus step, and
what moves the score is whether the onset sits a whole step or the frame's work after the push,
which no fixed hold fits on both strings ([below](#a-ring-cue-keys-on-the-vsync-its-drain-ran-in)).
Harness-only.

<a id="a-ring-cue-keys-on-the-vsync-its-drain-ran-in"></a>
**A ring cue keys on the vsync its drain ran in.** `FUN_80016B6C` drains the ring at its head
(`0x80016BF8`) and only after the frame's remaining work reads the frame's time (`jal 0x800173BC` at
`0x8001703C`), which it stores to the ring `DAT_80084098` (`sh s0,0x0(v1)` at `0x800170B8`) before it
waits out the step. The drain stages the cue and does not key it: the cue key-on `FUN_80065034` sets the voice's
bit in the key-on accumulator `0x801CDB48`, and the next vertical blank's sound tick writes it to the SPU at its
head (`FUN_80062F98` → `FUN_80065BAC`, `SpuSetKey(1, ..)` at `0x80065F74`). So a cue sounds on the first blank
after the frame's work, not at the step's end ([the steal's key-ons](../reference/open-rev-eng-threads.md#a-real-consoles-frame-cost)): on the steal's
step-`2` frames that work runs `1.3..1.6` vsyncs and on its step-`3` frames `1.5..2.7`
(`drive-timeline.py`'s `frame_cost` column, the pacer's newest sample). The cast channels' step
tracks now carry each frame's time as a fourth column (`RetailStepTrack`, `BattleState::retail_frame_cost`),
and a held ring batch keys `cost / 263` whole vsyncs into the frame and at least one
(`LEGAIA_DIAG_CAST_RING_AT_FRAME_COST`), rounded up as retail's flush does under
`LEGAIA_DIAG_RING_DRAIN_ROUND_UP`; a track line without a time keeps the step.
On the tracks recorded with times the `cast_steps` / `cast_core_steps` rows read:

| State | Held a step | Held to the drain's vsync |
|---|---|---|
| `player_steal_skeleton_pre` | `0.690` / `0.656` | `0.837` / `0.897` |
| `evil_medallion_rage_battle` | `0.730` / `0.972` | `0.747` / `0.977` |
| `gi_delilas_blazing_slash_mid_cast` | `0.866` / `0.998` | `0.890` / `0.998` |

Zenoir, Theeder and Guilty Cross read the same either way, to `0.001`. Rounding the time to the
nearest vsync instead reads the steal `0.823` / `0.740`. Rage's step-`4` frames store the clamp `0x2BC`,
which names no time past it. Harness-only, as the hold is.

<a id="rages-strike-cues-key-on-time-or-early-on-retail-steps"></a>
**Rage's strike cues key on retail's vsync or early on its steps, never late.** The frame-stepped
Mednafen recording of the string (`captures/film-retail/_w76-s4b/rage_medfilm`, a RAM image per
vsync) shows each SFX key-on in the accumulator `0x801CDB48` (voices `20..23`) on the vsync whose
blank flushes it, and the cue ring `DAT_8007B6D8` it drained from. Against the `cast_steps` run's
own key-ons (`<label>.steps.cast.keys`, the same origin: the three opening `0x11` cues key on
vsyncs `29`, `41` and `53` on both sides), the `0x1E` strikes' `0x19` cues key within a vsync of
retail's (`77` / `77.1`, `107` / `106.2`, `179` / `178.4`, `282` / `281.6`, `352` / `350.7`), and the
landing pairs `0x4C` / `0x2CC` key `0.5` to `3.3` vsyncs early (`85` / `83.2`, `294` / `291.6`,
`360` / `356.7`). Read off the rows, a frame's length is uncertain by one either side (the frame
counter `gp+0x480` bumps at the head of `FUN_80016B6C`, after the frame's logic, so its rows
straddle two real frames). Harness-only, as the track is.

<a id="a-frames-length-is-timed-off-vsyncs-return"></a>
**A frame's length is timed off `VSync`'s return.** `VSync(n)` (`FUN_8005FB84`) stores the vsync
count it returned on to `0x800797D4` (`0x8005FCA0`), so in a per-vsync RAM image a game frame opens
on the vsync that word changes to and lasts to the next change, with no row's straddle. The pacer
passes `VSync` the step the frame before stored (`lbu a0,0x7e(a0)` at `0x800171B0`, `0x1F800392`)
and only then copies the new step over it (`0x800171D8`), so a frame whose work runs past that
step's last blank runs on to the first blank after it: the first frame of a costlier run overruns.
On the Rage string three frames do, each by one vsync and each the first of a step-`4` run whose
work (`gp+0x3AC` `842`, `824`, `820` hblanks) ran past three vsyncs on step `3`: at vsyncs `78`,
`283` and `353` from the state. They sit ahead of the first, fourth and fifth strikes' landing
pairs, the three that key earliest (`1.8`, `2.4`, `3.3`, the running gain `1`, `2`, `3`).
`scripts/mednafen/vsync-step-track.py` writes a step track off such a recording's images, the frame's
raw time as its cost and each overrun as `over=n` (`drive-timeline.py --steps-out` writes the same
word off its own rows), and a frame the track names runs its step and those vsyncs
(`RetailStepTrack::last_over`). On the Rage track it writes, `cast_steps` reads `0.9918` (`0.7466`
on the counter-keyed track) and `cast_core_steps` `0.9911` (`0.9769`); the overruns alone, added to
the counter-keyed track, read `0.9111` and `0.9849`. The steal's track carries one (`cast_core_steps`
`0.9040` from `0.8967`). Theeder's summon-load frames run `19` and `21` vsyncs past their step, blocked
inside the module's CD reads, which the engine's drive model already times: spanned as well, its
`cast_steps` falls to `0.4634`, so its track, and the other summons', carry none. A re-recorded track
also opens on another frame than the WAV beside it (the emulator runs while it is paused), so the word
is carried onto the WAV's own track by matching the two sequences, not by re-recording it. On the engine's
own clock the frame-span law already prices such a frame (`frame_clock::frame_span` on the step the
frame before stored); what parts its strings from retail's is the step each art's census reads
([below](#rages-frame-cost-parts-art-by-art)). Harness-only, as the track is. Grade `disassembly` +
`capture`.

<a id="a-track-and-its-wav-from-one-session"></a>
**A track and its WAV from one session.** Recorded with its WAV in one stepping session
(`drive-timeline.py --wav-out`), a whole re-recorded track still does not stand in for the installed one
on most states, and the clock is not why. Guilty Cross's, Zenoir's, the steal's, Swordie's and Blazing
Slash's WAVs come out sample-equal or within `0.99` second by second of the installed ones; Theeder's
part after fifteen seconds (Mednafen's CD timing). Scored on the new WAV and track: Zenoir's `cast_steps`
reads `0.998` from `0.9977` (its level `+0.08` from `-0.03`), Guilty Cross's `0.9798` from `0.9813`,
Blazing Slash's `0.9931` from `0.9952`, Swordie's `0.9898` from `0.9901` with its two CD-load overruns
(`19` and `21` vsyncs) dropped, and the steal's `0.509` from `0.837`: its track carries one frame more
ahead of the overrun at line `38`, where the installed track's carried word stands on line `37`. Theeder's
reads `0.9656` from `0.9644` with every `over=` dropped and `0.9675` with only the CD-load ones dropped
(`cast_core_steps` `0.9924` from `0.9937`); spanned whole it falls to `0.436`, as above. On the Rage track
the `cast_steps` run keys every cue on the vsync Mednafen's key-on accumulator `0x801CDB48` names in
the frame-stepped recording (`_w76-s4b`'s images, the `28` cue-voice key-ons to vsync `431`), through all three
overrunning frames. On the engine's own clock the same string keys `+1`
to `-6` vsyncs off by its end, the census of [each art](#rages-frame-cost-parts-art-by-art). Grade `capture`.

<a id="the-other-arm-word-casts-hold-the-stills-step"></a>
**The other arm-word casts hold the still's step.** Mystic Circle, Big Wave, Mystic Shield, Ultra Charge
and Final Crisis replay with the still's seeded step (`LEGAIA_BATTLE_FRAME_STEP`, `4,112` on Mystic
Circle, `2,112` from arm `5` on Big Wave), which holds every `0x70` pass after the gate, so no capture
arm table reaches their `cast` rows. Their one-session Mednafen recordings
(`captures/film-retail/_w78-s3/rec`) run Big Wave's arm `6` at `3` then `4` (vsyncs `66`, `167`) where
the held child runs `2` throughout, and Mystic Circle's arm `3` at `3`. Released on the recording's first
tick, the children's bands follow those steps to a few vsyncs, and the rows stay where they were
(Big Wave `0.9863`, Mystic Shield `0.995`, the rest within `0.0001`) but Mystic Circle's, which falls to
`0.9594` from `0.962`. Its arm `2` opens by vsync `12` on Mednafen as on the child (a run paused at once,
`--settle 0`, shows it on its first image): a longer settle leaves the first image at `18`, and the
gap's frames are filled in at the state's step, so a track's opening frames stand only as far as the
first image. The steal's
re-recorded track, cut either way (`--steps-out` or `--vsync-steps-out`), carries `37` step-`2` frames
ahead of its overrun where the installed one carries `36`. Dropping every `over=` leaves `cast_steps` at
`0.424`, and dropping that one frame gives back the installed track's `0.837` exactly, so where the track
opens is at issue, not the overrun. Grade `capture`.

<a id="what-the-drain-does-to-the-cast-rows"></a>
**What the engine's own drain does to the cast rows.** With each batch keyed where its pass's priced work ends
(`World::battle_ring_drain_vsyncs`, Mednafen's timing), the tail cues close on the recording: Viguro's `cast_core`
level reads `+0.02` dB for `-0.10`, and quarter-second by quarter-second Mystic Circle's hit cues fit `2.5` vsyncs
early where they fitted `4.5`, its tail `1.5` where it fitted `2.5`. Its `cast_core` median falls with it, `0.967` from
`0.977`: the windows are scored at the cast's one offset, where a cue two vsyncs off correlates by its phase and not by
its distance. `player_steal_skeleton_pre` reads `cast_core` `0.927` from `0.653` and `cast` `0.724` from `0.800`
([below](#the-steals-frames-stand-on-a-rung)). `battle_melee_hit_spark` reads `cast` `0.997` from `0.9996` for another reason. Its voice is seated on
the state's drive head, so it stands on the state's instant, and its held cues now key a vsync later against it: one
offset cannot hold both. The cues alone read `0.998` at `0.00` dB, from `0.998` at `-0.05`.

<a id="the-steals-frames-stand-on-a-rung"></a>
**The steal's frames stand on a rung.** Under the string's two afterimages retail's frames wait on the GPU, and the
pacer's entries read `516` and `520` hblanks where step `3` begins at `0x1FF` (`511`). Those two hold the string on
step `3` through `0x1F`. The engine prices the same tables at `488` to `503`: the packets agree (`455` hblanks of
polygons against `462`), and the rest is about a hundred small faces retail links and the engine leaves out. So its
string runs eight passes at step `2` there, and the last two seconds' cues key two vsyncs off. The cast alone is
retail's closer than it was; the full mix scores those seconds at one lag on a high tone, where two vsyncs read as noise.

<a id="final-crisis-ends-on-a-frozen-party"></a>
**Final Crisis ends on a frozen party.** The state stands its party at `1` HP, so the hit fells all
three, and the engine's recording held two sounds retail's never does: at `+17.3` s and `+18.8..19.5` s,
each fallen member's clip-`7` cues (the thud `0x12` and a cry, `0x56` / `0x62` / `0x5C`). Retail commits
the clip and never reaches the cue frames, because PROT 0961's arm 5 freezes the fallen and ends the
fight on its last pass ([the wipe freezes the fallen](cast-module/routine-catalogue-bodies.md#the-fourteen-phase-chain-bodies)). With the
freeze and the end in, `cast` reads `0.997` at `+0.01` dB (from `0.994` at `-0.10`) and `cast_core`
`0.999` at `0.00` dB (from `-0.11`). Grade `disassembly` + `capture`.

Viguro's level is no missing voice either. With its cues keyed on the pushing tick the row read `-0.13` dB, and second by second its `cast_core` reads `0.00` dB
until the band's last arm, and retail's ring takes the three monsters' `0x18`, `0x18` and `0x27A` at
`+1186`, `+1222` and `+1264` vsyncs where the engine pushes them at `+1188`, `+1224` and `+1266`. Nor is
it the voices. Cue `0x18` keys two voices (tones `4` and `5`), so three of them in one drain make six
passes of the one-shot cursor over battle's four voices `23..=20`: the two voices the cursor visits
twice keep their last pass ([one-shots descend from 23](../formats/sfx-table.md#voice-allocation-one-shots-descend-from-23-sustained-cues-ascend-from-7)),
and two copies of each tone sound whatever the cursor's start. The port keys the same four
(`SfxBank::play_entry`). Fitted at a free lag, the stacked onsets read `0.92`, `0.98` and `0.71` at the
recording's level, all at about `1.9` vsyncs: the offset is the tail's time against the alignment the
rest of the cast sets, not how the voices sum. Grade `capture` + `disassembly`.

<a id="rages-frame-cost-parts-art-by-art"></a>
**Rage's frame cost now runs with Mednafen's.** Retail commits the string's arts `0x22`, `0x26` and
`0x25` at `+66`, `+131` and `+244` vsyncs from the state, and the engine at `+66`, `+130` and `+245`;
both seat every art on dynamic slot `0x11`, so both draw the ghosts. Each frame's priced cost on the
engine's own clock against the frame time `gp+0x3AC` of the frame-stepped Mednafen recording
(`captures/film-retail/_w76-s4b/rage_medfilm`, `frame-cost-film.py`) reads within about ten hblanks
across the whole of `0x1E`. That includes `0x25`'s last fifteen frames, which both price over `0x2D0`
(retail `824..861`, the engine `831..860`), so both go to step `4` at vsync `286`. Retail's census
there, read in the interpreter on the recording's own images (`retail-exec battle-cost --frame-image
--console-clock --mode fates`), adds a `416`-polygon body draw at the frame of vsync `282`: the party
member the string had left off its draw list since `+85`, which the engine's census restores at `392`
polygons on the same frame. What still parts the own clock from retail's is `0x1F`'s two frames with
one ghost up: the engine prices them `726` where Mednafen's run `708` and `709`, over the step-`4` edge
by six hblanks, so the engine goes to `4` at `348` where retail's stays on `3` to `356`. From the
landing pair at `352` on, every cue keys four to six vsyncs early (`364` at `359`, `384` at `379`, `423`
at `417`), and `cast` reads `0.8493` where the recording's steps read `0.9918`. Grade `capture`.

The port runs the selector on every battle frame (`World::tick_voice_seek_selector`, over
`legaia_engine_battle_vm::battle_voice`) and its `0x0A` waits on the seek. The seek leaves from where
the head stands: `summon.dat` after each initiative pick's side-band read, since the selector declines
while that stage is up, or the file of the last battle CD-XA clip. Which drive times it is
`WorldToggles::battle_cd_timing`: a console's and Mednafen's take the drive law; on PCSX-Redux each retail
`0x0A` of `battle_item_target_gaza2_retail`'s round leaves on its first pass, so its seek holds nothing
(`PCSX_REDUX_SEEK_VSYNCS`); a film's drive seat replaces either. Play runs a
console's, so a player's actions wait as a console's do; every PCSX-Redux film and comparison child
keeps PCSX-Redux's. A party seat's category is the one its commit stamps (the round flow's pending
command, a Rage seat's Attack); the last monster seat, `7`, reads its formation cell at `0x8007BD10`,
the party order's first byte, as retail does.

<a id="ultra-charges-gate-is-inside-a-long-arm"></a>
**Ultra Charge's arm runs on overrunning frames.** `cort_evolved_ultra_charge_mid_cast` stands in `0x70`
arm `1` with the voice (`XA25` channel `0`) `344` vsyncs into its clip: mednafen's head is `865`
sectors past the read's start, `150` a second. Arm 1 is a countdown: arm 0 seeds `0x801F89AC` with
`scale * 3 << 7` (`0x801F6B44..0x801F6B60`, the game-speed byte `0x1F80037D`, `8`), and each pass
subtracts `0x1F80037D * 0x1F800393` (`0x801F6C70..0x801F6CB4`), so the arm lasts `384` vsyncs on
frames that run their step. The state's word reads `584`, and the engine's child opens its
recording `311` vsyncs into its `387`-vsync arm, with `3072 - 311 * 8 = 584` left: the gate stands
on the state's countdown. Retail's frames do not run their step there: frame-stepped, arm 1's
frames take `5` vsyncs (one `6`) under step byte `4`, so the `584` drain in `95` vsyncs where the
engine's take `76`, and the voice the countdown started stands `38` vsyncs further into its clip
at the state. Both of the row's windows were that overrun, a frame cost past the step's top rung,
not a sound or a gate defect; the voice is now seated where the state's stands (below).

<a id="a-voice-under-the-gate-stands-on-the-states-drive-head"></a>
**A voice under the gate stands on the state's drive head.** The gate keeps the game's clock, and a
voice keyed before it keeps the wall clock, which overrunning frames move without moving the game's.
A state saved while a battle clip plays holds the drive reading it (`DriveStatus` `5`, the drive word
`0x8007BC20` set), its head `CurSector` past the `CdlSetloc` target `SeekTarget` the clip started from,
filtering channel `FilterChan`. Placed against the decoded channel, each recording's voice stands
`FilterChan + 2.6` sectors behind that head at `150` sectors a second, within a sector over six states
(Ultra Charge's `865` against `862.0`, Guilty Cross's `174` on channel `5` against `166.2`, the melee
spark's `154` on channel `9` against `142.4`). `audio-pcm.py` reads that position off the state and
the recorder stands the engine's sounding clip there at its gate (`LEGAIA_SEAT_GATE_XA_SECONDS`,
`StreamResampler::seat_xa_seconds`) when the two stand further apart than the frame step: inside a step
the gap is the gate's own placement off the state's instant, which the cast offset fit takes with the
cues. Ultra Charge's voice moves `0.63` s and reads `cast` `0.994` and `cast_core` `0.9995` where it
read `0.145` and `0.105`; Final Crisis's moves `0.039` s and its `cast` reads `0.994` where it read
`0.927`. Call Wave, Guilty Cross, Mystic Shield, Mystic Circle and the melee spark stand within their
step and are not seated. Harness-only: the gap is the engine's frame-overrun model against mednafen's.

<a id="plasma-strikes-voice-starts-inside-its-file"></a>
**Plasma Strike's voice starts inside its file.** The Delilas trio's finishers all play from
`XA20.XA`, clip `0x13`: Blazing Slash on channel `0`, Megaton Press on `1`, Plasma Strike on `2`.
The clip starter moves that last request alone: it converts the slot's position to a sector, and
when the clip is `0x13` and the channel `2` it adds `0x10` and converts back before the `CdlSetloc`
(`li v0,0x13` / `bne s3,v0` / `bne s4,s1` / `addiu a0,a0,0x10` at `0x8003D670..0x8003D690`), then
takes the stop point from the moved start. Frame-stepped from `lu_delilas_plasma_strike_mid_cast`,
the arm's `CdlSetloc` targets `104521` with the file at `104505`. In an eight-channel interleave
the first sixteen sectors hold two of channel `2`'s, `0.107` s of the voice. The port read every
clip from its file's first sector, so Plasma Strike's line sounded that much late and opened on
audio retail never plays. The module's phases agree within two vsyncs, and the voice ran `7.8` vsyncs
behind the recording. The `cast` row read `0.447`; with the moved start it reads `0.996`, and
`cast_core` reads `0.995`. Port: `xa_clip_bank::read_start_sectors`, which both lazy readers and
the clip cut take.

<a id="the-cast-channels-seek-window"></a>
**The cast channel's seek window.** The drive's seek time is not one number: it varies across drives and
across emulators (PCSX-Redux answers these seeks in `1..4` vsyncs, mednafen in the times above), and the
port keeps one model of it. The cast channel therefore accepts any wait inside a window rather than the
model's to the vsync. The child writes, beside the WAV, whether the module's arm waited on the drive on
each recorded tick (`<wav>.drive`, `World::cast_drive_waiting`). Where it did, the recording before the
wait's end mixes on the cast's own offset, and the part after it (the voice) is fitted on its own over
the first three seconds, at any shift from the engine's whole wait earlier (a drive that answered at once)
to `max(8, wait / 2)` vsyncs later (`pcm_retail::fit_cast_offset_after_wait`, the margin shared with the
[cast-sequence oracle](../tooling/cast-sequence-oracle.md#cd-seek-waits)). The search runs on loudness first
(256-sample blocks) and on the waveform only inside one block of that: a voice's waveform
correlation repeats at its pitch period, and a grid over it once moved Gilium's voice a period
on a cue tail `29` dB under it. `audio-pcm.py` prints each
state's wait, the voice's shift against the cast's offset and the window searched, so the tolerance is
never silent. The seek arm's passes held on the side-band stage are not part of the wait: they wait on
the applier, not the drive. On the five summon states with a wait the voice lands `-6.5` vsyncs from the
cast's offset on Theeder, `-7.7` on Nighto, `+3.2` on Orb, `0.0` on Swordie and `-7.8` on Gilium. These
shifts are against mednafen, the emulator the seek law is fitted to, so they are a residual of the port's
drive and of the band ahead of the module that the window covers, not emulator variance.

<a id="the-drive-takes-a-vsync-a-tick"></a>
**The drive takes one vsync a tick.** `World::tick_cast_drive` steps the drive on every vsync of a cast, and a pass
of the module's code steps it no further. Stepped by each of a tick's passes as well, a step-`2` summon's seek
runs half again as fast as the console's. From the side-band stage's drop to the voice, frame-stepped, Orb takes `65` vsyncs and
Swordie `48`: the port read `56` and `38`, and reads `68` and `47` on one vsync a tick. Two more
measurements agree. With the seek seated where the state's drive stands (below), Vera's voice fits `0.0` vsyncs
from the cast's offset, where it had fitted `+6.7`; and Gola Gola's, Palma's and Horn's `0.0`, `-1.1`
and `-1.9`, where they had fitted `-7.2`, `-22.0` and `-17.2`.

<a id="a-summons-seek-is-seated-at-the-gate"></a>
**A summon's seek is seated at the gate.** A state inside the sustain `0x35` with the side-band stage down and
a seek in flight holds what is left of that seek in mednafen's CD controller, as the
[capture band's](#the-capture-bands-seek) does, and the child takes it at its gate
(`LEGAIA_DIAG_GATE_SEEK_LEFT`, harness-only). Unseated, `nova_summon_mid_cast` stood on its seek's last vsync
with `22` to run in the replay, and the voice window could not reach back that far: the whole-recording lag
followed the loud voice and left the score `1.3` vsyncs off it, `0.950` for `0.998`. Ahead of the module's own seek
the one in flight is the battle selector's, and it is seated the same way (Gola Gola, `17` of `25` vsyncs left). A
replay still behind its stage drops it and takes the selector's seek at that point. Opened on the state's own pass, the
replay's drive needs little of this: Nova's, Barra's, Mushura's and Vera's seeks stand within a vsync of what the
state's controller has left, and their voices fit within `0.6` vsyncs of the cast's offset.

<a id="where-a-voices-lateness-sits"></a>
**A recording opens on the state, not on its still.** The still's gate is the *displayed* frame's, two passes before
the memory a recording plays on from, and a state is saved some vsyncs into its own pass. A recording opened on the
gate runs that much early, and every sound past the close-up stood `7` to `10` vsyncs late against retail. The child
opens on the state's own instant instead:

- **The pass.** Inside the summon sustain `0x35` the band word `ctx[+0x6D8]` names it (`LEGAIA_DIAG_AUDIO_WAV_ARM`,
  the step track's `band_instant`). Inside the close-up (`0x33`, `0x34`) the accumulator `ctx[+0x87C]` does: it takes
  eight a vsync, and its distance from the gate's own is the vsyncs between the two (`LEGAIA_DIAG_AUDIO_WAV_LAG`).
  The step track opens there too.
- **The vsync in the pass.** libetc's `VSync` stores the vblank count as the pacer's wait returns (`0x800797D4`), so
  the counter `0x8007A894` less it is how far into the pass the state stands (`LEGAIA_DIAG_AUDIO_WAV_PHASE`, as a
  [walk film](../tooling/walk-film.md#the-game-frames-phase) reads it). `nova_summon_mid_cast` stands on the last vsync of a step-`3` pass.
- **The frame times behind it.** A held seek's clamped entry keeps the band on step `3` for the sixteen passes it
  stays in the pacer's ring, so the state's ring is seated (`LEGAIA_DIAG_GATE_COST_RING`). It decides more than a
  vsync on `zenoir_summon_mid_cast`: arm 3 waits for the word to read exactly `0`, and from `97` eleven step-`3`
  passes and thirty-two step-`2` ones get there. With sixteen of the first the word steps over `0`, `0x35` leaves in arm 3, and
  arm 6 opens `20` vsyncs late.

Frame-stepped from each state's first vsync (`drive-timeline.py --settle 0.15`) against the engine's tick log of the
same child, both clocks then agree arm by arm:

| State | Arm 1, retail / engine | Voice, retail / engine |
|---|---|---|
| Orb | `+23` / `+23` | `+90` / `+89` |
| Theeder | `+86` / `+84` | `+229` / `+228` |
| Nighto | `+38` / `+38` | `+180` / `+183` |
| Swordie | `+41` / `+41` | `+94` / `+92` |
| Gizam | `+56` / `+57` | `+200` / `+202` |

Times count from the state's instant. Zenoir's arms 5 to 11 open within `2` vsyncs of retail's. Harness-only.

The seek arm's wait was two vsyncs too long and is fixed: `CdControl` accepts the next command at the end of
the physical seek, ahead of the logical seek's tail, so the arm's blocking `CdlSetloc` leaves the seek hold
then, and the new `CdlSeekL` starts at once without the old seek's tail on it (`CdDrive::seek_when_ready`);
retail's arm 1 leaves `35` vsyncs after Orb's selector seek issues, `24` on Theeder and `23` on Swordie,
each the modelled seek less the `2`. The poll arm's `CdSync(1)` does wait the tail, so the second seek's
`30` vsyncs on Orb are unchanged. Voices moved `2..3` vsyncs earlier against mednafen; the ring's cues do not
depend on the seek.

<a id="a-head-cue-behind-a-gate-the-detector-missed"></a>
**A head cue behind a gate the detector missed.** Mule, Iota, Puera and Slippery read as whole-cast
shifts, and frame-stepping says why: their CD-XA voice keyed early in the port. Each module's cue
arm returns busy on a gate of its own as well as the drive poll, and
`head_cue_waits_arm_gate` read only Gilium's shape (a branch to the busy return ahead of the poll).
Mule's PROT 0929 arm 2 tests its band word after the poll (`lh v0,0x6d8(s3)` / `bne v0,zero` at
`0x801F6E24..0x801F6E2C`) before `0x170`. Iota's 0921 drains a countdown and leaves on a `j` to the
busy return, with a `blez` over it to the poll. Puera's 0922 and Slippery's 0920 leave one word ahead
of the busy return, on a copy of the poll branch's delay slot. Retail keys
`mule_summon_mid_cast`'s voice `171` vsyncs from the state, on the pass `0x35` hands to `0x36`; the
port keyed it at `+103`, `1.1` s early, and now keys it at `+178`. A `j` counts only with the branch
over it to the poll, so a previous arm's closing jump to the shared busy return is not read as a
gate (Theeder, Zenoir and Aluru test their band word on the arm ahead of the poll's).

<a id="the-side-band-hold-ends-at-the-gate"></a>
**The side-band hold ends at the gate.** A replay whose state stands on a side-band wait arm holds
that arm busy until the band's other clocks reach the frame (`PhaseGate::steer`). A hold that runs on for
as long as the engine stands on the arm keeps a child that plays on past its gate from ever running the arm on
the engine's own stage: `jedo_summon_mid_cast`'s arm 2 would hold until `0x35` ended, `76` vsyncs past
retail's exit, and key the voice `1.3` s late. The hold ends on the gated frame
(`PhaseGate::release`). Harness-only.

**When the word does not place a state.** Two band states open by their drive
([the rest open on the word](#where-a-voices-lateness-sits)). A state saved while its arm's `CdlSetloc` blocks the loop
(Gilium, Gola Gola, Palma, Horn) opens on the replay's own wait on that arm: retail's pass drained the word before it
blocked, where the replay holds ahead of the drain. A state with the module's seek ahead and nothing in its CD
controller to seat opens at the gate, and the seek window fits the voice. A recording that opens inside the Done band stops past the band's exit, so
`zora_glare_petrify_post` (`0x51`) records the cast's tail. Harness-only.

**A call behind its arm's own gate.** Gilium's PROT 0923 arm 2 drains a countdown (`0x801FA4F8`,
`bgtz a1,0x801F8B5C` at `0x801F6CAC`) before it polls the drive and calls `0x16E`; the port raised the cue
as soon as the drive was idle, while the countdown still held the arm, and the voice started `0.59` s early
- under a duck still ramping, so the level step lifted it to full CD volume where retail's plays at the cue
level. That is the `-1.35` dB the row read. `head_cue_waits_arm_gate` reads the shape off the image (a branch
to the poll's busy return ahead of the poll, within the arm); of the band only PROT 0923 has it, and its cue
lands on the pass the arm's hold lets through.

<a id="the-selector-seeks-when-the-side-band-drops"></a>
**The selector seeks when the side-band drops.** Frame-stepped, every summon state shows the same order:
the module's seek arm (Gilium's arm 1, `0x801F6BEC`) first returns busy on the side-band stage
`ctx[+0x276]` while the cast's last `summon.dat` slot is still being consumed; on the vsync the stage reads
`0`, the selector seeks the drive to the caster's clip file (Orb's state shows the latch `0x8007BDB0` at
the selector's `0x1A` with the `XA27` seek just issued), and the arm's own `CdlSetloc` then holds the loop behind that seek. The stage drops `8`
vsyncs into Theeder's arm 1, about `7` into Gilium's, `4` into Swordie's and at Orb's entry. The port issued
the selector's seek as the cast armed and stepped the drive only on the module's passes, so the seek ran
from the arm's entry and the loop froze there, with the side-band wait ahead of it gone. Gilium's arm drains
its countdown on those passes (`gilium_summon_mid_cast` stands on arm 1 with the word at `456`, the stage
`0`, the drive finishing the selector's seek), and its state is a frame inside the freeze: the replay's gate,
on the fade's age, opened only after the port's freeze and stood the engine `17` vsyncs nearer the voice.
Now the drive steps every vsync (`World::tick_cast_drive`), the selector's seek waits for the stage
(`CastFxState::selector_seek`), the seek arm polls the stage before its seek (PROT 0923 included,
`sideband_wait_arm`), and the stage's stand-in carries the first slot's seek in from the clip band
(`SIDEBAND_FIRST_SLOT_SEEK_VSYNCS`, a mednafen measurement). Gilium reads `0.226` to `0.852`; the other four
summon rows hold their correlations.

Theeder's and Nighto's voices are not held by the drive: their selector seeks and their own seeks both
land on `XA8`, so the module's seek is a few vsyncs, and the cast channel's voice fit places their voices
`9.0` and `9.7` vsyncs after mednafen's. Frame-stepped, `theeder_summon_mid_cast` reaches arm 1 `86`
vsyncs after the state, behind the side-band read (`cmd 6` reads in the `summon.dat` region,
`41347..41446` in three chunks, `30` vsyncs a slot after a first of `46`), holds the arm `8` vsyncs on the
stage, then `23` on the selector's `XA8` seek. The module writes the latch `0x8007BDB0` itself: arm 1
(`0x801F6C38`) polls the stage, seeks `FUN_8003EAE4(0, 7)` and stores `7` there, zeroing `0x8007BC20`;
arm 2 waits on `ctx[+0x6D8]` alone; arm 3 polls `CdSync(1)` and calls `0x136`. Gilium's arm 1 stores its
own clip `0xD` the same way, after the selector's `7`.

**A fold on a hidden seat held Theeder's cast.** The port lands Theeder's damage through the band's fold
on the tick the ray first strikes a seat, while the module's ray hits stay presentation. In
`theeder_summon_mid_cast` the first strike was another seat, so the fold struck the victim while the
summon band still hid it; a hidden body does not tick (`0x800474D4`), its knockdown never ended, the ray
skips a reacting seat, and arm 14's row poll held the cast past the recording with the score still ducked:
the `+2.32` dB the row read was retail's score coming back up `17` s in. PROT 0904's one damage site stores
the hit's presentation beside the HP write (`+0x04 = 0x3FF00000`, render flag `0`, `+0x21F = 2`,
`0x801F7D9C` / `0x801F7DB4`); the fold carries those stores to every monster it sets reacting
(`World::show_theeder_fold_targets`), and the cast ends on retail's second. The row's correlation reads lower
with the stores because the score's window is the cast's own seconds, and the cast ends inside it: the per-second readings over
the first `14` s are the same either way.

Per octave band the level difference is under `0.1` dB wherever no retail cue is
in the window. Mix level, panning, pitch, envelope and reverb topology are not
where the two sides differ.

**How a residual gets a cause.** A low correlation with every band's level right is
timing, and a whole-mix number cannot say whose. `scripts/ci/audio-note-fit.py` splits the
engine's render into one stem per note (`pcm-retail --stems`), and fits each note's own time
offset and gain against the recording by coordinate descent. The offsets are the measurement:
plotted against pitch, against how many voices the flush keyed and against the vsync grid, each
of the three defects below read as a straight line or a clean cluster before anything changed.
With the three modelled, the fit's own ceiling on `menu_status_town`
reads `0.9995` against the track channel's `0.998` (`0.976` against `0.931` without them), with no term left in pitch or in the flush.

<a id="the-key-ons-start"></a>
**The key-on's start.** A note's offset against the fit was `d = 4 - 3 / p` samples for a pitch
ratio `p` (regression `3.72 - 2.19 / p` over 523 notes of one recording): a fixed output delay
and a lead in *source* samples. It is mednafen's key-on, which carries the field in every state
(`Voices[n].DecodePlayDelay`, read by `psx_mednafen::PsxSpu::voice_decoder`): a key-on takes effect
after the voice's sample in hand, holds the voice for four samples with neither envelope nor
counter running, plays one more at envelope `0` where both take their first step, and reads its
interpolator from the decoder's read position, whose four taps are the stream's samples `0..=3`. So
a voice's first sounding output is the seventh after the write, at sample `3 + pitch`, with real
history behind it, and the port's too; a first output at once, on a history of three zeros and sample
`0`, would be `10` samples off against the next voice up on a low note, every note, and `-0.15` dB of level
as well, because two voices on one pitch beat against each other differently. Port: `Voice::key_on`,
`KEY_ON_START_DELAY`. What this settles is the oracle's retail, an emulator's model: no real-console
recording has been compared, the same limit as the rounding below.

<a id="the-flushs-own-cost"></a>
**The flush's own cost.** Per flush, the fitted offset is a straight line in how many voices the
flush wrote registers for: `1.15` to `1.25` samples a voice over six recordings, with under a
sample of scatter, and the counts that matter include a voice a CC7 or CC10 re-volumed in that
vsync, which is what separates `sebucus_overworld_resident`'s `1.48` against keyed voices alone from
its `1.20`. `FUN_80065BAC` walks the 24 voices and calls `FUN_8006C048` once for each with a flag up,
and that routine loops over all 24 mask bits inside (`0x8006C048`), so a call costs the same near
`920` cycles whatever it writes; the KON write `FUN_8006B854(1, mask)` comes after the walk. Under
PCSX-Redux (`autorun_kon_cycle_watch.lua`, `s3_rimelm_freeroam`, 900 vsyncs) the flush-to-KON gap is
`7.42 + 1.34 * n` samples for a mask of `n` voices, each row within `0.1` of a sample. Two voices keyed on
different vsyncs therefore land up to a dozen samples apart relative to each other, and retail's
chords sit later than its single notes by a fixed law. Port: `flush_key_on_lag` over the sequencer's
staged-voice mask, at the recordings' `1.2` (the emulator-specific cycle cost of the routine is the one
fitted number here, and the score is against mednafen). The port does not add the `7.4` itself: it
moves all music alike against nothing the port keys it to. A cue keys as the port's frame reaches it,
outside this flush, and takes the fixed delay alone.

<a id="an-emitters-level-rides-the-scores-flush"></a>
**An emitter's level rides the score's flush.** A positional emitter re-volumes its voices every
part tick through `FUN_800657D0`, which stores the pair in the voice's shadow registers and raises
its flag (`0x801CE060[v] |= 3`, `0x80065800..0x8006582C`); the flush's per-voice loop
(`0x80065E0C..0x80065F34`) calls `FUN_8006C048` for every flagged voice, the score's or not, and
writes the KON after it. So under Rim Elm's river every key-on of the score on the frame's flush
trails by the river's three voices as well. The field runs at frame step `2` (`0x1F800393`), so
the writes land on every second flush, and which one is fixed by the main loop that started the
score: over five recordings under the river, staging them on every second calc from the score's
first reads `0.997..0.998`, the other phase `0.96..0.97`, and staging them on every calc changes
nothing (a constant delay the alignment absorbs). A volume-only voice costs less than a keyed one:
the score's correlation peaks at `0.80..0.90` samples a voice (`0.85` taken), and both `1.2` and
`0.5` read lower. Before it, the note fit moved the score's percussive tones (`18DC0`, `1EC60` in
the render's SPU map) two to three samples late in the river states and within a sample in
`mei_house_inside`, and the slow-attack pads its "vsync off" lines named fitted alike in both, as
the open question had found. Port: `Sequencer::stage_external_voices` and
`flush_key_on_lag_with` (`FLUSH_VOLUME_VOICE_Q8`), staged from the emitter's volume arm
(`AudioDirector::drive_sfx_emitters` through `AudioSink::stage_bgm_volume_writes`); the oracle
reads the emitter parts off the state (`pcm_retail::EmitterStaging`). Grade `disassembly` for the
path, `capture` for the cost, which is mednafen's timing model.

<a id="a-loop-jump-does-not-wait-again"></a>
**A loop's later passes do not wait the delta behind the Loop Start.** With those two gone, `11` of
`171` flushes on `menu_status_town` were a whole vsync late: every one after the score's jump. `FUN_8006139C`'s
Loop Start reads the next delta into `+0x90` first and then saves the cursor (`0x80061410..0x80061424`),
so the saved position is *past* that delta, and the arm that loops for good discards the delta at the
loop end and zeroes the wait (`0x8006147C..0x80061490`). The event behind the marker therefore waits
its delta on the first pass only. In `music_01` that delta is usually one tick: ten tenths against a
budget near `115`, so about one event in eleven lands a vsync late after each jump, and the phase
walks on every pass. Port: `pump_vsync`, [SEQ loop markers](../formats/seq.md#loop-markers).

Below these, what the `track` channel still reads is a fraction of a sample per flush: the KON write
falls mid-sample, and the fitted line is not an integer.

**CD-XA.** The silenced recording of a state with a one-shot sounding, the resumed SPU
subtracted, is the CD input alone (`xa` channel, `--xa-wav`). On
`battle_melee_hit_spark` it is `XA2` channel 9 from source sample `35891`, and through
the port's rate converter and cue gain that channel fits it at correlation `0.9990`,
level `-0.13` dB, residual `-27` dB, with no lag drift across the `0.25` s left of the
clip. The start has to stand on the converter's six-step phase: the score repeats every six
source samples, and three off it reads `0.991` on the same audio. The `-0.13` dB is not the CD
volume, whose attenuation matrix reads unity in the state (`DecodeVolume`), and it stands across
every window; whether it is mednafen's filter against the published zig-zag rows is not settled here.
On the page, a shout fired through the live output and read off the output node
is that channel's sibling (`XA2` channel 14) at correlation `0.993` and no lag drift
across a second, at the mix's `0.81` of the decoded channel.

<a id="a-clips-start"></a>
**A clip's start.** A mid-cast state plays on into its module's head cue with no input, so a run
stepped frame by frame (`scripts/mednafen/xa-start.py`) reads the frame the starter ran off the
drive-state word `0x8007BC20`, and the same run's recording, with the resumed SPU subtracted, places
the channel's first sample by correlation. Both are on one clock, the state being sample `0`.

| Head parked in | Runs | Call to first sample, less the channel's place |
|---|---|---|
| the clip's file | 14 (Orb, Juggernaut, Viguro, Swordie, Freed, Puera, Aluru, Iota, Terra, Slippery, Gilium, Palma, Horn, Jedo) | `62` or `88` ms |
| another file (`XA8`, playing `XA7`) | 4 (Zenoir, Gizam, Theeder, Nighto) | `371` ms, within a millisecond |

The channel's place is one double-speed sector per channel, `1 / 150` s, because channel `n`'s first
sector lies `n` sectors into the file: over the runs, Juggernaut's channel `7` and Viguro's `0` read the
same base with it taken off. Each frame's bracket is a vsync wide, and the `62` / `88` split is not traced.
Port: `legaia_engine_audio::xa_start_delay`, with `module_head_seek` naming the parked file for a
cast's voice. A shout or a melee line takes the parked figure: the battle selector
([`FUN_8004DA00`](#streamed-cue-census-fun_8003eae4--fun_80019794)) has the head in that file. These are mednafen's
drive timings, and PCSX-Redux models no seek at all (`54.6` ms flat, `xa_start.csv`); no console has been
timed. The browser's output queue adds about `55` ms on the page.

<a id="a-shout-sounds-where-the-drive-reads-it"></a>
**A shout on Mednafen's drive sounds where the drive reads it.** An arts shout's `CdlSetloc` goes out
at a known point of its pass (the commit and its `"ME"` decode, `83` hblanks on the steal), and the
port already times the seek from there ([a shout loads its own pass](battle-stage-camera.md)).
Frame-stepped from `player_steal_skeleton_pre` (`captures/film-retail/_w78-s3/rec`, the drive's
`SeekTarget` and `DriveStatus` per vsync beside the recording), both shouts read `XA2` from the
parked `XA1` bank, and their channels (`9`, `14`, the stream at the gate) sound `7.24` and `9.19`
vsyncs past their passes' opening: `1901` and `1871` SPU samples past the seek's completion once
each channel's place is off, where the read restart from a paused drive and one sector
(`1237952` and `225792` cycles, `psx/cdc.cpp`) read `1906`. The parked figure, counted from the
end of the requesting tick, put both a vsync late (`52.22` and `165.21` against `51.24` and
`164.19`). On Mednafen's CD timing (`World::time_mednafen_shout`) a shout now starts at the
seek's completion plus `battle_cd_drive::MEDNAFEN_CLIP_FIRST_SECTOR_CYCLES` (the two shouts' mean),
handed to the director with the clip (`AudioState::battle_xa_start_cycles`,
`AudioDirector::set_xa_start_cycles`), and both land within `0.1` vsync of the recording. A
console's timing and PCSX-Redux's keep the parked figure. Grade `capture`.

The steal's cast-core recording (`<label>.castcore.wav`) parts from its plain recording two
vsyncs into the second shout: from vsync `210` on its cues and the voice's tail sit two vsyncs
later than the plain recording's, whose own cue key-ons the cast run matches to the sample. The
silenced copy runs its own frames there, so the `cast_core` rows of the steal score that
recording's clock past `210`, not the engine's. Grade `capture`.

**The tempo offset.** Onsets drift against mednafen at `0.29 %`: its vsync is `59.8261` Hz,
an NTSC frame of 263 lines of 3413 video clocks at 53.693175 MHz, `737.1365` samples, where
the drift zeroes (a rounder `737.13` left `20` samples of it across a recording). The port's
frame is a flat 60 Hz. Note for note the score is the same; a track reaches any bar `0.29 %`
early, by the same factor the port's whole simulation runs ahead of the console,
so the music stays locked to the game. The oracle renders at the console's rate
(`Sequencer::step_vsync`); the hosts stay at 60 Hz.

**A state's pass.** The tick stream's phase against the vsync differs pass by pass,
so a track's later pass keys some notes a vsync off its first. `--pass 0` stops where
the state's `+0x90` wait matches to the tenth of a tick, its own phase: `0.842` to
`0.971` on `minigame_slot_machine` (its ninth pass), `0.903` to `0.931` on
`menu_status_town`.

**What the second-pass hunt found above the SPU.** A state's cursor on a later pass
of its score could not be reached on some tracks, which is what led to
[how a score really ends](../formats/seq.md#loop-markers): the port restarted every
score at its end, from a marker where one existed, while retail plays four of them once
and stops, and it cut every note held across a loop end, where retail's jump leaves
the voices alone. The fix cannot be heard in a 45-second window of a looping track, so the
capture that pins it is the seq-end watch, not this oracle.

**What it found in the SPU.** With `core` as the gate: the hardware latches the
repeat address at **every** block carrying the loop-start flag (the port latched
the first only, wrong for a voice that re-enters a later loop start); the
reverb's up-sampler reads its interpolated phase on the tick that steps the network
(the port read it a tick late, a one-sample delay on every wet sample, correlation
`0.9936` against `1.0000` on the wet signal alone); rate `0x7F` holds a sustain
outright, where the port stepped it `-5` every `2^20` samples; and the page's own
`0x4000` pitch cap was not in the code.

<a id="the-spu-core-is-mednafens-to-the-sample"></a>
**The SPU core is mednafen's to the sample.** Three roundings held the core at `-43` to `-46` dB:
the decoder's prediction, the resampler's products and the reverb network's decomposition
([the network's arithmetic](#the-networks-arithmetic-decays-to-zero)). psx-spx writes the
prediction as one rounded sum, `(a*f0 + b*f1 + 32) >> 6`, and the Gaussian as four products
each `>> 15`; mednafen floors each prediction weight on its own, `(a*f0 >> 6) + (b*f1 >> 6)`,
and sums the four Gaussian products before one `>> 15`. PCSX-Redux's decoder floors the two
weights the same way. With all three on mednafen's form the resumed SPU against the recording
(output taken through the recorder's own `(x * 3 + 2) >> 2`):

| State | Residual before | after | Samples exact after |
|---|---|---|---|
| `mei_house_inside` | `-43.8` dB | `-66.8` dB | `100` % |
| `keikoku_chest_pre` | `-43.2` dB | `-73.8` dB | `100` % |
| `title_screen_new_game` | `-46.1` dB | `-78.6` dB | `100` % |

Every sample of the six seconds matches. The decoder alone took the residual to `-60..-67` dB
and the Gaussian to `95..99` % exact; three envelope and voice rules close the rest:

- **The envelope paces on a divider.** Each tick adds the rate's increment and the level steps
  when the divider carries, which zeroes it, as key-on and key-off do. A phase's first step lands
  one period after the phase starts, in the port as in mednafen; stepped on its first tick, a
  decay that crosses into a sustain of rate `0x34` would step three samples early (`mei_house_inside`'s
  voices `6` and `7` leave their decay near `0.14` s). The exponential increase past `0x6000`
  quarters its rate as mednafen's `CalcVCDelta` does (by the step below rate `0x28`, by the
  divider from `0x2C`); rate `0x7C` holds a release. Port: `AdsrState::tick`.
- **A tick sounds the level it entered with.** The hardware mixes a voice and then steps its
  envelope (`RunEnvelope` after the mix); the port stepped first, a one-sample lead on every
  envelope.
- **A sample's end block mutes ahead of its last samples.** The decoder reads four samples
  ahead whenever fewer than eleven stand from the oldest tap, so it starts on the block after a
  non-repeating end block once the newest tap reaches index `21`; there the end flag forces the
  envelope to `0` in Release, and the block's last seven samples sound at no level. mednafen
  notes the hardware's cut is earlier still. Port: `Voice::tick`.

The resume seats the divider too (`ADSR.Divider` off the state, `AdsrState::seat_divider`),
which is harness-only. The forms are the emulators', which these recordings measure; no
hardware capture separates them from psx-spx's. `audio-pcm.py` ratchets the core's residual
(`core_residual`) beside its correlation, which a sample-exact core holds at `1.0000` whatever
moves under it.

### Below the mix: the output stage

A device not at 44.1 kHz goes through
[`host_resample`](../../crates/engine-audio/src/host_resample.rs), on both hosts:
one mix core drives the cpal stream and the browser's output. The linear
interpolator it replaced lost `1.5` dB at 10 kHz and `3.5` dB at 15 kHz at 48 kHz, with
the images of a 5 to 10 kHz tone folding back at `-36` to `-23` dB; the windowed
sinc is flat within `0.1` dB to 15 kHz with its images below `-60` dB (its own
tests). A 44.1 kHz device still takes the mix untouched.

### The browser's output path

The browser's real difference from cpal is latency, not level. The mix runs on the
page's main thread, because the engine does: a cue keys the SPU directly and sounds
in the next block mixed, behind every block already handed over. So how blocks reach
the device decides how late a cue is.

[`WebAudioOut`](../../crates/engine-audio/src/webaudio.rs) hands them to an
`AudioWorkletProcessor` by `postMessage`, which needs no `SharedArrayBuffer` and so
no COOP / COEP headers, which a static host cannot set. The processor's source is
inlined and loaded from a blob URL. It plays what it holds and reports every third
render quantum: frames played, frames it played as silence, and the fewest it held.
Each report tops the queue up to [`MixPump`](../../crates/engine-audio/src/mix_pump.rs)'s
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

## Open items

- **Credits bank SPU layout** is pinned by
  `engine-audio/tests/credits_bank_spu_layout_disc.rs`, not by a listening
  check ([above](#where-the-credits-bank-lands-in-spu-ram)).
- **Miracle / Super Art shouts** answer one constant, the finisher; the
  per-constant staging inside a replacement queue is not captured.
- **Field-VM XA seek** (`FUN_80019794`, the zero-duration operand shape) has no
  engine counterpart: the port has no drive to seek.
- **SPU transfer timing** is not modelled, which is the one-key-on residual on
  `dolk2_market_noa`.
- **The direct-key blind spot is empty for battle.** `FUN_80065034`, the one cue
  key-on, has 14 `jal` sites disc-wide: the ring drainer (twice), the emitter arm, and
  the fishing, slot, dance and arena overlays, each documented on its page and ported.
  `FUN_800250D4` releases voices and keys none, so a battle cue is on the ring or it
  is a CD-XA clip (`FUN_8003D53C`), and only the ring half is in the cast oracle's
  sound channel.
- **The core's last misses are the resume's.** The [real retail PCM](#real-retail-pcm) core
  channel misses `±1` in its first seconds only ([to the sample](#the-spu-core-is-mednafens-to-the-sample));
  the envelope divider is not seated. The track channel's rest is a fraction of a
  sample per flush ([the flush's own cost](#the-flushs-own-cost)) and retail's own cues.
- **Two emitter inputs are constants.** The per-row scale pair is set once:
  the boot-time mode initialiser `FUN_8001DCF8` stores `0x80`, `0x80`, `0` at
  `0x80091658..0x80091660` (`0x8001DD60..0x8001DD74`), the pair's only writer
  in any image, so the `0x80` every state holds is its only value. The arm
  indexes it by the part's `+0x22` halfword (`lh v0,0x22(s1)`, `sll 4` at
  `0x800223F0..0x800223FC`); rows past `0` read zeros in every library state,
  so an emitter whose `+0x22` were non-zero would be silent in retail, where
  the port always takes row 0 ([above](#positional-sound-emitters)).
  The arm's other input, the options Sound word, reaches it: in Monaural it
  averages the two sides (`0x800224D4..0x800224E8`) and the direct voice
  write keeps that average, so a mono emitter sounds at the mean of its
  levels, not the larger one `Spu::mono` gives a keyed voice.
- **The Field↔Battle swap** has no retail audio trace
  ([above](#the-fieldbattle-swap-is-not-on-this-axis)); the track it picks is
  checked by the sweep's `battle_track` channel.
- **`.MAP` / `.PCH` / `.spk` / `.pac`** have no retail carrier to decode; the
  dispatch chain into them and the `.dpk` payload are traced on
  [`sound-driver.md`](../formats/sound-driver.md). `FUN_8001FA88`'s buffer
  `_DAT_8007B8D0` holds `bse.dat`, not a `.dpk`: the `u16` at `+2` is a byte
  offset the tail rounds toward zero to an even value,
  `gp[0x678] = base + 2 * (n / 2)` (`0x8001FB9C..0x8001FBC0`; the `sll 16` /
  `sra 16` pair makes `n` signed, and the `srl 31` / `addu` / `sra 1` /
  `sll 1` run is the truncating `n/2*2` idiom, which is *not* `n & ~1` for a
  negative `n`). `see ghidra/scripts/funcs/8001fa88.txt`,
  [`bse-dat.md`](../formats/bse-dat.md).

## See also

[VAB sound bank](../formats/vab.md) ·
[SEQ sequence](../formats/seq.md) ·
[XA audio](../formats/xa.md) ·
[SFX descriptor table](../formats/sfx-table.md) ·
[`bse.dat`](../formats/bse-dat.md) ·
[Sound-driver outputs](../formats/sound-driver.md) ·
[Music tracks](../reference/music-tracks.md) ·
[Audio function tables](../reference/functions/audio.md) ·
[Cutscene / STR](cutscene.md) ·
[Expansion-pack audio](../formats/expansion-pack-audio.md) (the PCM bus beside the SPU, pack tracks, zones, positional loops) ·
[Host drift](../tooling/host-drift.md)
