# Audio: loading banks and scores

Part of [audio](../audio.md): the retail loaders, the twelve VAB slots and what fills them,
positional sound emitters, the monster sound bank and the victory voices.

<a id="path-string-cluster"></a>

## File extensions

The string cluster at `0x8007B380` holds the eight file extensions the sound subsystem appends to scene-asset paths: `.spk`, `.LZS`, `.dpk`, `.MAP`, `.PCH`, `.pac`, `STR`, `bse.dat` (the battle SFX descriptor bank, [`bse-dat.md`](../../formats/bse-dat.md)). Layout in [`formats/sound-driver.md`](../../formats/sound-driver.md).

<a id="scus-consumers"></a>

## Loader functions

| Function | Role |
|---|---|
| `FUN_8001FA88` | **Battle sound-bank / `.dpk` loader.** Loads `bse.dat` (the battle occupant of the `>= 0x200` SFX descriptor bank - called only from battle init `FUN_800513F0`, not at boot), then per-scene `.dpk` from `h:\main\bg\domepack\…`. |
| `FUN_8001FC00` | **Streaming-asset loader.** Builds paths under the `sound\` prefix; the XA / `.pac` / `STR` consumer. |

Both loaders choose between a disc path and a developer path on `_DAT_8007B8C2`, past an opening
gate on the unrelated word `_DAT_8007B868`. The **retail** branch (`!= 0`, the boot value) loads
by PROT index. The **dev** branch (`== 0`) opens an `h:\` path through `FUN_8003E6BC`, a plain
host-trap wrapper (`strcpy`, `FUN_800608F0` (`break 0x103`), then fseek/fread/fclose) with no name
resolution. Those paths do not exist on the disc, so retail never takes it.

`FUN_8001EBEC` appears next to these loaders in call graphs but loads no sound: it is the
character-TMD equipment-conditional group-transform swap. It reads
`DAT_8007C018[_DAT_8007B824 + 0..2]`, the loaded battle-character TMD pointers. See
[`formats/sound-driver.md`](../../formats/sound-driver.md#consumers) and
[`formats/character-mesh.md`](../../formats/character-mesh.md#10-group-cap--equipment-conditional-swap).

## VAB sound banks

A sound bank is Sony's standard `VABp`-magic instrument bank, documented at
[`formats/vab.md`](../../formats/vab.md). Most on the disc use the [scene-VAB-prefixed
streaming](../../formats/scene-bundles.md) layout, a 4-byte chunk0 header ahead of the VAB body.
Implementation: `crates/vab` (header parser, extractor, ADPCM decoder).

A bulk scan finds 1191 `VABp` headers across 239 PROT entries. Multi-bank archives sit at `0889_sound_data2`, `0890_sound_data2`, `0891_level_up`; the `vab_01` cluster (CDNAME indices 1072–1194) is the standard distributed-bank layout.

<a id="per-actor-sound-effects"></a>

## Sound-effect descriptors

The static table `&DAT_8006F198` holds **100 8-byte descriptors** (sound ids `0x00..=0x63`). The
runtime check `< 0x200` is a bound and does not give the table's size; id `0x64` onward is the
`\PSX.EXE` dev-path rodata. Each entry is `[+0 program][+1 tone/region base][+2 note-level][+3
voice-count + sustained bit 0x20][+4 channel]`; layout and provenance are in
[`sfx-table.md`](../../formats/sfx-table.md). The parser is `legaia_game_tables::sfx_table`
(disc-decoded, byte-exact vs live save-state RAM).

Two routines read it:

- The cue-ring drainer `FUN_80016B6C` programs each voice via `FUN_80065034`, the libsnd
  `SpuSetVoiceAttr` analogue. The SPU programming itself is libsnd, outside the port boundary.
- `FUN_800250D4(sound_id, voice)` **releases** a cue's voices. It resolves the descriptor (the static table
  `&DAT_8006F198 + id*8` below `0x200`, the scene's runtime bank `_DAT_8007B8D0` above it) and keys off
  `voice..voice+count-1` through `FUN_800653C8`, whose body is the libsnd voice key-off
  `FUN_80067480(0)`. The side-band teardown stops voices `0x16` / `0x17` with the same primitive.
  Its callers are the [emitter arm](#positional-sound-emitters) of the part tick `FUN_80021DF4`
  and the actor-list free.

<a id="positional-sound-emitters"></a>
## Positional sound emitters

A positional emitter is a looping sound placed in the world, such as a town's river or a
waterwheel. Its level depends on how far inside a box the camera's focus is. It is a part whose
`+0x5A` is `5`, spawned from a `model_sel = 0x4001` stager record (`0x80021D08`) and set up by
move-VM op `0x34`:

| Field | Meaning |
|---|---|
| `+0xAC` | cue id |
| `+0xB0` | first voice |
| `+0x90` / `+0x92` | left / right level |
| `+0x9C` / `+0xA0` / `+0xA4` / `+0xA8` | the box it is heard in |

Every tick the arm (`0x800220D8..0x800226D4`) ramps the levels, tests the stored camera focus
`_DAT_80089118` / `_DAT_80089120` against the box, and scales each level by how deep inside the
box the focus is on each axis. The result is a **raw voice volume**, `((_DAT_80084580 >> 1) *
level * falloff >> 7) * scale >> 7` clamped `0x3F80`. `scale` is the per-row pair at
`0x80091658 + row * 0x10`, with `row` the part's `+0x22`; row 0 is `0x80, 0x80`, stored once at
boot by `FUN_8001DCF8`.

The first tick in range keys the descriptor's voices through `FUN_80065034` with that volume
`>> 7`. Every later tick writes it straight to the voices (`FUN_800657D0`), so a captured register
follows this formula and not the key-on chain. The write goes out in the score's flush, ahead of
its key-ons ([emitter levels in the
flush](pcm-residuals.md#an-emitters-level-rides-the-scores-flush)). Leaving the box, or a
side-band request being in flight, releases the voices (`FUN_800250D4`).

The arm plays only in game mode `3` and only while no side-band request is in flight. The
overworld walks in mode `3` too (only its map display is `0x0D`), so `map01`'s Genesis Tree
revival plays its emitter, cue `0x22B` on voices `16` / `17`.

Port: `engine-vm::sfx_emitter`, ticked from `World::tick_ambient_fx` with the focus the camera
stored (`frame_step::camera_before_world_tick`), its voices driven by
`AudioDirector::drive_sfx_emitters` on both hosts.

### Ending a scripted loop

An emitter whose script halts is released when its part is freed. The arm has no case for a halt:
a part whose script halts stops ticking with its voices still keyed. The actor-list walk
`FUN_8002519C` frees a halted actor one walk later, and for a part ticked by `FUN_80021DF4` with
`+0x5A == 5` the free calls `FUN_800250D4(+0xAC, +0xB0)` (`0x80025278..0x80025290`) whatever the
key-on latch says. Port: `World::retire_finished_ambient_parts` queues
`sfx_emitter::emitter_free`'s release (`engine-session/tests/rayman_collapse_audio_disc.rs`, [the
scene](case-notes.md#rumble-in-rayman)).

### Emitters at a door

Every emitter keys off on the last pass of the scene a door leaves. The transition actor raises
`_DAT_8007B9EC` on the tick it stores mode `2` (`0x80021AE0`). The emitter arm tests that word
behind its box and stream tests (`0x80022530..0x80022564`), calls `FUN_800250D4(+0xAC, +0xB0)` and
halts the part. Nothing on that path reads sound-flag bit `2`, so a door that keeps the music (op
`0x35` sub-op `6`), which skips the mute below, still ends the old scene's loops.

Measured on `tunnelc`'s door into `tunnelb`, which keeps track `2007`: both voices of cue `0x200`
are keyed off on the pass at vsync `517`, as mode `2` is stored, and their linear release reaches
zero by `563`.

Port: `World::release_scene_emitters`, called by the field entry ahead of dropping the old scene's
parts. It names the voices against the old scene's bank, because the host drains the calls with
the next scene's in place. Grade `disassembly` + `capture` (the `tunnelc_door` row of the [field
sound films](../../tooling/walk-film.md#the-field-sound-ratchet)).

### Level along a walk

The port's emitter levels are retail's register for register along a walk. Four films walk past
emitters in `town01`, `doman`, `balden` and `izumi` with both sides' voice volumes logged every
vsync: every level pairs, apart from `44` of `1400` voice rows in `doman`, whose two sides stand a
few units of the walk apart on those passes (widest `50` of `16256`). Every emitter a PCSX-Redux
field state of the library holds sounding has equal left and right levels, so retail's placed sounds fade with distance and
do not pan. A battle has no placed sound: a ring cue passes the voice-volume word on both sides
([cue volume and pan](#the-cues-volume-pair-is-a-velocity-and-a-pan)), and nothing on its path
reads the camera.

<a id="a-field-init-silences-the-cue-voices"></a>

### Cue voices at a scene change

An emitter still looping when the player takes a door does not follow them into the next scene.
The per-scene initializer `FUN_801D6704` zeroes the volume of voices `0x10..0x17` and keys them
off (`0x801D6BB0..0x801D6BDC`) unless sound-flag bit 2 (op-`0x35` sub-op `6`) or the warp-entry
word `_DAT_8007B8B8` is up (`0x801D6B84..0x801D6BA8`), and clears bit 2 later in the same init
(`0x801D7348`). The position of this step in the init's order is in [closing the old
scene](bgm-swap.md#a-scene-change-closes-the-old-scene-before-the-new-bank-loads). Port:
`World::release_field_init_voices`, called from the field scene entry. The engine's field entry is
always cold, so the warp-entry gate never applies there.

### Emitters across a minigame

Nothing on the way into a minigame silences an emitter. The mode-24 init drops the actor lists
whole (`FUN_8001DCF8` → `FUN_8001E1B4`, the seven `FUN_80020424` calls at
`0x8001E32C..0x8001E35C`) without the walk whose free arm releases an emitter's voices, and
neither the init nor the overlay's own entry calls the mute above. With the fishing door's words
written over Rim Elm while its river sounds (a capture, since no script does it there), voices
`18` and `20` loop on at their last level for the whole session. Voice `19` stops when the shore
arm releases the reel's voice, which it does on every arrival (`FUN_800653C8(0x13)`,
`0x801CF830`). Of the scenes that hold a minigame door, `map03`, `balden` and `balden2` seat
emitters.

On the return the entry script spawns the emitters afresh and they key again. The engine keeps
the parts resident, so its return drops their key-on latches (`World::rekey_sound_emitters`, also
the battle intro's). Without it a loop whose samples a minigame's banks overwrote stayed silent
(`engine-session/tests/minigame_emitter_disc.rs`).

<a id="the-cues-volume-pair-is-a-velocity-and-a-pan"></a>

### Cue volume and pan

A cue passes a left / right volume pair, which the key-on turns into a velocity and a pan.
`FUN_80065034` takes the larger half as the key-on velocity and stages the ratio as a third pan
for the key-on chain (`0x80065100..0x80065118`): `0x40` for equal halves, `(r << 6) / l` or
`0x7F - (l << 6) / r` otherwise. The ring and the direct keys pass the voice-volume word halved on
both sides. Port: `VabBank::play_tone_pair`, `vab_bind::cue_volume_pair`.

<a id="measured"></a>

### Comparison with retail states

The engine programs every sounding cue voice of every library mednafen state register for
register: 61 voices, in town, battle and cutscene states
(`parity/tests/mednafen_cue_voice_parity.rs`). The test matches the bank on disc from the voice's
VAB slot header and keys the tone through the cue path. The volume comes from the voice-volume
word for a ring cue and from the emitter formula over the captured part for the 22 emitter voices.
A live `town01` session also places the captured river emitter (cue `0x200`, `(3968, 1024)`,
levels `56 / 56`, box `(-10000, 2500, 10000, -2000)`) and keys and drives it.

<a id="vab-slots---one-installer-twelve-records"></a>

## VAB slots

Every bank retail opens goes through one installer, indexed by the category byte the SFX
descriptors carry. `FUN_8001FC00(raw_toc_index, category, buf, append, len)` streams the entry
into a staging buffer. **`FUN_8001E54C(category, buf, len)`** then walks the streamed chunk list
and installs it: it takes the header buffer from the 12-byte mixer record at
`0x80091508 + category*12` (`+0`) and the VAB slot from that record's `+8`, and opens the bank
through `FUN_8002630C` → `SsVabOpenHead` (sticky, at the SPU address the per-slot table at
`0x800917B0` holds) → `SsVabTransBody`. The two calls at each site therefore identify one
`(PROT entry, slot)` binding.

The same walk installs the stream's **score**: a type-`2` chunk is copied into the slot's staging buffer and opened with `SsSeqOpen` (`FUN_80026410` on the SEQ record `0x8007051C + slot * 0x10`), after the slot's previous sequence is detached and closed (`FUN_800266E0` / `FUN_80026520`). Every disc entry that carries a `pQES` score past offset 0 carries it as a type-`2` chunk, in chunk order `(0, 1, 2)`, or `(0, 2, 1)` where the score precedes the VAG bodies. The engine's scene loader finds a stream's score the same way (`legaia_engine_system::chunk_install::seq_chunk_offset`), not by searching for the magic.

| Slot | Bank | Installed by |
|---|---|---|
| `0` | PROT 0868 system bank | resident |
| `1` | the current BGM bank (`music_01`, variable) | `FUN_800243F0` |
| `2` | PROT 0869 class-2 bank (`0875` alternate); a minigame's own bank in fishing / slot machine / dance | `FUN_800520F0`, `FUN_801CF00C`, the minigame overlay inits |
| `3` | a `vab_01` side-band bank (variable) | `FUN_800243F0`, from `_DAT_8007BABC` |
| `6` | PROT 0876 field bank | field init `FUN_801D6704` |
| `7` / `8` | the two `monster.snd` banks | `FUN_8003E104` ([below](#monster-sound-bank---hmpackmonstersnd)) |
| `11` | PROT 0889 reward bank | `FUN_8004E568` |

The record initialiser `FUN_8001D424` writes `+8 = record index` for all 16 records and assigns
their header buffers from one base, four pairs sharing one; `FUN_800265E8` gives those pairs one
SPU base. Slot 6 and slot 2 are therefore one physical bank in two modes, and the field cues need
no extra SPU room: the field init loads PROT 0876 into slot 6, and the battle mode init closes it
before the battle loader fills slot 2 ([per
mode](../../formats/sfx-table.md#one-region-per-mode-slot-2-and-slot-6)). Slot sizes, the SPU map
and the checks behind each pin:
[`formats/sfx-table.md`](../../formats/sfx-table.md#which-prot-entry-reaches-which-slot).

The port has the routine that fills the per-slot address table and the one that reads it
separately: `legaia_engine_system::scus_leaf_kernels::seed_boot_offset_table` writes the
twelve-word image, and `legaia_game_tables::sfx_table::spu_base_for_slot` gives the engine audio
host the same values as literals. `crates/engine-system/tests/infra_boot_offset_table.rs` asserts
they agree slot by slot, including the one slot the seeder skips and the four aliased pairs.

<a id="monster-sound-bank---hmpackmonstersnd"></a>

## Monster sound bank

The battle's monster sounds come from one packed file, `monster.snd` (developer path
`h:\mpack\monster.snd`). The battle scene loader `FUN_800520F0` calls the loader
`FUN_8003E104(monster_idx, slot, dst_buf)` twice, for slots 7 and 8, the battle's two monster
banks. The loader reads the resident bank index at `0x801C8980`
(`[u32 reserved][u32 count][u32 start_sector[count + 1]]`, sectors relative to the archive's
start) and takes sectors `[start_sector[bank], start_sector[bank + 1])`. Its check of `bank`
against the count only prints `ERR monster over` (`jal printf` at `0x8003E14C`); the read goes
ahead either way.

The dev/retail split is `beq v0,zero,0x8003E25C` at `0x8003E1FC`. The **dev** arm (`_DAT_8007B8C2 == 0`, `0x8003E25C` onward) opens `h:\mpack\monster.snd` through the [file-API leaves](#file-api-leaf-cluster) (`FUN_800608F0` → `FUN_80060920` fseek to record × 0x800 → `FUN_80060944` → `FUN_80060910`). The **retail** fall-through runs `FUN_8003EE7C` / `FUN_8003ED04`, stages `(size, dst)` into the gp window at `+0x97c` / `+0x894`, kicks the async CD read via `FUN_8003F128` and sets a 120-frame timeout at `+0x91c`.

### Overlapping banks

Slot `7` has `0x7800` bytes of sound RAM before slot `8`'s base, and twenty-nine banks hold more. In
a fight that mixes two ids the bank loaded last keeps the bytes both want: slot `8`'s over a long
slot-`7` bank, or the victory voice over slot `8`'s first samples. No formation on the disc pairs a
bank that long with a larger id; a randomized one can ([settled, with the sound
RAM](../../reference/re-settled-threads/audio.md#a-slot-7-monster-bank-under-a-slot-8-bank)). The
port places the pair at retail's distance and uploads them in retail's order.

The score's slot has room for every track a script starts. Two `music_01` banks are longer than the
`0x23000` bytes between slot `1` and slot `2`: the [ending
theme's](bgm-control.md), which retail loads over the resident banks on purpose, and `2044`'s, which
no field script starts (`asset field-op-census --only 35`).

<a id="hero-victory-voices---the-tail-clips-of-monstersnd"></a>

### Victory voices

The party's victory-pose voice lines are the last clips of `monster.snd`, streamed by the same
`FUN_8003E104` at results time. The `XA/` CD-audio files do not contain them. The file's TOC has
the count word `0xCE` at file offset `+4`, then sector offsets. A recomp CD-sector capture
confirms the source: a forced weak victory reads exactly the selected clip's sectors at pose time.

The results sequencer `FUN_8004E568` selects and plays the line (see
`ghidra/scripts/funcs/8004e568.txt`):

1. **Pose tier** from the pose actor's HP: `cur >= 3/4·max` → tier 0, `>= 1/2` → 1, `>= 1/4` → 2, below → 3; any status in mask `0x107B` at `+0x16E` forces tier 4. Tiers 2-3 roll into the weak arm with probability 1/2 and 3/4.
2. **Pose action id** (`0x11..=0x18`) from the per-character 6-byte table at SCUS `0x800788A0`: columns 0-1 the healthy pair, 2-3 the alternate pair, 4-5 the weak pair. Action id − `0x11` = the entry index in the character's base "ME" win-pose archive (readef slot `3·char + 2`); the weak entries 4/5 are the near-static breathing streams the sequencer **loops**, the others play one-shot.
3. **Voice clip byte** at SCUS `0x80078867 + action + char_id·8` (clip = byte − 1), fed to `FUN_8003E104(clip, 7, dst)`. The bytes are a 4 × 8 table at `0x80078880`, directly below the pose table (`legaia_game_tables::victory_pose::victory_voice_bank`). Per-character clip bands: Vahn `0xB8..=0xBC`, Gala `0xBD..=0xC3`, Noa `0xC4..=0xCB`, fourth-slot `0xCC` (constant row).
4. **Install and play.** Phase 2 opens the streamed bank as VAB slot 7
   (`FUN_8001E54C(7, dst, 0x19000)` at `0x8004ED68`), over the formation's slot-7 bank. The
   sequencer plays nothing itself. Every win-pose record's cue track fires cue `0xA1` at its own
   frame, a party cue below `0xA7`, so the funnel keys `bse.dat` row `0x23D` (program `0`, note
   `0x3C`) in the actor's category `7`, which is the voice. Both hosts load the bank for slot 7
   while the sequence runs (`World::battle_monster_sound_banks`);
   `crates/engine-session/tests/victory_voice_disc.rs` keys the row in Vahn's bank and checks that
   it sounds.

The same function also selects an XA line by `gp+0x9F4` (ids `0x19F`-`0x1AF` →
`XA20`/`XA21`/`XA22`), and that is a **different path**. `gp+0x9F4` is the battle's first monster
id (`0x8007BD0C`, written at battle load), and the selection is the boss's line after a party
wipe, once on the loss's results frame
([battle-round-loop.md](../battle-round-loop.md#the-wipe-frames-the-killing-monster)). No XA plays
at a victory's pose time.

<a id="file-api-leaf-cluster"></a>

## File-API functions

The dev branch of sound and monster-bank loading runs through libapi-style file primitives at `FUN_800608E0..FUN_80060A04`: `fopen` / `fseek` / `fread` / `fclose`, a `vsync_wait` (`FUN_8005FCCC`) and a `BREAK 0x105` trap at `FUN_80060A04`. They are PsyQ kernel-call wrappers around the BIOS `A()` table - `FUN_80056738` / `FUN_80056748` / `FUN_80056768` / `FUN_80057014` / `FUN_8005ACE8` are all `jr 0xA0` BIOS dispatchers. A reimplementation can map the cluster to `std::fs` plus a frame-paced sleep.
