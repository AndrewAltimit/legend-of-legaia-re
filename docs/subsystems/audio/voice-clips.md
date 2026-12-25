# Voice: CD clips and where they are played

Part of [audio](../audio.md): the functions that play or seek to a CD voice clip, the table they
index, and every call site on the disc with the clip it plays.

Voice lines are CD-XA clips streamed from the disc. Three SCUS functions handle them, all indexing
the clip descriptor table at `0x801C6ED8` (stride 8; `[+4]` = slot-valid flag, `[+0]` = the
descriptor word copied into the CD-read staging window):

- **Play:** `FUN_8003D53C(clip_id, chan, dur)` plays one channel of one file. `clip_id` is the
  descriptor slot, `chan` the CD-XA channel inside that clip's interleave and `dur` the physical
  read span (clamped `<= 0x2A30`). It issues CD command `2` (see
  `ghidra/scripts/funcs/8003d53c.txt`). One request reads from inside its file: for clip `0x13` on
  channel `2`, Plasma Strike's voice, the routine moves the `CdlSetloc` position `0x10` sectors
  past the file's start (`0x8003D670..0x8003D690`), and the stop point is taken from the moved
  start ([the moved start](pcm-drive-late.md#plasma-strikes-voice-starts-inside-its-file)).
- **Seek:** `FUN_8003EAE4(_, clip_id)` moves the drive head to a file that a following clip will
  read. It plays nothing: it installs no callback and issues no read. It issues `CdlSetloc`
  (`a0 = 2`, the slot's MSF) and then `CdlSeekL` (`li a0,0x15` at `0x8003EB68`), sets the
  drive-state word `gp+0x908` to `1` and records the slot in `gp+0x890`, which has no reader on
  the disc. Its first argument is unused (see `ghidra/scripts/funcs/8003eae4.txt`). Most callsites
  pass a compile-time literal `clip_id` ([the streamed-cue
  census](#streamed-cue-census-fun_8003eae4--fun_80019794)).
- **Seek and wait:** `FUN_80019794(clip_id)` wraps `FUN_8003EAE4` in a resumable five-state SM
  (state word `0x8007B9C8`, jump table `0x800103E4`). It arms the CD-busy byte, stops any
  in-flight read (`FUN_8003DE7C`), issues `FUN_8003EAE4(0, clip_id)` and finishes via the
  `CdSync`-shaped wait `FUN_8003F2B8(1)`. It returns 1 while in progress and 0 once the seek has
  settled. The field overlay is its only caller, from both sites in the seek census.

<a id="the-cast-voice-in-the-engine"></a>

## Cast voices in the port

A Seru cast's voice comes from the first cue its own overlay module queues, a `FUN_8004FCC8` call
([`cast-voice.md`](../cast-module/cast-voice.md#the-casts-own-cd-xa-voice)). The engine scans that
cue off the module's bytes when the cast is armed
(`legaia_engine_battle_vm::battle_cast_cue::module_head_cue`), runs the dispatcher's CD-XA arm and
puts the clip request on `battle_xa_cues`.

The dispatcher has two gates (`admit_voice_cue`). The `ctx[+0x276]` side-band stage is `0` on a
resident side-band. `FUN_8003DE7C(1)` is a data stream read in flight, which the port has only for
the side-band read's stand-in; a clip that is sounding does not hold it.

Neither host decodes the seventeen voice files up front. When the clip bank lacks a
`(slot, channel)`, the file is read from its first sector to the starter's stop point and that one
channel decoded (`XaClipBank::decode_channel_span`, `read_span_sectors`), kept under
`LAZY_CLIP_CAP`. The native director reads the disc image (`AudioDirector::set_xa_lazy_source`).
The play page's director defers the request (`XaStageRequest`) until the page serves it through a
`play_xa_stage_requests_json` / `play_xa_install_span` round trip over the disc bytes it holds.
The drive's clock runs from the request on both hosts: the clip that was sounding stops there, and
the new one plays from where it would stand had its sectors been in hand
(`AudioSink::await_xa_shout`, `AudioSink::land_awaited_xa`). A request behind it takes the drive
from it, read or not.
Per-host wiring:
[`host-drift.md`](../../tooling/host-drift/decisions-battle-audio.md#the-cast-voice-leg).

<a id="the-clip-table-writer---fun_801cfa78-prot-0895-initpak"></a>

## Clip table

The clip table is built at boot from the disc's directory, so slot `i` is the file `XA<i+1>.XA` by
name and no absolute XA position is stored on the disc. `FUN_801CFA78` in the **boot init
overlay**, PROT entry 0895 (`init.pak`, CDNAME-labelled `bat_back_dat`), fills it.

The overlay links at the slot-A base `0x801CE818`. No capture is needed to recover that base. The
blob's own format strings (`\XA\XA%d.XA;1` at file `+0x124`, `xa %s` `+0x134`, `not xa file %d`
`+0x13C`, `\LEGAIA\MOV\MV2.STR;1` `+0x14C`) are addressed by the code as
`0x801CE93C`/`0x801CE94C`/`0x801CE954`/`0x801CE964`, all four consistent with `base = 0x801CE818`,
and every internal `j`/`jal` resolves in-file under that base.

`FUN_801CFA78` (file `+0x1260`) fills all 34 slots at boot:

1. Zero-clears every slot's `+4` length word (loop from slot 33 down) and the
   counters `_DAT_8007BC20` / `_DAT_8007BBF8`.
2. For `i = 0..=0x21`: `sprintf(buf, "\XA\XA%d.XA;1", i+1)` (`FUN_800567B8`), debug-log `xa %s`
   (`FUN_800567A8`), then the ISO9660 directory lookup `FUN_8005DBB4(&file_info, buf)`, the
   CdSearchFile-shape resolver that fills `{msf[3], size}` from the disc directory. Its
   per-directory `CdlFILE` cache at `0x801CAE08` is why a title capture shows the `XA` directory
   resident.
3. On success, stores the three BCD-MSF bytes at slot `+0..+2` (byte `+3` stays
   zero) and the byte size at `+4`, then increments `_DAT_8007BBF8`. On a miss
   it logs `not xa file %d` and retries (retry budget 4; the retail flag
   `_DAT_8007B8C2` gates an immediate-retry variant).
4. After the loop, one extra lookup of `\LEGAIA\MOV\MV2.STR;1`, a dev-disc path that misses on the
   retail layout; it only re-targets the directory cache.

The caller is the init overlay's boot tick at `0x801CF500` (phase word == 3, one-shot guarded by
`_DAT_8007B868`), followed by `FUN_8003F120`. In a title capture the table matches the disc's
`XA/XA1.XA..XA34.XA` byte-exact. The order follows the constructed names and not the raw
directory, which is alphabetical (`XA1, XA10, XA11, ...`). No `XA` filename exists in SCUS. A disc
relayout is safe for the same reason (see [`formats/disc.md`](../../formats/disc.md)).

<a id="one-shot-cue-census-fun_8003d53c"></a>

## Call sites that play a clip

The tables come from a byte-level `jal` sweep over `SCUS_942.54` and the full static-overlay
corpus (a decoded `jal` target is a property of the bytes, see
[`call-target-integrity.md`](../../tooling/call-target-integrity.md)).

Consecutive entries' extraction footprints over-read into each other, so a site counts only for
the entry whose **true extent** (`next_start_lba - start_lba`) contains it
([`dump-corpus-integrity.md`](../../tooling/dump-corpus-integrity.md)). The field-overlay file
carries PROT 0898's bytes from `+0x25000`, and the slot-machine file carries PROT 0976's from
`+0x6000`. Every "field" hit above `+0x25000` and every "slot machine" `FUN_8003D53C` hit is
therefore an alias. So is `0x8020a264` for the per-character-voice site (PROT 0897 file `+0x4A264`
mapped at `0x801C0000`); its true address is battle-overlay VA `0x801F3A7C`.

### Fixed clips

These sites pass literal `(clip_id, chan, dur)` values (`clip_id` = `0x801C6ED8` slot; slot `i` =
`XA<i+1>.XA`):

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

### Computed clips

These sites compute their operands, so the row gives the rule for the clip and channel:

| caller | clip_id | chan | note |
|---|---|---|---|
| `FUN_8004C140` arts shout | char `*2-1` = `1`/`3`/`5` | per-art pool pick | XA2/XA4/XA6; sites `0x8004C45C`/`0x8004C5B4`; parsed by `arts_voice` |
| `FUN_8004FCC8` / `FUN_8004FE5C` jingle | `(id-0x100)>>3` (odd slots 1/3/5 remap to `0x1A`/`0x1B`/`0x1C`) | `(id-0x100)&7` | dur `(u16[0x800788B8+n*2]*0x3C+99)/100`; sites `0x8004FD74`/`0x8004FF18` |
| `FUN_8004AD80` Hyper fanfare | char `*2` = `0`/`2`/`4` (XA1/XA3/XA5) | per-art pair, `rand()%2` flip | anim-`0x1A` block via the jingle queue; pinned in [battle-action.md](../battle-action.md); mirror `legaia_art::hyper_fanfare` |
| `FUN_8004AD80` Super/Miracle fanfare | char `*2` (same banks) | `1` (generic, ids `0x101`/`0x111`/`0x121`) | Super-mark / scratch-word branch of the same block |
| anim cue track (`FUN_800508DC`) | `(cue+0x38-0x100)>>3` | `(cue+0x38)&7` | party cue ids `0xC8..=0xFF`; Miracle finisher witnessed at `0x12D` = XA29 ch 5 |
| field-VM XA opcode, `dur != 0` | `op>>3` | `op&7` | site `0x801E0420`; operands are per-scene MAN script literals |
| per-character voice | `char_byte + 0x19` = `0x1A`..`0x1C` (XA27..29) | `0` | dur `0x5A`; battle 0898 `0x801F3A7C` |
| debug sound-test | menu variable | menu variable | site `0x801CEF48` (overlay 0971) |

The field-VM opcode operands are in the per-scene MAN scripts, outside the committed dump corpus,
so those cues are named by their decode rule. The Hyper-fanfare channel pair and the Super/Miracle
generic ids are compile-time immediates of `FUN_8004AD80` (Confirmed - disassembly + recomp cue
captures; per-art table in
[battle-action-helpers.md](../battle-action-helpers.md#battle-voice-cues---the-xa30-grunt-vs-the-xa2xa4xa6-arts-shout)).

<a id="streamed-cue-census-fun_8003eae4--fun_80019794"></a>

## Call sites that seek

None of these sites plays audio. Command `0x15` is `CdlSeekL`, so each one moves the drive to the
file named, and the voice is a later `FUN_8003D53C` call on the same slot. The sweep and the alias
rule are the same as above; the world-map-render (0901) and gameover (0902) raw hits are over-read
aliases, and neither overlay seeks of its own.

The scripted-scene program shows the pair in two consecutive states: `FUN_80019794(0x10)` in state
`0x16`, then `FUN_8003D53C(0x10, 7, 0x135)` in state `0x17`. The battle selector and the summon
modules both store `0` into the drive-state word `_DAT_8007BC20` straight after the call, so a
seek never reads as a clip in flight.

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

### Seek selector for a party member's action

The three SCUS rows belong to one resident selector that runs every frame of a battle and seeks at
most once per action, behind the `_DAT_8007BDB0` latch. `FUN_8004DA00` has no direct caller: it is
the `+0x08` tick of the [static actor
template](../../reference/functions/runtime-libs.md#static-actor-templates) at `0x800767F4`, which
the battle scene-loader `FUN_800513F0` spawns into the system actor pool as its last act
(`0x80051D3C`). Its side-band gate declines while the context's `+0x276` stage byte is
**non-zero** (`beq v0,zero` at `0x8004DA50` continues on zero), the same polarity as
`FUN_8004FCC8`.

The port runs the selector every battle frame
(`legaia_engine_battle_vm::battle_voice::battle_voice_step`, from
`engine-core::world::battle::voice_seek`) and issues its seeks on a modelled drive
(`legaia_engine_battle_vm::battle_cd_drive`), which state `0x0A`'s poll `FUN_8003F2B8(1)` waits
on. The clips themselves play from the clip bank.

### Field script opcode

The field-VM XA opcode has **two forms**. A non-zero third operand plays one channel
(`FUN_8003D53C(op>>3, op&7, dur)`); a zero operand seeks to the clip (`FUN_80019794(op>>3)`) and
plays nothing. The engine queues the first form on the field XA queue that both hosts drain in
their field SFX routing (`World::push_field_xa_cue`, `engine-core::world::field_xa`), which the
scripted-scene programs' voice state also feeds. The seek reads nothing in the engine, but its
starter's stepping still holds the script
([script-vm](../script-vm/opcodes-effects-music.md#the-seek-ahead-holds-the-script)).

### When a field clip starts to sound

A script that seeks first has the head on the file when it plays: the line sounds about `77` ms after
the op, plus its channel's place in the interleave. A script that plays without a seek waits for the
drive to travel from the scene's data to the file, `460` to `680` ms by the file's place on the disc.
Every inn's jingle (`XA17` channel `2`) starts this way and sounds `586` ms after its op.

[`field-xa-start.py`](../../tooling/mednafen-automation.md#timing-a-field-clips-start) measures both
from the starter's call. Seven files played without a seek fit the drive law of the battle's shouts,
`mednafen_clip_open_cycles` plus `MEDNAFEN_CLIP_FIRST_SECTOR_CYCLES`, to `0.1` ms of each other with
the head at sector `23 500`. The port plays them through
`battle_cd_drive::field_clip_start_cycles`, with that head for every scene; the true one moves with
the scene's data, by `90` ms at most. The timing is mednafen's drive model, not a console's.
