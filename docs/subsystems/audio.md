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
| Output | SPU DAC | `AudioOut` (cpal) and [`WebAudioOut`](audio/port-spu-output.md#the-browsers-output-path), one `StreamResampler` core |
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
  bank ([which track a scene plays](audio/bgm-dispatch.md#which-track-a-scene-plays)).

The per-scene `.dpk` / `sound_data2` pack decodes as a
[VAB + SEQ bundle](../formats/sound-driver.md#the-dpk--sound_data2-payload-is-a-vab--seq-bundle);
the `.MAP` / `.PCH` / `.spk` / `.pac` PsyQ intermediates are not present as
separate retail chunks.

## Loading banks and scores

<a id="path-string-cluster"></a><a id="scus-consumers"></a><a id="vab-sound-banks"></a><a id="per-actor-sound-effects"></a><a id="vab-slots---one-installer-twelve-records"></a><a id="monster-sound-bank---hmpackmonstersnd"></a><a id="file-api-leaf-cluster"></a>

- [Audio: loading banks and scores](audio/loading.md) - the retail loaders, the VAB slots and what fills them, positional emitters, `monster.snd`, the victory voices and the file-API functions.

## BGM dispatch

Field-VM op `0x35` writes a BGM id to `_DAT_8007BAC8`; the asset poller `FUN_800243F0` resolves it to a global-pool track and swaps the bank and score in on a handshake.

- [BGM: track ids and the resolver](audio/bgm-dispatch.md) - how an id becomes a disc entry, the ids that load something else or nothing, and which track a scene plays.
- [BGM: track swaps, doors and scene changes](audio/bgm-swap.md) - the stages of a swap and their timing, the side-band bank loader, and the music across a door.
- [BGM: stop, pause, replay and timed release](audio/bgm-control.md) - the control words, music under a movie, the timed release and sub-op 8.
- [BGM: scene entry and battle music](audio/bgm-scene-entry.md) - the steps of a cold scene entry, the track a fight plays, and the music at the start and end of a fight.
- [BGM: the `music_01` bank](audio/bgm-music-01.md) - the bank's layout, the ending theme's two-entry load and its place in SPU RAM.
- [Case notes](audio/case-notes.md) - measurements of individual scenes, fights and recordings behind the rules on these pages.

## SsAPI sequencer (`0x80061-0x80067` cluster)

libsnd's `SsSeqCalc` tier, statically linked: it steps every open score once per vsync and keys voices through the middle-tier allocator.

- [SsAPI sequencer: API, tempo and events](audio/sequencer.md) - libsnd's globals, the public SEQ API, the calc that runs once a vsync, tempo and the event decoder.
- [SsAPI sequencer: pitch and voices](audio/sequencer-voices.md) - key-on pitch, how voices are chosen and released, the SPU command functions and the per-channel handlers.

## libspu / SPU control (`0x80068-0x8006D` cluster)

libspu's driver layer under the sequencer: registers, DMA transfers, reverb, plus the libpad cluster that sits beside it.

- [libspu: SPU control, transfers and reverb](audio/libspu.md) - the SPU globals and functions, the transfer engine, the reverb retail uses, the CD input and the Gaussian resampler.
- [Controller library and battle rumble](audio/libpad-rumble.md) - the `0x801CE628` cluster, which is libpad, and the controller vibration battles drive through it.

## Sound effects

<a id="sfx-bank--scheduler"></a>

A four-slot cue ring fed by the static SFX table and the runtime bank; the drainer `FUN_80016B6C` keys each cue through `FUN_80065034`.

- [SFX: cues, banks and scheduling](audio/sfx.md) - how a cue becomes a voice, field cues, sustained cues, the banks resident in each mode and announcer lines.
- [SFX: battle menu sounds](audio/sfx-battle-blips.md) - the sound of every button press in the battle command menus.

## Voice clips and shouts

<a id="xa-adpcm"></a><a id="battle-arts-voice-shout-path-engine"></a><a id="what-a-normal-attack-sounds-like"></a>

Voice clips are CD-XA one-shots through `FUN_8003D53C`, mixed beside the SPU output.

- [Voice: arts shouts and clip cues](audio/voice-shouts.md) - the CD decoder's rate and volume, how an art picks its shout, and the cue track in a battle animation.
- [Voice: CD clips and where they are played](audio/voice-clips.md) - the functions that play and seek to clips, the clip table, and every call site with the clip it plays.
- [Sounds of a normal attack](audio/normal-attack.md) - the blocked-strike grunt, cue `0x10C` and the word that selects between them.

## The port's audio model

<a id="engine-audio-model---sequencer-port"></a><a id="engine-audio-model---from-scratch-spu-port"></a>

`crates/engine-audio` reimplements the sequencer and the SPU from scratch; both hosts mix through one `StreamResampler` core.

- [Engine audio: the sequencer](audio/port-sequencer.md) - the port's `Sequencer`: tempo, bends, loops, volume and the engine's own mix settings.
- [Engine audio: the SPU and the output path](audio/port-spu-output.md) - the port's SPU model, output resampling and the browser's output path.

## Measuring against retail

<a id="audio-trace-parity-oracle"></a><a id="the-audio-state-sweep"></a><a id="the-keying-differential"></a><a id="the-cue-differential"></a><a id="real-retail-pcm"></a>

Four instruments, coarsest to finest: per-vsync SPU traces, what libsnd holds in every retail library state, the key-on and cue differentials, and mednafen's own PCM output scored channel by channel against the engine's render (`legaia-engine pcm-retail`, `scripts/ci/audio-pcm.py`).

- [Audio trace oracle](audio/trace-oracle.md) - capture shapes, which captured values can be compared, and the key-on census.
- [Audio state sweep](audio/state-sweep.md) - whether the engine plays the same track, volume and cues as every retail library state.
- [Sequencer and cue differentials](audio/differentials.md) - retail's own sequencer and cue routines run beside the port's.
- [Real retail PCM: recordings and channels](audio/pcm.md) - how a library state is recorded and scored, and the result for every track.
- [Real retail PCM: the cast channel](audio/pcm-cast.md) - how a cast's recording is aligned, the results per cast, and the casts whose frame rate differs between emulators.
- [Real retail PCM: cast-core and mix channels](audio/pcm-cast-core.md) - a cast scored without the music, what is taken from the state, the sequencer's point in the vblank, and the whole mix.
- [Real retail PCM: the CD drive and cue timing](audio/pcm-drive.md) - CD seeks before a voice, ring-cue timing, frame lengths, Rage's string and the steal.
- [Real retail PCM: gates, seek windows and Rage's frame cost](audio/pcm-drive-late.md) - where a recording starts, the seek window, the conditions on a head cue, single casts and Rage's frame cost.
- [Real retail PCM: sources of timing error](audio/pcm-residuals.md) - how a low score is traced to its cause, and the timing rules found that way.

### Coverage by sound

Which comparison hears each sound of the game. "Held" sets have a committed baseline and fail the gate
when they get worse. "Report" sets are scored on demand.

| Sound | Compared by | State |
|---|---|---|
| Strike, cast, art and item cues | [film cues](../tooling/cast-sequence-oracle/sound.md) | held |
| Arts, Super and Miracle shouts | `arts-voice.txt`, by clip and channel | report |
| Item and Spirit lines, Seru calls | `item-voice.txt`, `seru-voice.txt` | report |
| Killing shout, wipe line | `battle-end-voice.txt` | report |
| Enemy spell voices | `voice.txt`, where the enemy's film has one | held |
| Lines called by enemy attacks and strikes | [`enemy-voice.txt`](../tooling/cast-sequence-oracle/sound.md#voices-of-enemy-attacks) | report |
| Blocks, flinches and knockdowns under a party string | `reaction.txt`, by ring cue | report |
| Victory theme, results, level-up | [battle-end films](../tooling/cast-sequence-oracle/other-films.md) and the PCM `mix` channel | held |
| Walking, chests, inn, shops' doors, emitters | [field sound films](../tooling/walk-film.md#the-field-sound-ratchet) | held |
| Shop, item use, menus, prize counter | `menu-sound.txt` | report |
| Music across doors and kingdom maps | [`door-sound.txt`](../tooling/walk-film.md#the-field-sound-ratchet) | gated once its baseline is committed |
| A fight entered from the overworld and left | [`map03_flee`](../tooling/walk-film.md#a-fight-in-a-film) | with `door-sound.txt` |
| A random fight fought and won | [`walk-film.py --fight`](../tooling/walk-film.md#a-fight-in-a-film) on any overworld state | report |
| Baka Fighter, slots, dance, fishing, dome lobby | [minigame sound set](../tooling/minigame-film.md#the-sound-set) | gated once its baseline is committed |
| Leaving a minigame | the same set's `track` channel | gated once its baseline is committed |
| The browser page | `host-pair.mjs --audio`, the page's mix against the desktop's | report |

Three sounds have no recording to compare with: the save point's menu, the casino's coin counter and
a purchase from the pond's prize list. Their cues are ported from the disassembly and checked by unit tests.

## Open items

- **Credits bank SPU layout** is pinned by
  `engine-audio/tests/credits_bank_spu_layout_disc.rs`, not by a listening
  check ([SPU RAM layout of the credits bank](audio/bgm-music-01.md#where-the-credits-bank-lands-in-spu-ram)).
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
  is a CD-XA clip (`FUN_8003D53C`). The cast oracle pairs the ring cues of every film and
  the clips of films recorded with `--sfx-callers`.
- **Remaining core differences.** The [real retail PCM](audio/pcm.md) core
  channel misses `±1` in its first seconds only ([to the sample](audio/pcm-residuals.md#the-spu-core-is-mednafens-to-the-sample));
  the envelope divider is not seated. The track channel's rest is a fraction of a
  sample per flush ([the cost of the flush](audio/pcm-residuals.md#the-flushs-own-cost)) and retail's own cues.
- **Two emitter inputs are constants.** The per-row scale pair is set once:
  the boot-time mode initialiser `FUN_8001DCF8` stores `0x80`, `0x80`, `0` at
  `0x80091658..0x80091660` (`0x8001DD60..0x8001DD74`), the pair's only writer
  in any image, so the `0x80` every state holds is its only value. The arm
  indexes it by the part's `+0x22` halfword (`lh v0,0x22(s1)`, `sll 4` at
  `0x800223F0..0x800223FC`); rows past `0` read zeros in every library state,
  so an emitter whose `+0x22` were non-zero would be silent in retail, where
  the port always takes row 0 ([positional sound emitters](audio/loading.md#positional-sound-emitters)).
  The arm's other input, the options Sound word, reaches it: in Monaural it
  averages the two sides (`0x800224D4..0x800224E8`) and the direct voice
  write keeps that average, so a mono emitter sounds at the mean of its
  levels, not the larger one `Spu::mono` gives a keyed voice.
- **The Field↔Battle swap** has no per-vsync SPU trace
  ([the battle music](audio/trace-oracle.md#the-fieldbattle-swap-is-not-on-this-axis)); the track it picks is
  checked by the sweep's `battle_track` channel, and its timing by a [walk film that runs through a
  fight](../tooling/walk-film.md#a-fight-in-a-film).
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
