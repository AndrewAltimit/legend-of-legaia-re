# Voice: arts shouts and clip cues

Part of [audio](../audio.md): how CD voice audio is decoded and at what level it plays, how a
Tactical Art picks its shout, and the cue track in a battle animation that triggers most fight
sounds.

<a id="xa-adpcm"></a>

## Decoding

`crates/xa` decodes CD-XA 4-bit ADPCM bit-exactly: on a real cutscene track its per-channel PCM
matches an external lossless reference decode sample for sample. The demuxer (`psx_xa::demux`)
splits raw 2352-byte sectors by `(file_no, ch_no)`, and the group decoder reconstructs each
channel. The sector layout and the sound-group decode are in
[`formats/xa.md`](../../formats/xa.md); the interleaved A/V path is [Cutscene /
STR](../cutscene.md).

<a id="the-cd-decoders-rate-converter"></a>

### Rate conversion

The CD decoder converts XA audio to 44.1 kHz before it reaches the SPU's CD input, so the SPU's
per-voice Gaussian interpolator is not involved. The converter is a fixed 7-for-6 polyphase
filter. Each 37.8 kHz sample enters a 32-entry history, and every sixth one releases seven
outputs, each the dot product of the last 29 history entries with one of seven coefficient rows
(the "zig-zag" kernel, tabulated in the nocash PSX specifications). An 18.9 kHz stream goes
through the same filter with every sample entered twice.

The rows sum to about `0x7400` against a `0x8000` scale, so the converter passes DC at about
`0.906` (-0.86 dB). Its low-pass leaves far less image above the source Nyquist than a two-point
interpolator: a 15 kHz tone's 21.3 kHz image is at `0.059` of the tone through the converter
against `0.439` through linear interpolation.

The port runs this converter for every XA stream at 37.8 or 18.9 kHz
(`legaia_engine_audio::xa_resample`, inside `XaPlayback`); any other rate
keeps the linear path.

<a id="the-converters-phase"></a>

### Converter phase

The published rows do not fix the phase of the six-step counter. Hardware leaves it undefined at
power-on, and every sector carries a multiple of six pushes, so once set it holds from clip to
clip. Mednafen's recordings hold it one push ahead of a clip's own sixes: each burst follows the
clip's 5th, 11th, 17th... sample. The port's converter starts on that phase
(`xa_resample::FIRST_BURST_PUSHES`), and the cast recorder sets its converter to the phase the
clip's head gives at the sample it starts from.

The phase was fitted against the decoded clip at every phase and integer lag (the published rows,
`>> 15`). Six cast recordings from four sessions (`vera`, `iota`, `puera`, `zeto_call_wave`,
`cort_guilty_cross`, `cort_mystic_circle`) read `0.99990` to `0.999999` on it at the port's level,
and `0.9896` to `0.9995` on the phase that bursts on the sixth sample. No console has been
measured. Grade `capture`.

<a id="the-cd-input-volume"></a>

### Playback level

A one-shot voice plays slightly below full scale, about `0.921` (-0.71 dB), and a movie's audio at
full scale. The SPU scales the CD input by its CD volume registers (`0x1F801DB0` / `0x1F801DB2`,
Q15). Legaia writes them only through libsnd `SsSetSerialVol` (`FUN_800643C4`, register
`= v * 0x102` for a `0..=127` level), from three places:

| Writer | Level | Register | When |
|---|---|---|---|
| `FUN_8003EE7C(0)` | `0` | `0x0000` | every one-shot cue's start (`FUN_8003D53C`, before the seek) and end (`FUN_8003D764` state `8`) |
| `FUN_8003EE7C(0x75)` at `0x8003D92C` | `117` | `0x75EA` | `FUN_8003D764` state `6`, once the drive reports a read (status bit `0x20`) |
| `FUN_8002614C` / `FUN_8002657C`, the STR overlay | `0x3FFF` clamped to `127` | `0x7FFE` | a BGM volume change; a movie's start |

Every one-shot voice (arts shouts, grunts, cast voices, field voice lines, minigame announcers)
starts at `0x75EA`. It does not keep that level through a change of the audio level. The frame
driver `FUN_8001698C` passes every change of the level cell `_DAT_8007B910` to `FUN_8002614C`
(`0x80016A1C..0x80016A34`), which opens on `SsSetSerialVol(0, 0x3FFF, 0x3FFF)`
(`0x80026168..0x80026174`) before setting the sequence volumes again. A summon duck still ramping
when the voice starts therefore raises the rest of the clip to `0x7FFE` ([measured on
Orb](case-notes.md#voice-level-under-a-duck)). The port raises the sounding clip on every level
step (`StreamResampler::raise_cd_volume_to_full`, from `AudioDirector::tick_duck`).

Every library state holds `0x0000` (between cues), `0x75EA` (battle states with a voice up) or
`0x7FFE`. `FUN_8003EE7C(v)` is `SsSetSerialVol(0, v, v)` followed by
`SsSetSerialAttr(0, SS_MIX, 1)`; see `ghidra/scripts/funcs/8003ee7c.txt`, `8003d764.txt`,
`800643c4.txt`.

The port mixes cues at `legaia_engine_session::audio_director::XA_CUE_GAIN` and movies at unity,
and `psx_mednafen::PsxSpu::cd_volume` reads the register pair out of a mednafen state
(`mednafen-state spu` prints it). With the converter, a real shout reaches the mix at `0.85` of
its decoded RMS (`engine-session/tests/xa_cue_level_disc.rs`).

<a id="battle-arts-voice-shout-path-engine"></a>

## Arts shouts

When a character performs a Tactical Art, a voice clip is chosen at random from the art's own
pool, without repeating the shout before it in the same action. The clip is CD-XA audio and not a VAB one-shot. In retail the
staged-animation materialiser (`FUN_8004AD80`) calls the cue selector
`FUN_8004C140(char_id, action_constant, flag)`, which picks a channel from the art's
candidate-channel pool and calls the CD-XA clip player `FUN_8003D53C(clip_slot, channel, dur)`.
Clip files are per character, 16-channel short-mono banks: Vahn=`XA2.XA`, Noa=`XA4.XA`,
Gala=`XA6.XA`. `legaia_art::arts_voice` (`ArtsVoiceTable`) parses the SCUS cue tables.

The mapping is verified by two captures: PCSX-Redux call-site traces (Vahn's Somersault -> XA2
channels 0/6), and recomp-runtime battle rounds instrumented by `scripts/recomp/xa_cue_capture.py`
(frame-tagged reads of the `FUN_8003D53C` cue globals), whose per-art witnessed picks are
committed as `arts_voice::CAPTURED_ART_CHANNELS`. The captures also show which first-half table
variant a live battle uses
([battle-action-helpers.md](../battle-action-helpers.md#battle-voice-cues---the-xa30-grunt-vs-the-xa2xa4xa6-arts-shout)).

<a id="the-last-pick"></a>

### No-repeat rule

The selector draws again while the draw equals the byte `gp+0xA4A` (`0x8007BD62`), which holds the
channel it picked last, for any character. The byte lasts one action: the action seed stores `0x10`
into it (`li v0,0x10` / `sb v0,-0x429e(v1)` at `0x801E2CE4..0x801E2CE8` of `FUN_801E295C`), and no
pool holds a channel `16`. An action's first shout therefore draws from the art's whole pool, the
shout the action before ended on included, and only the later shouts of a string avoid the one
ahead of them. Of the `71` states of the arts film set, all saved behind the seed, `69` read `0x10` and the other two, saved
late in a string, a channel.

A re-roll takes one more word of the shared `rand()` stream, so a pick carried over from the action
before would also move every draw behind it. Port: `World::seed_entry`,
`arts_voice_cue::LAST_PICK_NONE`. Grade `disassembly` + `capture`.

### Port of the shouts

The engine runs the path in four steps:

- **Cue emission** (`engine-core`): the anim commit's two voice sites run on the frame a party
  clip installs (`World::commit_staged_battle_anim_at_boundary`, kernels
  `legaia_engine_battle::arts_voice_cue`). The shout site calls the selector when the byte before
  the queue cursor is the known-art starter `0x19` (with the constant behind it as the key), or
  under the solo latch `ctx[+0x243]`; a newly learned art (staged behind `0x1A`) makes no call.
  The SpecialStarter (`0x1A`) commit dispatches its fanfare or generic line through
  `FUN_8004FCC8`. Each selector call is recorded as a `BattleShoutCue { cslot, action, resolved }`
  (`World::drain_battle_shout_cues`). Full rules:
  [battle-action-helpers.md](../battle-action-helpers.md#battle-voice-cues---the-xa30-grunt-vs-the-xa2xa4xa6-arts-shout).
- **Selection** (`engine-core`): with the selector's SCUS bytes loaded at boot
  (`ArtsVoiceSelectorTables`, installed by `World::install_retail_progression_tables`) the world
  runs `FUN_8004C140` itself (`select_arts_voice`, on the world `rand()` stream, last pick
  `gp+0xA4A` in `AudioState::arts_voice_last_channel`). It queues the clip as an ordinary
  `(clip, channel, dur)` request on `AudioState::battle_xa_cues` and holds the modelled drive busy
  for its read span, as the starter does; the cue is `resolved`. A disc-free world has no tables,
  so the cue goes out unresolved and the director picks from its own bank
  (`AudioDirector::play_art_shout`).
- **Bank staging** (`engine-session` boot): `read_arts_shout_bank` demuxes
  `XA2/XA4/XA6` per channel from the raw sectors (`psx_xa::demux`; a
  2048-byte ISO view strips the subheader's channel number), decodes each
  channel to mono PCM and pairs it with the `ArtsVoiceTable` pools in a
  `legaia_engine_audio::ArtsShoutBank`. Disc-image boots only;
  extracted-directory boots leave arts silent. The browser play page stages
  the same files through the same calls.
- **Playback** (`engine-session` / `engine-audio`):
  `AudioDirector::play_xa_clip` serves a request for slot `1` / `3` / `5` out
  of the shout bank, cut at the starter's read span, and stages it through
  `AudioSink::play_xa_shout`, which mixes decoded XA into the SPU output the
  way the PSX CD-input path does (never through the 24 voices).

The selector has one forced channel: with the first formation id `gp+0x9F4` at `0x4F` the played
channel is `0xC` (`0x8004C3FC..0x8004C414`). Both pickers implement it. The world reads its own
formation slot 0 (`arts_voice_cue::FORCED_SHOUT_FORMATION_ID`); the director's bank is passed the
same id each battle frame (`AudioDirector::set_shout_first_enemy_id`).

Two timing rules follow retail's CD sequencing:

- The drive's start ([`xa_start_delay`](pcm-residuals.md#a-clips-start)) keeps the clip silent for
  a time after its request.
- A request while a clip is sounding **replaces** it. There is one drive: the starter
  `FUN_8003D53C` mutes the CD input and re-arms the seek / filter / read sequencer for the new
  clip without testing the old one, so the old stream ends on the request. Callers that must not
  interrupt test first (the dispatcher's `FUN_8003DE7C(1)` read-span gate, the field op's busy
  word); the shout site does not.

`OfflineMixer` exposes the same mixing core without a device. Tests:

- `engine-session/tests/arts_voice_spar_disc.rs` plays the Rim Elm spar through the real boot
  (tables and banks) and asserts the battle's CD-XA request sequence: item voice, Spirit line, the
  Somersault's first-use starter line (`XA1` channel 1), its shout (`XA2` channel `0xC` under
  Tetsu's formation). By comparing a voiced run with a bank-less one it also asserts that each
  clip is silent through the CD delay and then reaches the mix.
- `engine-session/tests/arts_shout_battle.rs` covers the unresolved (bank-picked) path.
- `engine-core/tests/battle_shout_cue.rs` is the disc-free cue-emission check (known art, three
  arts in one entry, first use, a staged selector, the silent synthetic baseline).

<a id="the-second-shout-trigger---the-animation-cue-track-fun_800508dc"></a>

## Animation cue track (`FUN_800508DC`)

Most of the sounds in a fight come from the animations. Each battle action entry carries a **cue
track** at `entry + 0x54`: eight `(u16 frame, u16 cue)` pairs, terminated by `cue == 0`.
`FUN_800508DC` walks it once per animation frame, resuming from a cursor in the battle actor at
`+0x1F6`. Each call fires every cue whose trigger frame the clip has reached and stops at the
first it has not, and everything it fires goes out through the cue router `FUN_8004FE5C`.

Typical tracks are a party swing's `(0, 0xA7)` / `(0, 0x51)`, `(3, 0x1A)`, `(7, 0x08)`, a walk
cycle's `(5, 0x12)` / `(0xB, 0x12)`, a knockdown's `(0, 0x56)`, `(5, 0x17)`, `(7, 0x17)` and a
monster's knockdown's `(1, 0xF8)`. Neither the action SM nor the melee kernel emits any of these.
Without the walk a fight is silent except for the [melee routine's two sites](normal-attack.md).

Port: `legaia_engine_battle::anim_cue` (`walk_anim_cues`), called per animation frame by
`World::step_actor_anim_cues` beside the effect-script stepper. Retail's `FUN_80047430` makes the
two calls with the same `(slot, entry, frame)` arguments (`0x800478B8` / `0x800478E4`).

### Looping clips

A looping clip's cue track runs again every cycle. At the clip's natural end the tick commits the
still-queued `+0x1DA` again through `FUN_8004AD80`, and every commit stores `0` to `+0x1F6`
(`sb zero,0x1f6` in the delay slot at `0x8004AFD0`; a re-hit inside the juggle window then stores
`1`, so its first cue is skipped). The player itself does not wrap. A retail capture of Noa's
walk-in fires `0x11` three times in 33 vsyncs, on the cycle's fifth vsync.

### Cues on the last frame

A pair whose frame equals the clip's frame count sounds as the clip ends. `FUN_80047430` stores
the rate-advanced node cursor (`sh v0,0x68(s5)` at `0x80047764`), runs only the loop window over
it, and passes `(+0x68 >> 4) & 0xFF` to the three walks (`0x80047890..0x800478E8`) before its
natural-end test at `0x80047A48`. On the tick a clip ends, the cue walk therefore reads the frame
count, one past the last keyframe the pose holds, and fires the pair before the commit installs
the next entry.

Four monster entries carry one. The ropeway monster `0x53`'s get-up has a single `(28, 0x17)` pair
over 28 keyframes, the thud retail plays as the monster stands on
`battle_ropeway_party_noa_sonic_javelin_open`.

Port: `MonsterAnimPlayer::walked_frame` is the advanced cursor before the wrap or clamp, and the
crossing tick walks the cue track on it. For a loop, the ending cycle's walk runs ahead of the
commit that zeroes `+0x1F6`. The hit walk and the effect-script walk take the same frame ([the
effect script](../battle-action.md#the-per-action-effect-script-fun_801dea50)).

### Cue routing

The cue id decides which bank the sound plays from:

| Cue id | Ring id | Row |
|---|---|---|
| below `0x48` on a party seat, below `0x1B` on any seat | `id - 1` | static [`sfx-table.md`](../../formats/sfx-table.md) |
| `0x1B..0x47` for a monster | `id + 0x281` | battle runtime bank [`bse.dat`](../../formats/bse-dat.md), row `id + 0x81` |
| `0x48..0x63` | unchanged | static table |
| `0x64` and up | `id + 0x19C` | `bse.dat`, row `id - 0x64` |

For the two `bse.dat` groups the funnel (`FUN_8004FE5C`, the monster arm at
`0x80050040..0x800500B8`; port `sfx_cue::route_sfx_cue`) first writes the row's `+4` category,
which is a **VAB slot** and not an element. It is the firing actor's render-node `+0x80` byte:
battle init sets it to `7` on every node (`FUN_800513F0`, `0x80051548`), and the battle scene
loader sets monsters to `7` / `8` by monster id (`FUN_800520F0`, `0x8005225C` / `0x8005234C`), the
two `monster.snd` banks. A party cue `0xA7` or above takes the literal `2`, the class-2 battle
bank. So a swing's `0xA7` plays from PROT 0869 and a monster's `0xF8` from its own `monster.snd`
bank.

Both hosts receive the routed ids on the field SFX ring (`World::take_sfx_ring_ops`) and resolve
ring ids `>= 0x200` against `World::runtime_sfx_bundle`: `bse.dat` in battle (installed fresh per
battle by `SceneHost`, PROT 888), the scene's prescript record 0 elsewhere.

The `monster.snd` slots `7` / `8` are loaded per battle on both hosts.
`World::battle_monster_sound_banks` reads the bank choice off `FUN_800520F0` (slot 7 = bank
`min id - 1`, slot 8 = bank `max id - 1` when the formation mixes ids, each through
`FUN_8003E104`'s sector table). Retail gives the two slots their own SPU bases (`0x65010` /
`0x6C810`). The port's SPU map has no room there, so the director places the banks behind the BGM
like the reward bank (`BgmTail`'s monster borrower, [the BGM
tail](sfx.md#the-banks-that-borrow-the-bgm-regions-tail)) and drops them when the battle ends.

### Voice cues in a cue track

On a **party** seat (battle slot `< 3`) the cue ids `0xC8..=0xFF`, except `0xFA`, are voice clips.
The id is raised by `0x38`, which lifts `0xC8` to `0x100` and puts the whole band in the
`>= 0x100` range that `FUN_8004FE5C` routes to `FUN_8003D53C` and not to the SPU ring. The band is
divided per character in blocks of sixteen, and each block covers two clip slots:

| Character | Cue ids | Clip slots |
|---|---|---|
| Vahn | `0xC8..=0xD7` | `0` / `26` (`XA1` / `XA27`) |
| Noa | `0xD8..=0xE7` | `2` / `27` (`XA3` / `XA28`) |
| Gala | `0xE8..=0xF7` | `4` / `28` (`XA5` / `XA29`) |

The **Spirit** command's sound is an example. The commit stages art-bank record 0 (`0x10`,
installed at dynamic slot `0x11`), whose track opens `(0, 0xC8)`, `XA1.XA` channel 0, and whose
effect script spawns the aura (`0x07`, `0x08` and the direct `0x14`) on its first frame. Both
hosts load those six banks with `XA30` as the battle clip set (`BATTLE_XA_CLIP_SLOTS` in
`engine-session::boot` and `web-play::play_xa`).

### Shouts in a cue track

Each block ends on that character's shout, on the clip slots the `FUN_8004C140` path uses:

| cue id | re-based | clip slot | character | XA file |
|---|---|---|---|---|
| `0xD7` | `0x10F` | `26` | Vahn | `XA2.XA` |
| `0xE7` | `0x11F` | `27` | Noa | `XA4.XA` |
| `0xF7` | `0x12F` | `28` | Gala | `XA6.XA` |

Only those three ids have two takes and choose between them at random: one BIOS `rand()` draw and
`id + 0x38 - (r % 2)`, so the shout alternates between channels `7` and `6` of the character's
bank. They also increment a per-character tally at the live `0x414`-stride record's `+0x98`,
before any gate, and the bit `+0xF8 & 0x2000` of the record suppresses the shout.

The random choice is made only while the CD is **free**. While a load is in flight
(`_DAT_8007BC20 != 0`) no XA stream can start, so the shout becomes a fixed SPU ring cue through
`FUN_8004FCC8`: Vahn `0x56`, Noa `0x62`, Gala `0x5C`.

Cue ids below the band (and `0xFA`, and every id on a monster seat) route
unchanged except for a `+1` nudge when the entry's staged anim id is exactly
`0x12`; on a party seat whose record carries the `0x2000` bit that nudge
becomes a **suppression** for ids `>= 0x4D`. Source:
`ghidra/scripts/funcs/800508dc.txt` (disassembly).
