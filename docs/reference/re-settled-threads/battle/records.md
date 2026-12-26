# Settled threads: Battle - Records, tables and loading

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [battle area's pages](../battle.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

This page covers character, monster, spell and item records, and how the battle loader reads its
packs. A *seat* is a slot of the battle actor table, and an *arm* is one case of a jump table.

## Detailed write-ups

Threads whose answer needs more than a table cell. Every other thread is a row of the table under [Threads](#threads).

- [Stat growth-rate source](#stat-growth-rate-source)
- [Monster stat-record archive source](#monster-stat-record-archive-source)
- [Monster mesh + texture pool](#monster-mesh--texture-pool)
- [readef groups 19..21 and monster record `+0x1C`](#readef-groups-1921-and-monster-record-0x1c)
- [Growing a scene TMD pack member](#growing-a-scene-tmd-pack-member)
- [Dome ringside panel stills PROT 1221 and 1222](#dome-ringside-panel-stills-prot-1221-and-1222)

## Threads

| Thread | Status | Evidence | Answer |
|---|---|---|---|
| Why does a rebuilt PROT 0874 container break when a battle loads? | resolved (its pack is cut short) | `disassembly` + `capture` | `FUN_8001E890` does check integrity, in one of its three cases. With `gp+0x6AC` at `2` it reads the raw container back from VRAM (`0x8005842C`, four rects from `(0x180, 0)`), sums every word at `0x8001E9C4..0x8001E9F4`, compares with the boot sum at `gp+0x6B8`, and reloads if they differ. It covers the compressed **source**, and the case that only registers models (`bne v1, v0` at `0x8001E974`) skips it. Only the code that writes the selector keeps a damaged pack from being read there. The "header size word" and the "decoded length" are one descriptor field, so a rebuild cannot change just one. [`character-mesh.md`](../../../formats/character-mesh.md). |
| Which entry does the battle loader read to register the VDF records? | resolved (raw TOC 874 = extraction 872, `vdf`) | `disassembly` | It reads raw entries `873`+`874` (`etmd`+`vdf`) in one transfer, keeps the base of the **second** half in `_DAT_8007B878`, and reads a flat `[u32 count][u32 offsets[count]]` pack there. It passes each `base + offsets[i]` to `FUN_8001FBCC` at `0x80052584`. Its four constants `0x368..0x36B` are raw TOC `872..875` = extraction `870..873`, the whole `befect_data` block. The player-character pack is a *different* entry, extraction 874 = raw `0x36C`. More in [`battle.md`](../../../subsystems/battle.md#battle-scene-loader-fun_800520f0). |
| How many equipment slots does `FUN_80043264` check? | resolved (three, not eight) | `disassembly` | The counter starts at `li v1,0x5` (`0x80043284`) and runs while `slti v1,0x8`, so it reads `char +0x19B..+0x19D`, the three accessory ("Goods") slots of the `+0x196..0x19D` block. Row on [`functions/battle.md`](../../functions/battle.md). |
| Does the monster record's `+0x20` make a monster immune to instant death? | resolved (**no**: it marks a texture page of double width) | `disassembly` | `lbu a2,0x20(v0)` at `0x801F1D0C` passes it to `FUN_80055468`, which widens the model's VRAM rect from `0x20` to `0x40` halfwords at `0x800554E0..0x800554F4`. 37 of 186 records set it. In scripted fights PROT 0907 / 0908 / 0916 read the same byte to let big models resist, but it is not a list of immune monsters ([falsified](../../re-do-not-re-walk.md#battle--arts--level-up)). |
| How large is the item bag, and which part of it can code read? | resolved (256 slots, of which an **active window** is visible) | `disassembly` | The bag is one 256-slot array at `0x80085958`. Five SCUS helpers use it, and each checks the window `gp[+0x2D2]` (start) / `gp[+0x2D4]` (end), with `gp[+0x2D6]` the count. Only `FUN_8004313C` writes the window. A page flag at `0x80084594`, a flag of the fourth bank and the party-id byte at `0x80084598` choose start `0` or `0x80` and end `0x100`, so a character alone sees half of the bag. A real memory-card block with three members has items up to index 159. A limit of 72 slots, which is the page size of a cheat list, loses 88 of them. |
| Does the class byte `+0x00` of a spell record affect how the action starts? | resolved (yes: the damage comes 21 frames earlier or later) | `capture` | The Magic case of the code that starts an action compares the byte with `0x14`. In a driven cast, changing it moves the damage by 21 frames. |
| Does the battle loader's model-pack pointer `*(gp+0x6BC)` point to a valid pack during battle? | resolved (**no**: the battle load reuses the memory) | `capture` | The pointer names the same heap block in 97 of 98 catalogued states. The pack there is valid in 37 of 37 field states and overwritten in 61 of 61 battle states. The code in `FUN_8001E890` that registers the models does not limit the count (`lw a0,0x6BC(gp)` at `0x8001EAFC`, count from `+0x00` at `0x8001EB10`, `jal 0x80026B4C` per entry at `0x8001EB4C`), and all three cases of `gp+0x6AC` reach it. Nothing in **that routine** prevents reading an overwritten block. The code that writes `gp+0x6AC` does (see the row on entries to the registrar). |
| Where does the character-pack loader get the size of its section buffers? | resolved (from the container header, so a rebuild cannot change the decoded size) | `disassembly` | `FUN_8001ED60` takes the sizes of sections 0 and 1 from the container header words at `gp+0x69C` and `gp+0x6C8`, and the LZS decoder stops at the length in the descriptor. A rebuild that keeps the header bytes but decodes to another size therefore gives a **truncated** pack, not a larger one. The battle loader itself reads neither: `*0x8007B878` is the `vdf` pack and `gp+0xA8C` the `etmd` pack. |
| What are PROT 1221 and 1222? | resolved (two pictures of the party's **reaction** at the ringside) | `capture` + `disassembly` | They are two BGR555 stills without a header, `0x28000` bytes each, uploaded as four 320x64 bands to VRAM `(384, 0)`. One shows the party cheering and the other dejected. The loader chooses by the lead character's live HP (`u16 0x8008480E < u16 0x80084824 >> 1`). See [`ringside-still.md`](../../../formats/ringside-still.md). |
| Does the model-pack registrar ever run while `*(gp+0x6BC)` points to reused memory? | resolved (**no**: five entries over six routes, count 5 every time) | `capture` | Breakpoints were set on `FUN_8001E890`'s entry, its test, the registrar at `0x8001EAFC` and every `jal 0x80026B4C`, and both words were watched for writes. The routes were a door warp, a boss fight back to the field, a field walk into an encounter, a cold boot into NEW GAME and one through CONTINUE into a card load. The routine is entered five times, always over `0x8014D53C`, and the registrar reads count 5 every time. Going from field to battle never enters it. State `1` (register only) occurs only with the field pack intact, and in states `0` and `2` the file is read and decompressed before the registrar runs. |
| If the PROT 0874 container is damaged in RAM, does `FUN_8001E890`'s checksum notice? | resolved (**no**: the sum is taken over VRAM) | `capture` | Setting `gp+0x6AC = 2` reaches the checksum. A real difference enters `0x8001EA08` and repairs itself in about 45 vsyncs (clear the selector, `j 0x8001E900`, CD re-read, `gp+0x6AC := 1` at `0x8001EB0C`). Changing four words of the container in RAM left the sum byte-identical (`0x7BF74962`), because the data is read back from VRAM with `StoreImage` (`0x8005842C`). Only a change to VRAM at `(0x180 + 0x40i, 0)` or to the boot sum at `gp+0x6B8` makes them differ. Probe `scripts/pcsx-redux/autorun_w5a_0874_clobber.lua`. |
| Does anything read the second 8x8 percentage block after the element-affinity matrix (PROT 0898 `0x801F5428`)? | resolved (no; it is unused data in the USA, PAL and Japanese versions) | `disassembly` | Two address searches over every image (`--prot`) find no reference of any form to any of its 64 bytes. The matrix base `0x801F53E8` is formed at eight `lui` sites, including `FUN_801F3D3C`, which applies Seru side effects, at `0x801F3E4C`. Each indexes `atk * 8 + def` without a check, but no element of a character, monster or summon exceeds `7`, so no index reaches the block ([`battle-formulas.md`](../../../subsystems/battle-formulas.md#element-affinity-matrix-fun_801dd864-0x801f53e8)). |
| Is the battle idle of the player characters compressed, like the readef "ME" bodies? | resolved (no, it is stored raw in `record[0]`) | `capture` | Each action entry in `record[0]` of a player battle file has `[u8 parts][u8 frames]` at `+0xAC` and then `parts * frames` raw 9-byte TRS records, the same layout as in the monster archive. The entries follow each other without gaps: Vahn's slot 0 is 15 parts x 9 frames and ends at `0x5CD`, slot 1 starts at `0x5D0`, and so on (Noa has 16 parts, Vahn and Gala 15). `battle_party_pose_live` matches the disc bytes against live PSX RAM at `record0_base + stream_off`. An idle rewritten at its exact retail length therefore keeps every later offset valid. |
| Where do the growth rates of the characters' stats come from? | resolved (checked and in use; the random part is optional) | `capture` | [details ↓](#stat-growth-rate-source) |
| Where are the monsters' stat records on the disc? | resolved | `capture` | [details ↓](#monster-stat-record-archive-source) |
| Where are the monsters' meshes and textures? | resolved | `capture` | [details ↓](#monster-mesh--texture-pool) |
| Which slots and stats does the equipment stat-bonus table cover? | resolved (the four gear slots, and the passives) | `disassembly` | The table (`DAT_80074F68`, 8-byte stride) is decoded from `FUN_801CF650`/`FUN_801CF5D0` (`legaia_game_tables::equip_stats`): `+0`=INT, `+1`=ATK, `+2`=UDF, `+3`=LDF, `+4`=SPD (not AGL / evasion). The five `lbu`/add pairs are at `0x801CF6C0..0x801CF72C`. `equip+0` is added to the *last* accumulator, out of sequence with `+1..+4`, which is easy to miss in the decompiled C. Equipment adds nothing to AGL. The four `+7` categories are the weapon and armour slots (body/head/footwear match by name, and none of the 77 accessories is in this table). In the engine, `DiscEquipInfo` filters `EquipSession`'s list per character. |
| What is byte `+0x131` of the character record, which a new game also sets to 1? | resolved (nothing: it is written and never read) | `disassembly` | Its only writer on the disc is `sb $v0, 0x6f9($s0)` at `0x800561C8`. A search of SCUS + 80 based overlay images for `lb` / `lbu` / `sb` at displacement `0x131`, and at `0x6f9` / `0xb0d` / `0xf21` / `0x1335` for the four slots relative to the block, finds no reader, and no wider access covers `+0x130..+0x131`. `+0x9C` is not a rank counter either: it is the Monsters Defeated word ([save-record.md](../../../formats/save-record.md#the-battle-records-words)). |
| What does item-effect flag bit `0x40` mean? | resolved (which side the item targets; set = the enemies) | `disassembly` | It is read once, at `0x801D18E0` in `FUN_801D0748` (PROT 0898). Together with `andi 0x20` at `0x801D18E8` it chooses phase `0x5B` / `0x5D` / `0x64` / `0x66` (one enemy / all enemies / one ally / all allies). The spell table's `+2` byte is tested in the same way at `0x801D1C50` / `0x801D1C58`. Five items have the bit: the Point Card and the two pairs of summoning flutes. `FUN_801D0F1C` never reads it (see the falsified row). |
| Which files are PROT 1221 / 1222 (`other5` / `other6`)? | resolved (`int.tim` / `int2.tim`, the Muscle Dome's two ringside pictures) | `disassembly` | [details ↓](#dome-ringside-panel-stills-prot-1221-and-1222) |
| What is in the auxiliary slots of the higher readef groups? | resolved (textures, the four ME archives, or an actor record that is never used) | `disassembly` | `FUN_801F12D0` has 8 stages (jump table `0x801CF4CC`). Stage 2 uploads slot `base` to CLUT row 488 / page `x = 512`, and stage 4 uploads `base+1` to row 490 / `x = 640`, if `base >= 0x42 \|\| 0x0C <= base <= 0x36` (`0x801F1500` / `0x801F150C`). That condition divides the file exactly. Slots that meet it are textures, and those below are the four ME archives. The three other groups (`base` `0x39` / `0x3C` / `0x3F`, actions `0x14..0x16`) have an actor record that is byte-identical to the one at `base+2` and is never used. See [`summon-readef.md`](../../../formats/summon-readef.md). |
| Can one member of a scene's TMD pack be made larger? | resolved (yes, if the pack is rebuilt; nothing outside it stores a byte offset into it) | `disassembly` + `capture` | [details ↓](#growing-a-scene-tmd-pack-member) |
| Why are sections 2 and 3 of Noa's battle file swapped compared with Vahn's and Gala's? | resolved (the file follows the order of the equip bytes in her record) | `disassembly` | The battle-file loader pairs section `k` with record byte `+0x196 + k` (`FUN_80052770` case 4: `lbu v1,0x75E(v0)` at `0x800529D0`, `0x80084140 + (char - 1) * 0x414 + k`). Noa's record has her Ra-Seru in byte 2 and her weapon in byte 3, as the SCUS halfword tables say: weapon byte `0x8007B42C` = `2, 3, 2`, Ra-Seru byte `0x8007B424` = `3, 2, 3`. [`battle-data-pack.md`](../../../formats/battle-data-pack.md#descriptor-table) |
| What are `+0x00` and `+0x04` of the character record, seen in a captured level-up? | resolved (total XP and the next threshold; the capture shows one level, not four) | `disassembly` | `FUN_801E9504` compares the total XP at `+0x00` with the threshold (`lw v0,0x5C8(s7)` / `sltu` at `0x801E9F68..0x801E9F70`, repeated while it is reached). It stores the next threshold to `+0x04` (`sw a2,0x5CC(v0)` at `0x801E9FA0`) and sets it to zero at level 99 (`0x801E9698`). The captured `0x16D -> 0x2DA` is Vahn's threshold from L3 to L4, with the level byte going `2 -> 3`. The `+0x00` step `0x4F -> 0x73` is therefore 36 XP, not a jump of four levels. [`battle-round-loop.md`](../../../subsystems/battle-round-loop.md#captured-stat-growth-observations) |
| What is the character record's `+0x08` array? | resolved (spell experience; `+0x00` and `+0x04` are XP words) | `disassembly` | `FUN_801E70BC` compares it with the threshold table `0x8007656C` (`lw 0x5D0(v0)` at `0x801E7208`), so the array is in use ([the three parallel spell arrays](../../../subsystems/battle.md#the-three-parallel-spell-arrays)). |

### Stat growth-rate source

*Status:* resolved, checked and in use (the random part is optional)

The stats that a character gains per level come from static `SCUS_942.54` tables, which the
level-up routine `FUN_801E9504` reads.

- Parameter block `DAT_80076918`: per character (stride `0x3C`), 8 contiguous 6-byte sub-records
  `{u16 start, u16 max, u8 jitter, u8 row}`. `start` is the base stat (Gala's match the new-game
  template on all 8), and `row` selects one of 3 curves at `DAT_800769CC`.
- Gain per level =
  `max(1, (max-start) * curve[row][level-1] / D + rand() % (2*jitter+1) - jitter)`, then the caps
  apply. `D = 0x24C0`. Each curve sums to `0x24C0`, so growth reaches exactly `max-start` by L99.
  AGL is the exception: its code divides by `0x18C0` (its own `0xA57EB503` magic at `0x801E993C`),
  and it reaches its `0x118` cap well before L99.
- Capture: in a step of one level (Noa L2 → L3, the `noa_levelup_*` saves) all 8 differences are
  within the core +/- jitter range. The `noa/gala_4_level_jump` observations cannot be used for
  this check. The source is not the "Seru struct `+0x74`".
- Parser `legaia_game_tables::level_up_tables::GrowthTables::{char_params,level_gain_core}`
  (disc-gated).
- Engine: `StatGain` has HP / MP and the six battle stats. `LevelUpTracker::with_growth_tables`
  and `BootSession` load the curves from the user's SCUS, and `apply_to_record` raises the stats
  in the record and then copies them to the live actor (a disc-gated boot test checks Noa's L2 →
  L3 core). `LevelUpTracker::with_level_up_jitter(seed)` draws one `BiosRand` `rand()` per stat
  per level, before the minimum of 1 applies. It is off by default so that determinism tests stay
  bit-identical; matching retail exactly needs the BIOS-rand seed of the run.
- The correction to the XP thresholds of slots 1/2 is on the owning page.

Owning page: [`level-up.md`](../../../subsystems/level-up.md#stat-gains).

### Monster stat-record archive source

*Status:* resolved

The monster archive is **PROT entry `0867_battle_data`** (extended footprint: the 15.9 MB archive
is in the sectors between this entry's nominal end and the next entry). In retail's naming it is
the `monster_data` block: the define `monster_data 869` names extraction entry 867, because raw
TOC numbers are 2 higher ([`cdname.md`](../../../formats/cdname.md#numbering-space)).

- `FUN_800542C8` reads one `0x14000`-byte LZS slot per monster at `(id-1)*0x14000`. Each is
  `[u32 dec_size][LZS]` and decodes to a block that starts with the stat record that
  `FUN_80054CB0` reads.
- Record: name `@0x00`; battle-model TMD offset `@0x04`; HP `@0x0C`; MP `@0x10`; stat u16s
  `@0x0E/0x12/0x14/0x16/0x18/0x1A` (ATK / UDF / LDF / INT / SPD / AGL); rewards (XP / drop) inline
  at `@0x44..0x49`; magic count `@0x4A`; spell-ptr array `@0x4C`.
- Capture: a PCSX-Redux watchpoint in a live battle (`autorun_monster_record_source.lua`) shows
  the relative seek `(id-1)*40` sectors and the `disc_read` CdlLOC → PROT.DAT `0x38AF000` = entry 867, and three records match the live actors' stats byte-for-byte.
- Parser `legaia_actor_formats::monster_archive`;
  `legaia_engine_battle::monster_catalog::catalog_from_monster_archive` passes the records to
  `enter_field_scene`.

### Monster mesh + texture pool

*Status:* resolved

The monster's 3D battle model is a [Legaia TMD](../../../formats/tmd.md) embedded in each PROT 867
archive block at the offset in stat record `+0x04`; its texture / CLUT pool is at record `+0x08`.

- The TMD is stored at battle-actor `+0x230`. The `0x1C`-stride records that `FUN_80049858` /
  `FUN_800495C8` read are its object table. 186 of 194 slots parse cleanly.
- Pool layout (from the battle loader `FUN_80055468`): a `0x1E0`-byte region of fifteen 16-colour
  CLUTs, then a 4bpp page (always 256 rows tall, 128 or 256 texels wide; palette = `cba & 0x3F`).
  This accounts for every byte of the pools.
- The CBA / TSB values on the disc are nominal, and the loader moves them per slot, so the raw
  pool does not appear unchanged in a VRAM dump from a battle.
- Parser `legaia_actor_formats::monster_archive::{mesh, MonsterMesh::texture}`; CLI `--obj` +
  `--texture-png`. The WASM functions `monster_mesh_*` and `monster_texture_*` supply the 3D
  viewer in each row of the site's enemy table.

### readef groups 19..21 and monster record `+0x1C`

*Status:* resolved, with a negative answer: nothing names them. Evidence: `disassembly` + disc
census

Monster record `+0x1C` is the index of a readef animation group, and no shipped record selects
groups 19..21.

- Reader: the initiative routine `FUN_801DABA4` reads it from the record (`lbu v1,0x1c(v0)` at
  `0x801DB098` / `0x801DB0C8`) and gives the streaming routine `3 * group` as its base slot.
- In the 186 records in use, the byte is in `0..=25` and is never 1, 2, 5, 12, 19, 20, 21 or 23.
  Group 0 is the default.
- Second reader: `FUN_801E9FD4`, which picks the AI's spell (`0x801EBB90`), compares the byte of
  the first enemy seat with `0x17`. No shipped record has that value.
- The duplicated actor records of groups 19..21 (slots 58 / 59 / 71 and 64 / 65 / 68 are
  byte-identical) cannot be reached through an enemy.
- Parser field `readef_group` in `legaia_actor_formats::monster_archive`.

Owning page: [`summon-readef.md`](../../../formats/summon-readef.md#which-monsters-name-which-readef-group).

### Growing a scene TMD pack member

*Status:* resolved (the pack has to be rebuilt, and nothing else changes). Evidence: `disassembly`
(the loop) + `capture` (a search of the disc for offsets)

Everything outside the pack refers to its members by index, so a member can grow if the pack is
rebuilt.

- The mesh pool is in the order in which the loader registers the members (`FUN_8001F05C` →
  `FUN_80026B4C(buf + offsets[i] * 4)`: `lw a0,0x4(s1)` / `sll a0,a0,0x2` / `jal 0x80026B4C` with
  `addu a0,s2,a0` in its delay slot, `0x8001F2AC..0x8001F2BC`, repeated up to the pack's count
  word at `0x8001F2D4`). Placements name a pool slot, and scene ANM records name a record number.
  The bundle's descriptors have offsets into the bundle entry, not into the pack, which is
  streamed separately.
- On the whole disc, the word offsets of PROT 0639's members `106 / 107 / 108` each occur exactly
  once (in the pack's own table) and the byte offsets zero times. The declared length `347476`
  occurs zero times outside its chunk header.

Owning page:
[`man-relocation.md`](../../../formats/man-relocation.md#the-same-question-for-a-container-formatspack-growing-a-mesh-member).

### Dome ringside panel stills PROT 1221 and 1222

*Status:* resolved. Evidence: `disassembly`

These are two 320x256 BGR555 stills in the dome's `other6` bundle. The entry number is computed,
so no constant in the code names them.

- `FUN_801F6B24` (PROT 0978) loads each in four `0xA000` strips into VRAM `(384, 0)` (rect
  `0x801F735C`). `320*256*2` is exactly the entry size, and the first five sectors are 16 empty
  lines at the top.
- Selection: `addiu a0,s0,0x4c7` at `0x801F6C3C` with `s0 = (party slot 0 current HP < max / 2)`,
  so `int2.tim` is shown below half HP.
- The overlay also contains the developers' path strings `h:\prot\field\other6\tim\int.tim` /
  `int2.tim`, selected by the same `s0`.

Owning page:
[`minigame-muscle-dome.md`](../../../subsystems/minigame-muscle-dome.md#inttim--int2tim---the-ringside-panel-stills).
